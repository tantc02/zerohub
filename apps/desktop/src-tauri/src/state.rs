//! The snapshot both windows show, and the loop that keeps it current.

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;
use zerohub_core::model::{Overview, Request, State as NetworkState};
use zerohub_core::provider::netbird::InstalledProfile;

use crate::helper::{self, Seen};
use crate::settings::Settings;
use crate::{import, tray, window};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HelperStatus {
    Ready,
    #[default]
    Missing,
    Outdated,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Snapshot {
    platform: &'static str,
    version: &'static str,
    pub helper: HelperStatus,
    pub overview: Overview,
    pub settings: Settings,
    launch_at_login: bool,
    pub reduce_transparency: bool,
    importable: usize,
}

#[derive(Default)]
pub struct AppState {
    snapshot: Mutex<Snapshot>,
    /// Networks added in this session that never got past their first login.
    fresh: Mutex<HashSet<String>>,
    pub profiles: Mutex<Vec<InstalledProfile>>,
    pub quitting: std::sync::atomic::AtomicBool,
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
    let (helper, overview) = match helper::look().await {
        Seen::Ready(overview) => (HelperStatus::Ready, *overview),
        Seen::Missing => (HelperStatus::Missing, Overview::default()),
        Seen::Outdated => (HelperStatus::Outdated, Overview::default()),
    };
    let state = app.state::<AppState>();
    let importable = import::missing(&lock(&state.profiles), &overview).count();
    let launch_at_login = app.autolaunch().is_enabled().unwrap_or(false);
    let reduce_transparency = window::reduce_transparency();
    let (old, new) = {
        let mut current = lock(&state.snapshot);
        let new = Snapshot {
            platform: std::env::consts::OS,
            version: env!("CARGO_PKG_VERSION"),
            helper,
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
