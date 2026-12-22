//! Finds the profiles of an installed NetBird. Only names and addresses are read: the new
//! networks get keys of their own, and the installed client stays as it is.

use std::time::Duration;

use anyhow::Result;
use tauri::{AppHandle, Manager};
use zerohub_core::model::{Overview, Provider, Request, validate_management_url};
use zerohub_core::provider::engine;
use zerohub_core::provider::netbird::{Client, InstalledProfile};

use crate::helper;
use crate::state::AppState;

fn username() -> Option<String> {
    if cfg!(windows) {
        Some(format!("{}\\{}", std::env::var("USERDOMAIN").ok()?, std::env::var("USERNAME").ok()?))
    } else {
        std::env::var("USER").ok()
    }
}

pub async fn find(app: &AppHandle) {
    let read = async {
        let client = Client::connect(&engine(Provider::Netbird).installed_endpoint()).await.ok()?;
        client.profiles(&username()?).await.ok()
    };
    if let Ok(Some(found)) = tokio::time::timeout(Duration::from_secs(5), read).await {
        *app.state::<AppState>().profiles.lock().unwrap_or_else(|p| p.into_inner()) = found;
    }
}

/// Profiles whose server is not in ZeroHub yet, with the normalized address.
pub fn missing<'a>(
    profiles: &'a [InstalledProfile],
    overview: &'a Overview,
) -> impl Iterator<Item = (&'a InstalledProfile, String)> {
    profiles.iter().filter_map(|p| Some((p, validate_management_url(&p.management_url).ok()?))).filter(|(_, url)| {
        overview.networks.iter().all(|n| !n.managed || n.management_url != *url)
    })
}

fn title(profile: &InstalledProfile, url: &str) -> String {
    if profile.name != "default" {
        return profile.name.clone();
    }
    let host = url.split("://").last().unwrap_or(url);
    if host == "api.netbird.io" { "NetBird Cloud".into() } else { host.into() }
}

pub fn names(profiles: &[InstalledProfile], overview: &Overview) -> Vec<String> {
    missing(profiles, overview).map(|(p, url)| title(p, &url)).collect()
}

pub async fn run(app: &AppHandle) -> Result<()> {
    let wanted: Vec<_> = {
        let state = app.state::<AppState>();
        let overview = state.snapshot().overview;
        let profiles = state.profiles.lock().unwrap_or_else(|p| p.into_inner());
        missing(&profiles, &overview).map(|(p, url)| (title(p, &url), url)).collect()
    };
    for (name, management_url) in wanted {
        helper::call(Request::Add { provider: Provider::Netbird, name, management_url, hue: None }).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zerohub_core::model::NetworkView;

    #[test]
    fn offers_only_new_servers() {
        let profile = |name: &str, url: &str| InstalledProfile { name: name.into(), management_url: url.into(), active: false };
        let profiles = [
            profile("default", "https://api.netbird.io:443"),
            profile("work", "https://vpn.example.com:443"),
            profile("bad", "http://vpn.example.com"),
        ];
        let known = NetworkView { managed: true, management_url: "https://vpn.example.com".into(), ..Default::default() };
        let overview = Overview { networks: vec![known], ..Default::default() };
        assert_eq!(names(&profiles, &overview), ["NetBird Cloud"]);
    }
}
