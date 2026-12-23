//! What the Services page shows, and the steps that change which client runs the networks.
//! Looking for the user's own NetBird happens here, with the rights of the user.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

use anyhow::Result;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use zerohub_core::model::{Choice, Overview, Provider, Request};
use zerohub_core::provider::engine;
use zerohub_core::provider::netbird::{BUNDLED_VERSION, installed};

use crate::commands::{Outcome, as_admin};
use crate::helper;
use crate::state::{AppState, HelperStatus};

/// The copy the user installed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Own {
    official: bool,
    version: String,
    location: PathBuf,
    /// Recent enough, and possible on this system.
    usable: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Service {
    provider: Provider,
    /// None while the helper is silent.
    choice: Option<Choice>,
    /// Of the copy that runs the networks. None if it is missing.
    version: Option<String>,
    capacity: u32,
    own: Option<Own>,
    /// The version that comes with this app. Also tells whether the user's own is older.
    latest: &'static str,
    managed_location: PathBuf,
}

/// Looks again only when a file changed, because that starts the program.
fn own() -> Option<Own> {
    type Stamp = Vec<Option<SystemTime>>;
    static SEEN: Mutex<Option<(Stamp, Option<Own>)>> = Mutex::new(None);
    let stamp: Stamp = installed::places().iter().map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()).collect();
    let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((at, own)) = &*seen
        && *at == stamp
    {
        return own.clone();
    }
    let own = installed::look().map(|i| Own {
        usable: installed::is_at_least(&i.version, installed::MIN_INSTALLED)
            && engine(Provider::Netbird).capacity(Choice::Installed) > 0,
        official: i.official,
        version: i.version,
        location: i.path,
    });
    *seen = Some((stamp, own.clone()));
    own
}

/// Blocks for a moment after something was installed.
pub fn look(overview: &Overview) -> Vec<Service> {
    let state = overview.services.iter().find(|s| s.provider == Provider::Netbird);
    vec![Service {
        provider: Provider::Netbird,
        choice: state.map(|s| s.choice),
        version: state.and_then(|s| s.version.clone()),
        capacity: state.map_or(0, |s| s.capacity),
        own: own(),
        latest: BUNDLED_VERSION,
        managed_location: helper::managed_client(),
    }]
}

/// What the first setup uses: a copy from ZeroHub that is already there, else the user's own.
fn plan() -> Choice {
    if !helper::has_managed_client() && own().is_some_and(|o| o.usable) { Choice::Installed } else { Choice::Managed }
}

/// The word for `zerohub-helper install`. The helper takes over an official copy without being
/// asked, because it can check the signature. Anything else needs an administrator.
fn client_word(choice: Choice) -> &'static str {
    match choice {
        Choice::Installed if !own().is_some_and(|o| o.official) => "installed",
        Choice::Installed | Choice::Off => "none",
        Choice::Managed => "managed",
    }
}

async fn tell(provider: Provider, choice: Choice) -> Result<()> {
    helper::call(Request::Use { provider, choice }).await.map(drop)
}

/// Installs what is missing and starts using it. One prompt, except when the user's own NetBird
/// turns out not to fit.
/// Opens the app of the installed client, for what only it can do.
pub fn open_netbird(app: &AppHandle) -> Result<()> {
    let path = if cfg!(windows) { r"C:\Program Files\NetBird\netbird-ui.exe" } else { "/Applications/NetBird.app" };
    Ok(app.opener().open_path(path, None::<&str>)?)
}

pub async fn set_up(app: &AppHandle) -> Result<Outcome> {
    let choice = plan();
    if app.state::<AppState>().snapshot().helper == HelperStatus::Ready {
        return switch(app, Provider::Netbird, choice).await;
    }
    if let Outcome::Denied = as_admin(app, move || helper::install(client_word(choice))).await? {
        return Ok(Outcome::Denied);
    }
    match tell(Provider::Netbird, choice).await {
        Err(e) if choice == Choice::Installed => {
            eprintln!("the installed NetBird cannot be used: {e:#}");
            switch(app, Provider::Netbird, Choice::Managed).await
        }
        result => result.map(|()| Outcome::Done),
    }
}

/// Asks for an administrator only if a program has to be put in place.
pub async fn switch(app: &AppHandle, provider: Provider, choice: Choice) -> Result<Outcome> {
    let missing = match choice {
        Choice::Managed => !helper::has_managed_client(),
        Choice::Installed => client_word(choice) == "installed",
        Choice::Off => false,
    };
    if missing && let Outcome::Denied = as_admin(app, move || helper::install_client(client_word(choice))).await? {
        return Ok(Outcome::Denied);
    }
    tell(provider, choice).await.map(|()| Outcome::Done)
}

/// Makes sure that something can run a new network.
pub async fn ensure(app: &AppHandle, provider: Provider) -> Result<Outcome> {
    let services = app.state::<AppState>().snapshot().services;
    let ready = services.iter().any(|s| s.provider == provider && s.choice != Some(Choice::Off) && s.version.is_some());
    if ready { Ok(Outcome::Done) } else { switch(app, provider, plan()).await }
}

/// Brings the copy that ZeroHub manages to the version of this app.
pub async fn update(app: &AppHandle) -> Result<Outcome> {
    as_admin(app, || helper::install_client("managed")).await
}
