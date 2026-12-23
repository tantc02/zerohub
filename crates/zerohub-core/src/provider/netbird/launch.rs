//! How a NetBird daemon is started so that it shares nothing with the others on the host.

use std::path::Path;

use anyhow::{Context, Result};
use serde_json::json;

use super::super::{Binary, Endpoint, LaunchSpec, Mode, Paths};
use crate::model::{Choice, Network};

/// NetBird removes every host route carrying its flag on each connect, whoever added it. macOS
/// has three flags and an installed client uses the first, which leaves two. The bundled build
/// can run without a flag and then removes nothing. On Windows all daemons of an unchanged
/// NetBird use the same network adapter, so none fits next to an installed one.
pub fn capacity(choice: Choice) -> u32 {
    match choice {
        Choice::Managed => 32,
        Choice::Installed if cfg!(target_os = "macos") => 2,
        Choice::Installed | Choice::Off => 0,
    }
}

pub fn interface_name(slot: u32) -> String {
    if cfg!(target_os = "macos") { format!("utun{}", 100 + slot) } else { format!("zerohub{slot}") }
}

pub fn spec(net: &Network, binary: &Binary, paths: &Paths, mode: Mode) -> LaunchSpec {
    let state_dir = paths.state.join(&net.id);
    let endpoint = if cfg!(windows) {
        Endpoint::Pipe(format!("zerohub-{}", net.id))
    } else {
        Endpoint::Socket(paths.run.join(format!("{}.sock", net.id)))
    };
    let address = match &endpoint {
        Endpoint::Socket(p) => format!("unix://{}", p.display()),
        Endpoint::Pipe(n) => format!("npipe://{n}"),
    };
    let mut env = vec![
        ("NB_STATE_DIR", state_dir.clone().into()),
        ("NB_RUNTIME_DIR", state_dir.join("run").into()),
        ("NB_DISABLE_SSH_CONFIG", "true".into()),
        // A scoped default route installed by one daemon is reused by the next and vanishes
        // with the first. Legacy routing installs none.
        ("NB_USE_LEGACY_ROUTING", "true".into()),
    ];
    if cfg!(target_os = "macos") {
        let flag = if binary.bundled { 0 } else { net.slot + 1 };
        env.push(("NB_ROUTE_PROTO_FLAG", flag.to_string().into()));
    }
    if cfg!(windows) {
        // Read by the bundled build only, see patches/netbird.
        let guid = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_OID, format!("zerohub-{}", net.id).as_bytes());
        env.push(("NB_WINDOWS_ADAPTER_GUID", format!("{{{guid}}}").into()));
        env.push(("NB_WINDOWS_FIREWALL_RULE_NAME", format!("ZeroHub-{}", net.id).into()));
    }
    if let Mode::Netstack { socks_base } = mode {
        env.push(("NB_USE_NETSTACK_MODE", "true".into()));
        env.push(("NB_SOCKS5_LISTENER_PORT", (u32::from(socks_base) + net.slot).to_string().into()));
    }
    let args = vec![
        "service".into(),
        "run".into(),
        "--daemon-addr".into(),
        address.into(),
        "--log-file".into(),
        state_dir.join("client.log").into(),
    ];
    LaunchSpec { args, env, endpoint, state_dir }
}

/// Creates the state directory with a first profile. Without one, NetBird copies the profile of
/// an old installation, private key included, and comes up as that peer.
pub fn seed_state(net: &Network, state_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(state_dir.join("run"))?;
    let profile = state_dir.join("default.json");
    if profile.exists() {
        return Ok(());
    }
    let url = url::Url::parse(&net.management_url)?;
    let host = url.host_str().context("the management address has no host")?;
    let port = url.port_or_known_default().context("the management address has no port")?;
    let seed = json!({
        "ManagementURL": { "Scheme": url.scheme(), "Host": format!("{host}:{port}") },
        "WgIface": interface_name(net.slot),
        "WgPort": net.wg_port,
        "DisableAutoConnect": true,
        "DisableDNS": true,
        "DisableServerRoutes": true,
        "DisableClientRoutes": !net.options.accept_routes,
        "ServerSSHAllowed": false,
    });
    crate::ipc::write_private(&profile, &serde_json::to_vec_pretty(&seed)?)
}

/// Makes the next connection start without any route. NetBird turns every route on by default,
/// also exit nodes, and would hold them until the helper has compared them with other networks.
pub fn hold_routes(state_dir: &Path) -> Result<()> {
    let file = state_dir.join("state.json");
    let mut state = std::fs::read(&file)
        .ok()
        .and_then(|data| serde_json::from_slice::<serde_json::Map<_, _>>(&data).ok())
        // Missing, or damaged and then replaced by NetBird as well.
        .unwrap_or_default();
    state.insert("routeselector_state".into(), json!({ "deselect_all": true }));
    crate::ipc::write_private(&file, &serde_json::to_vec(&state)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Hue, Options, Provider};

    fn network(id: &str, slot: u32) -> Network {
        Network {
            id: id.into(),
            provider: Provider::Netbird,
            name: id.into(),
            management_url: "https://vpn.example.com".into(),
            hue: Hue::Blue,
            slot,
            wg_port: 50000,
            options: Options::default(),
            disabled_routes: Default::default(),
            enabled: true,
            reach: None,
        }
    }

    fn env(id: &str, slot: u32, bundled: bool) -> LaunchSpec {
        let paths = Paths { state: "/state".into(), run: "/run".into() };
        spec(&network(id, slot), &Binary { path: "/nb".into(), bundled }, &paths, Mode::Tunnel)
    }

    #[test]
    fn daemons_share_nothing() {
        let (a, b) = (env("a", 1, false), env("b", 2, false));
        assert_ne!(a.endpoint, b.endpoint);
        let same: Vec<_> = a.env.iter().filter(|e| b.env.contains(e)).map(|e| e.0).collect();
        assert_eq!(same, ["NB_DISABLE_SSH_CONFIG", "NB_USE_LEGACY_ROUTING"]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn route_flag_never_matches_the_installed_client() {
        let flag = |s: LaunchSpec| s.env.into_iter().find(|e| e.0 == "NB_ROUTE_PROTO_FLAG").unwrap().1;
        assert_eq!([flag(env("a", 1, false)), flag(env("b", 2, false))], ["2", "3"]);
        assert_eq!(flag(env("c", 9, true)), "0");
        assert_eq!((capacity(Choice::Installed), capacity(Choice::Managed), capacity(Choice::Off)), (2, 32, 0));
    }

    #[test]
    fn seed_is_written_once_and_private() {
        let dir = std::env::temp_dir().join(format!("zerohub-test-{}", uuid::Uuid::new_v4()));
        seed_state(&network("a", 1), &dir).unwrap();
        let file = dir.join("default.json");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("vpn.example.com:443"));
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&file).unwrap().permissions()) & 0o777, 0o600);
        std::fs::write(&file, "kept").unwrap();
        seed_state(&network("a", 1), &dir).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "kept");
        std::fs::write(dir.join("state.json"), r#"{"dns_state":{"a":1},"routeselector_state":null}"#).unwrap();
        hold_routes(&dir).unwrap();
        let state = std::fs::read_to_string(dir.join("state.json")).unwrap();
        assert_eq!(state, r#"{"dns_state":{"a":1},"routeselector_state":{"deselect_all":true}}"#);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
