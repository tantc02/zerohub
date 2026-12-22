//! Everything the web views can ask for. Destructive steps are confirmed here with a dialog of
//! the system, and addresses to open come from the helper, never from the web view.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;
use zerohub_core::model::{
    ExitChoice, Hue, NetworkView, Options, Provider, Request, Response, State as NetworkState, validate_login_url,
};

use crate::helper;
use crate::settings::{self, Settings};
use crate::state::{AppState, HelperStatus, Snapshot, refresh};
use crate::{import, tray, window};

type Result<T> = std::result::Result<T, String>;

fn text(e: anyhow::Error) -> String {
    format!("{e:#}")
}

/// The changes a web view may pass to the helper without a command of their own.
#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Disconnect { id: String },
    ConnectAll,
    DisconnectAll,
    SetOptions { id: String, options: Options },
    SetRoute { id: String, route: String, enabled: bool },
    SetExit { exit: Option<ExitChoice> },
    SetWinner { range: String, id: String },
}

impl Change {
    fn request(self) -> Result<Request> {
        Ok(match self {
            Self::Disconnect { id } => Request::Disconnect { id },
            Self::ConnectAll => Request::ConnectAll { auto_only: false },
            Self::DisconnectAll => Request::DisconnectAll,
            Self::SetOptions { id, options } => Request::SetOptions { id, options },
            Self::SetRoute { id, route, enabled } => Request::SetRoute { id, route, enabled },
            Self::SetExit { exit } => Request::SetExit { exit },
            Self::SetWinner { range, id } => Request::SetWinner { range: range.parse().map_err(|_| "invalid range")?, id },
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewNetwork {
    name: String,
    management_url: String,
    hue: Hue,
    setup_key: Option<String>,
}

#[derive(Serialize)]
pub struct Added {
    id: String,
    browser: bool,
}

/// Calls the helper and refreshes, so that the web view sees the result right away.
async fn ask(app: &AppHandle, request: Request) -> Result<Response> {
    let result = helper::call(request).await.map_err(text);
    refresh(app).await;
    result
}

/// Installs the helper if it is missing or from another version. The system asks for an
/// administrator; ZeroHub has no screen of its own for this yet, see docs/design-gaps.md.
async fn ensure_helper(app: &AppHandle) -> Result<()> {
    refresh(app).await;
    if app.state::<AppState>().snapshot().helper == HelperStatus::Ready {
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(helper::install).await.map_err(|e| e.to_string())?.map_err(text)?;
    for _ in 0..60 {
        refresh(app).await;
        if app.state::<AppState>().snapshot().helper == HelperStatus::Ready {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    Err("The helper did not start".into())
}

fn network(app: &AppHandle, id: &str) -> Result<NetworkView> {
    let overview = app.state::<AppState>().snapshot().overview;
    overview.networks.into_iter().find(|n| n.managed && n.id == id).ok_or_else(|| "no such network".into())
}

fn open_url(app: &AppHandle, url: &str) -> Result<()> {
    let url = validate_login_url(url).map_err(text)?;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Opens the browser if the network waits for a login.
fn open_login(app: &AppHandle, network: &NetworkView) -> Result<bool> {
    match &network.login_url {
        Some(url) if network.state == NetworkState::NeedsLogin => open_url(app, url).map(|()| true),
        _ => Ok(false),
    }
}

async fn confirm(app: &AppHandle, title: &str, message: &str, action: &str) -> bool {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .message(message)
        .title(title)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(action.into(), "Cancel".into()));
    if let Some(main) = app.get_webview_window("main").filter(|w| w.is_visible().unwrap_or(false)) {
        dialog = dialog.parent(&main);
    }
    dialog.show(move |yes| {
        let _ = tx.send(yes);
    });
    rx.await.unwrap_or(false)
}

/// After an update the old helper still runs, or on Windows none at all. Asked once per start.
pub async fn offer_update(app: AppHandle) {
    let mut tries = 0;
    loop {
        refresh(&app).await;
        match app.state::<AppState>().snapshot().helper {
            HelperStatus::Ready => return,
            HelperStatus::Outdated => break,
            HelperStatus::Missing if !helper::was_installed() => return,
            // At login the helper may start later than the app.
            HelperStatus::Missing if tries < 15 => tries += 1,
            HelperStatus::Missing => break,
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    let text = "The ZeroHub helper on this device is missing or from another version. Your networks need it. Updating it needs an administrator.";
    if confirm(&app, "Update the ZeroHub helper?", text, "Update").await
        && let Err(e) = ensure_helper(&app).await
    {
        eprintln!("update the helper: {e}");
    }
}

#[tauri::command]
pub async fn snapshot(app: AppHandle) -> Snapshot {
    refresh(&app).await;
    app.state::<AppState>().snapshot()
}

#[tauri::command]
pub async fn change(app: AppHandle, change: Change) -> Result<()> {
    ask(&app, change.request()?).await.map(drop)
}

#[tauri::command]
pub async fn add_network(app: AppHandle, network: NewNetwork) -> Result<Added> {
    ensure_helper(&app).await?;
    let NewNetwork { name, management_url, hue, setup_key } = network;
    let add = Request::Add { provider: Provider::Netbird, name, management_url, hue: Some(hue) };
    let Response::Network { network } = helper::call(add).await.map_err(text)? else {
        return Err("unexpected answer from the helper".into());
    };
    let id = network.id;
    app.state::<AppState>().fresh().insert(id.clone());
    let connected = match helper::call(Request::Connect { id: id.clone(), setup_key }).await {
        Ok(Response::Network { network }) => open_login(&app, &network),
        Ok(_) => Err("unexpected answer from the helper".into()),
        Err(e) => Err(text(e)),
    };
    if connected.is_err() {
        // The dialog stays open with the reason, and adding again must not leave two behind.
        let _ = helper::call(Request::Remove { id: id.clone() }).await;
    }
    refresh(&app).await;
    connected.map(|browser| Added { id, browser })
}

#[tauri::command]
pub async fn import_profiles(app: AppHandle) -> Result<()> {
    ensure_helper(&app).await?;
    let result = import::run(&app).await.map_err(text);
    refresh(&app).await;
    result
}

#[tauri::command]
pub async fn connect(app: AppHandle, id: String) -> Result<bool> {
    // A login that already waits is opened again instead of being replaced.
    if let Ok(true) = network(&app, &id).and_then(|n| open_login(&app, &n)) {
        return Ok(true);
    }
    match ask(&app, Request::Connect { id, setup_key: None }).await? {
        Response::Network { network } => open_login(&app, &network),
        _ => Ok(false),
    }
}

#[tauri::command]
pub async fn cancel_login(app: AppHandle, id: String, forget: bool) -> Result<()> {
    // Without a question only a network that never held anything can go.
    let fresh = app.state::<AppState>().fresh().remove(&id);
    let request = if forget && fresh { Request::Remove { id } } else { Request::Disconnect { id } };
    ask(&app, request).await.map(drop)
}

#[tauri::command]
pub async fn remove_network(app: AppHandle, id: String) -> Result<()> {
    let name = network(&app, &id)?.name;
    let text = "Its keys and settings are deleted from this device.";
    if confirm(&app, &format!("Remove {name}?"), text, "Remove network").await {
        ask(&app, Request::Remove { id }).await?;
    }
    Ok(())
}

#[tauri::command]
pub fn copy_address(app: AppHandle, id: String) -> Result<()> {
    let address = network(&app, &id)?.address.ok_or("not connected")?;
    app.clipboard().write_text(address.addr().to_string()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_console(app: AppHandle, id: String) -> Result<()> {
    let url = network(&app, &id)?.management_url;
    open_url(&app, if url == "https://api.netbird.io" { "https://app.netbird.io" } else { &url })
}

#[tauri::command]
pub async fn set_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<()> {
    settings::save(&app, &settings).map_err(text)?;
    state.set_settings(settings);
    window::apply_look(&app);
    let snapshot = state.snapshot();
    tray::update(&app, &snapshot);
    tauri::Emitter::emit(&app, "snapshot", &snapshot).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_launch_at_login(app: AppHandle, on: bool) -> Result<()> {
    let launch = app.autolaunch();
    let result = if on { launch.enable() } else { launch.disable() };
    refresh(&app).await;
    result.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_main(app: AppHandle) {
    window::show_main(&app);
}

#[tauri::command]
pub async fn quit(app: AppHandle) {
    crate::quit(app).await;
}

#[tauri::command]
pub fn resize_tray(app: AppHandle, height: f64) {
    tray::resize(&app, height);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_web_view_cannot_reach_other_requests() {
        let parse = |json: &str| serde_json::from_str::<Change>(json).map(|_| ());
        assert!(parse(r#"{"cmd":"disconnect","id":"a"}"#).is_ok());
        assert!(parse(r#"{"cmd":"remove","id":"a"}"#).is_err());
        assert!(parse(r#"{"cmd":"add","name":"a","management_url":"https://a.b"}"#).is_err());
        assert!(parse(r#"{"cmd":"connect","id":"a","setup_key":"x"}"#).is_err());
    }
}
