//! The snapshot both windows show, and the loop that keeps it current.

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;
use zerohub_core::model::{NetworkView, Overview, Request, State as NetworkState};
use zerohub_core::provider::netbird::InstalledProfile;

use crate::helper::{self, Seen};
use crate::services::{self, Service};
use crate::settings::Settings;
use crate::{import, tray, window};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HelperStatus {
    /// At login it may start later than the app.
    #[default]
    Starting,
    Ready,
    /// Installed, but it does not answer.
    Stopped,
    Missing,
    Outdated,
}

/// How long the helper may take before it counts as stopped.
const START: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Snapshot {
    platform: &'static str,
    version: &'static str,
    pub helper: HelperStatus,
    pub services: Vec<Service>,
    pub overview: Overview,
    pub settings: Settings,
    launch_at_login: bool,
    pub reduce_transparency: bool,
    /// Names of profiles in the user's NetBird that are not in ZeroHub yet.
    importable: Vec<String>,
}

pub struct AppState {
    started: Instant,
    snapshot: Mutex<Snapshot>,
    /// Networks added in this session that never got past their first login.
    fresh: Mutex<HashSet<String>>,
    pub profiles: Mutex<Vec<InstalledProfile>>,
    pub quitting: std::sync::atomic::AtomicBool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            snapshot: Mutex::default(),
            fresh: Mutex::default(),
            profiles: Mutex::default(),
            quitting: Default::default(),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl AppState {
    pub fn snapshot(&self) -> Snapshot {
        lock(&self.snapshot).clone()
    }

    pub fn fresh(&self) -> MutexGuard<'_, HashSet<String>> {
        lock(&self.fresh)
    }

    pub fn set_settings(&self, settings: Settings) {
        lock(&self.snapshot).settings = settings;
    }
}

/// Reads everything again and tells the windows, the tray and the user what changed.
pub async fn refresh(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (helper, overview) = match helper::look().await {
        Seen::Ready(overview) => (HelperStatus::Ready, *overview),
        Seen::Outdated => (HelperStatus::Outdated, Overview::default()),
        Seen::Silent if !helper::is_installed() => (HelperStatus::Missing, Overview::default()),
        Seen::Silent => {
            let last = state.snapshot();
            let starting = last.helper == HelperStatus::Starting && state.started.elapsed() < START;
            (if starting { HelperStatus::Starting } else { HelperStatus::Stopped }, halted(last.overview))
        }
    };
    let (overview, services) = tauri::async_runtime::spawn_blocking(move || {
        let services = services::look(&overview);
        (overview, services)
    })
    .await
    .expect("look at the services");
    let importable = import::names(&lock(&state.profiles), &overview);
    let launch_at_login = app.autolaunch().is_enabled().unwrap_or(false);
    let reduce_transparency = window::reduce_transparency();
    let (old, new) = {
        let mut current = lock(&state.snapshot);
        let new = Snapshot {
            platform: std::env::consts::OS,
            version: env!("CARGO_PKG_VERSION"),
            helper,
            services,
            overview,
            settings: current.settings,
            launch_at_login,
            reduce_transparency,
            importable,
        };
        (std::mem::replace(&mut *current, new.clone()), new)
    };
    state.fresh().retain(|id| new.overview.networks.iter().any(|n| n.id == *id && n.state != NetworkState::Connected));
    // Also follows the color of the menu bar or taskbar, which is not in the snapshot.
    tray::update(app, &new);
    if old == new {
        return;
    }
    let _ = app.emit("snapshot", &new);
    if old.reduce_transparency != new.reduce_transparency {
        window::apply_look(app);
    }
    if new.settings.notify && old.helper == HelperStatus::Ready {
        for (title, body) in news(&old.overview, &new.overview) {
            let _ = app.notification().builder().title(title).body(body).show();
        }
    }
}

/// What is left of the networks when the helper is gone.
fn halted(last: Overview) -> Overview {
    let off = |n: NetworkView| NetworkView {
        id: n.id,
        provider: n.provider,
        name: n.name,
        management_url: n.management_url,
        hue: n.hue,
        managed: true,
        options: n.options,
        interface: n.interface,
        wg_port: n.wg_port,
        ..Default::default()
    };
    Overview {
        networks: last.networks.into_iter().filter(|n| n.managed).map(off).collect(),
        events: last.events,
        services: last.services,
        ..Default::default()
    }
}

/// What deserves a notification: a login that expired and a range that began to overlap.
fn news(old: &Overview, new: &Overview) -> Vec<(String, String)> {
    let name = |id: &str| new.networks.iter().find(|n| n.id == id).map_or("NetBird", |n| &n.name).to_owned();
    let expired = new.networks.iter().filter(|n| {
        n.managed
            && n.state == NetworkState::NeedsLogin
            && n.login_url.is_none()
            && old.networks.iter().any(|o| o.id == n.id && matches!(o.state, NetworkState::Connected))
    });
    let overlaps = new.overlaps.iter().filter(|o| old.overlaps.iter().all(|p| p.range != o.range));
    expired
        .map(|n| (format!("{} needs you to sign in", n.name), "Your session expired.".to_owned()))
        .chain(overlaps.map(|o| {
            let text = format!("Traffic for that range goes to {}.", name(&o.winner));
            (format!("Two networks both offer {}", o.range), text)
        }))
        .collect()
}

pub fn watch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        import::find(&app).await;
        refresh(&app).await;
        let mut greeted = false;
        loop {
            let snapshot = app.state::<AppState>().snapshot();
            if !greeted && snapshot.helper == HelperStatus::Ready {
                greeted = true;
                let _ = helper::call(Request::ConnectAll { auto_only: true }).await;
            }
            let visible = ["main", "tray"]
                .iter()
                .filter_map(|label| app.get_webview_window(label))
                .any(|w| w.is_visible().unwrap_or(false));
            tokio::time::sleep(Duration::from_secs(if visible { 1 } else { 4 })).await;
            refresh(&app).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use zerohub_core::model::{NetworkView, Overlap};

    #[test]
    fn a_stopped_helper_leaves_the_list() {
        let net = NetworkView {
            id: "a".into(),
            name: "A".into(),
            managed: true,
            wanted: true,
            state: NetworkState::Connected,
            address: Some("100.64.0.1/16".parse().unwrap()),
            ..Default::default()
        };
        let installed = NetworkView { id: "system".into(), ..Default::default() };
        let left = halted(Overview { networks: vec![net, installed], ..Default::default() }).networks;
        assert_eq!(left.len(), 1);
        assert_eq!((left[0].name.as_str(), left[0].state, left[0].wanted, left[0].address), ("A", NetworkState::Off, false, None));
    }

    #[test]
    fn notifies_once() {
        let view = |state| Overview {
            networks: vec![NetworkView { id: "a".into(), name: "A".into(), managed: true, state, ..Default::default() }],
            ..Default::default()
        };
        let (on, expired) = (view(NetworkState::Connected), view(NetworkState::NeedsLogin));
        assert_eq!(news(&on, &expired).len(), 1);
        assert!(news(&expired, &expired).is_empty());
        let mut overlap = on.clone();
        overlap.overlaps.push(Overlap {
            range: "10.0.0.0/8".parse().unwrap(),
            networks: vec!["a".into(), "b".into()],
            winner: "a".into(),
            can_choose: true,
        });
        assert_eq!(news(&on, &overlap)[0].1, "Traffic for that range goes to A.");
        assert!(news(&overlap, &overlap).is_empty());
    }
}
