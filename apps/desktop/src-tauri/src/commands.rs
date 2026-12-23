//! Everything the web views can ask for. Addresses to open come from the helper, never from the web view.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;
use zerohub_core::model::{
    Choice, ExitChoice, Fault, Hue, NetworkView, Options, Problem, Provider, Request, Response, SYSTEM_ID, State as NetworkState,
    validate_login_url, validate_management_url,
};

use crate::helper::{self, Denied};
use crate::settings::{self, Settings};
use crate::state::{AppState, HelperStatus, Snapshot, refresh};
use crate::{import, probe, services, tray, window};

type Result<T> = std::result::Result<T, String>;

fn text(e: anyhow::Error) -> String {
    format!("{e:#}")
}

/// The changes a web view may pass to the helper without a command of their own.
#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Disconnect { id: String },
    Rename { id: String, name: String },
    ConnectAll,
    DisconnectAll,
    SetOptions { id: String, options: Options },
    SetRoute { id: String, route: String, enabled: bool },
    SetExit { exit: Option<ExitChoice> },
    Dismiss { networks: Vec<String> },
}

impl Change {
    fn request(self) -> Request {
        match self {
            Self::Disconnect { id } => Request::Disconnect { id },
            Self::Rename { id, name } => Request::Rename { id, name },
            Self::ConnectAll => Request::ConnectAll { auto_only: false },
            Self::DisconnectAll => Request::DisconnectAll { installed: true },
            Self::SetOptions { id, options } => Request::SetOptions { id, options },
            Self::SetRoute { id, route, enabled } => Request::SetRoute { id, route, enabled },
            Self::SetExit { exit } => Request::SetExit { exit },
            Self::Dismiss { networks } => Request::Dismiss { networks },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewNetwork {
    provider: Provider,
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

/// What came of a step that needs an administrator.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Done,
    Denied,
}

/// Runs such a step and waits until the helper answers, if there is one.
pub async fn as_admin(app: &AppHandle, step: impl FnOnce() -> anyhow::Result<()> + Send + 'static) -> anyhow::Result<Outcome> {
    match tauri::async_runtime::spawn_blocking(step).await? {
        Ok(()) => {}
        Err(e) if e.is::<Denied>() => return Ok(Outcome::Denied),
        Err(e) => return Err(e),
    }
    for _ in 0..60 {
        refresh(app).await;
        if matches!(app.state::<AppState>().snapshot().helper, HelperStatus::Ready | HelperStatus::Missing) {
            return Ok(Outcome::Done);
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    anyhow::bail!("The helper did not start.")
}

#[tauri::command]
pub async fn set_up(app: AppHandle) -> Result<Outcome> {
    let result = services::set_up(&app).await.map_err(text);
    refresh(&app).await;
    result
}

#[tauri::command]
pub async fn use_service(app: AppHandle, provider: Provider, choice: Choice) -> Result<Outcome> {
    let result = services::switch(&app, provider, choice).await.map_err(text);
    refresh(&app).await;
    result
}

#[tauri::command]
pub async fn update_service(app: AppHandle) -> Result<Outcome> {
    services::update(&app).await.map_err(text)
}

#[tauri::command]
pub async fn restart_helper(app: AppHandle) -> Result<Outcome> {
    as_admin(&app, helper::restart).await.map_err(text)
}

fn network(app: &AppHandle, id: &str) -> Result<NetworkView> {
    let overview = app.state::<AppState>().snapshot().overview;
    overview.networks.into_iter().find(|n| n.id == id).ok_or_else(|| "no such network".into())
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

#[tauri::command]
pub async fn snapshot(app: AppHandle) -> Snapshot {
    refresh(&app).await;
    app.state::<AppState>().snapshot()
}

#[tauri::command]
pub async fn change(app: AppHandle, change: Change) -> Result<()> {
    ask(&app, change.request()).await.map(drop)
}

/// The field of the dialog an error belongs to.
#[derive(Debug, Serialize)]
#[serde(tag = "field", content = "message", rename_all = "snake_case")]
pub enum AddError {
    Server,
    Key,
    Other(String),
}

impl From<anyhow::Error> for AddError {
    fn from(e: anyhow::Error) -> Self {
        match Fault::problem_of(&e) {
            Problem::Unreachable => Self::Server,
            Problem::KeyRejected => Self::Key,
            Problem::Stopped | Problem::Other => Self::Other(text(e)),
        }
    }
}

#[tauri::command]
pub async fn add_network(app: AppHandle, network: NewNetwork) -> std::result::Result<Added, AddError> {
    let NewNetwork { provider, name, management_url, hue, setup_key } = network;
    let management_url = validate_management_url(&management_url)?;
    if let Err(e) = probe::check(provider, &management_url).await {
        eprintln!("{management_url}: {e:#}");
        return Err(AddError::Server);
    }
    if services::ensure(&app, provider).await? == Outcome::Denied {
        return Err(AddError::Other("Permission wasn’t given, so nothing was installed.".into()));
    }
    let add = Request::Add { provider, name, management_url, hue: Some(hue) };
    let Response::Network { network } = helper::call(add).await? else {
        return Err(AddError::Other("unexpected answer from the helper".into()));
    };
    let id = network.id;
    app.state::<AppState>().fresh().insert(id.clone());
    let connected = match helper::call(Request::Connect { id: id.clone(), setup_key, switch: vec![] }).await {
        Ok(Response::Network { network }) => open_login(&app, &network).map_err(AddError::Other),
        Ok(_) => Err(AddError::Other("unexpected answer from the helper".into())),
        Err(e) => Err(e.into()),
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
    let result = import::run(&app).await.map_err(text);
    refresh(&app).await;
    result
}

#[tauri::command]
pub async fn connect(app: AppHandle, id: String, off: Vec<String>) -> Result<bool> {
    // A login that already waits is opened again instead of being replaced.
    if let Ok(true) = network(&app, &id).and_then(|n| open_login(&app, &n)) {
        return Ok(true);
    }
    if id == SYSTEM_ID && network(&app, &id)?.state == NetworkState::NeedsLogin {
        services::open_netbird(&app).map_err(text)?;
        return Ok(false);
    }
    match ask(&app, Request::Connect { id, setup_key: None, switch: off }).await? {
        Response::Network { network } => open_login(&app, &network),
        _ => Ok(false),
    }
}

#[tauri::command]
pub async fn cancel_login(app: AppHandle, id: String, forget: bool) -> Result<()> {
    // Without a question, only a network that never held anything can go.
    let fresh = app.state::<AppState>().fresh().remove(&id);
    let request = if forget && fresh { Request::Remove { id } } else { Request::Disconnect { id } };
    ask(&app, request).await.map(drop)
}

/// The web view asks for a confirmation first.
#[tauri::command]
pub async fn remove_network(app: AppHandle, id: String) -> Result<()> {
    ask(&app, Request::Remove { id }).await.map(drop)
}

/// Copies what someone needs to look into a problem.
#[tauri::command]
pub fn copy_details(app: AppHandle, id: String) -> Result<()> {
    let n = network(&app, &id)?;
    let details = format!(
        "ZeroHub {} on {}\nNetwork: {}\nServer: {}\nInterface: {}\nProblem: {:?}\nDetails: {}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        n.name,
        n.management_url,
        n.interface.as_deref().unwrap_or("none"),
        n.problem.unwrap_or(Problem::Other),
        n.error.as_deref().unwrap_or("none"),
    );
    app.clipboard().write_text(details).map_err(|e| e.to_string())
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
pub fn open_main(app: AppHandle, add: bool) {
    window::show_main(&app);
    if add {
        let _ = tauri::Emitter::emit_to(&app, "main", "add", ());
    }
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
        assert!(parse(r#"{"cmd":"use","provider":"netbird","choice":"off"}"#).is_err());
        assert!(parse(r#"{"cmd":"add","name":"a","management_url":"https://a.b"}"#).is_err());
        assert!(parse(r#"{"cmd":"connect","id":"a","setup_key":"x"}"#).is_err());
    }
}
