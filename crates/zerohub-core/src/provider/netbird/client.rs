//! gRPC client for one NetBird daemon.

use std::time::Duration;

use anyhow::{Context, Result};
use async_trait::async_trait;
use hyper_util::rt::TokioIo;
use tonic::transport::{Channel, Uri};

use super::super::{Endpoint, LoginOutcome, Profile, Session, Snapshot};
use super::launch::interface_name;
use crate::dns::wanted_domains;
use crate::model::{Fault, Link, Network, Peer, Problem, Route, State};

#[allow(clippy::all, dead_code, deprecated)]
mod pb {
    tonic::include_proto!("daemon");
}
use pb::daemon_service_client::DaemonServiceClient;

const RPC_TIMEOUT: Duration = Duration::from_secs(10);
/// Login talks to the management server.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(45);
const BROWSER_TIMEOUT: Duration = Duration::from_secs(600);

#[cfg(unix)]
async fn dial(endpoint: Endpoint) -> std::io::Result<TokioIo<tokio::net::UnixStream>> {
    match endpoint {
        Endpoint::Socket(p) => Ok(TokioIo::new(tokio::net::UnixStream::connect(p).await?)),
        Endpoint::Pipe(_) => Err(std::io::ErrorKind::Unsupported.into()),
    }
}

#[cfg(windows)]
async fn dial(endpoint: Endpoint) -> std::io::Result<TokioIo<tokio::net::windows::named_pipe::NamedPipeClient>> {
    let Endpoint::Pipe(name) = endpoint else {
        return Err(std::io::ErrorKind::Unsupported.into());
    };
    // Only administrators can create pipes under this prefix, so nobody can pose as the daemon.
    let path = format!(r"\\.\pipe\ProtectedPrefix\Administrators\{name}");
    Ok(TokioIo::new(crate::ipc::open_pipe(&path).await?))
}

async fn limit<T>(
    what: &str,
    max: Duration,
    call: impl Future<Output = Result<tonic::Response<T>, tonic::Status>>,
) -> Result<T> {
    match tokio::time::timeout(max, call).await {
        Ok(Ok(r)) => Ok(r.into_inner()),
        Ok(Err(status)) => Err(anyhow::anyhow!("{what}: {}", status.message())),
        Err(_) => Err(anyhow::anyhow!("{what}: no answer within {} s", max.as_secs())),
    }
}

/// Tells the failures of a login apart by their text, the daemon has no codes for them.
fn login_error(error: anyhow::Error, with_key: bool) -> anyhow::Error {
    let text = format!("{error:#}");
    let has = |parts: &[&str]| parts.iter().any(|p| text.contains(p));
    if with_key && has(&["setup key", "setup-key"]) {
        Fault::new(Problem::KeyRejected, text).into()
    } else if has(&["deadline exceeded", "no answer within", "dial context", "connection refused", "no such host"]) {
        Fault::new(Problem::Unreachable, text).into()
    } else {
        error
    }
}

/// A profile of the installed client. Holds no keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledProfile {
    pub name: String,
    pub management_url: String,
    pub active: bool,
}

impl InstalledProfile {
    /// What to call its network. `url` is the normalized address.
    pub fn title(name: &str, url: &str) -> String {
        if name != "default" {
            return name.to_owned();
        }
        let host = url.split("://").last().unwrap_or(url);
        if host == "api.netbird.io" { "NetBird Cloud".into() } else { host.to_owned() }
    }
}

#[derive(Clone)]
pub struct Client {
    client: DaemonServiceClient<Channel>,
}

impl Client {
    pub async fn connect(endpoint: &Endpoint) -> Result<Self> {
        let endpoint = endpoint.clone();
        // The URI is unused, the connector decides where to go.
        let channel = tonic::transport::Endpoint::from_static("http://netbird")
            .connect_timeout(Duration::from_secs(5))
            .connect_with_connector(tower::service_fn(move |_: Uri| dial(endpoint.clone())))
            .await
            .context("the NetBird daemon is not reachable")?;
        Ok(Self { client: DaemonServiceClient::new(channel).max_decoding_message_size(64 << 20) })
    }

    fn rpc(&self) -> DaemonServiceClient<Channel> {
        self.client.clone()
    }

    /// Profiles of `username` in the installed client.
    pub async fn profiles(&self, username: &str) -> Result<Vec<InstalledProfile>> {
        let req = pb::ListProfilesRequest { username: username.to_owned() };
        let list = limit("profiles", RPC_TIMEOUT, self.rpc().list_profiles(req)).await?;
        let mut out = vec![];
        for p in list.profiles {
            let req = pb::GetConfigRequest { profile_name: p.id.clone(), username: username.to_owned() };
            if let Ok(config) = limit("profile", RPC_TIMEOUT, self.rpc().get_config(req)).await {
                out.push(InstalledProfile { name: p.name, management_url: config.management_url, active: p.is_active });
            }
        }
        Ok(out)
    }
}

#[async_trait]
impl Session for Client {
    async fn login(&self, net: &Network, setup_key: Option<&str>, hostname: &str) -> Result<LoginOutcome> {
        let o = &net.options;
        let req = pb::LoginRequest {
            setup_key: setup_key.unwrap_or_default().to_owned(),
            management_url: net.management_url.clone(),
            hostname: hostname.to_owned(),
            is_unix_desktop_client: true,
            interface_name: Some(interface_name(net.slot)),
            wireguard_port: Some(net.wg_port.into()),
            // The helper connects explicitly: a daemon that retries on its own with a dead URL
            // makes every later login wait.
            disable_auto_connect: Some(true),
            disable_dns: Some(true),
            disable_server_routes: Some(true),
            disable_client_routes: Some(!o.accept_routes),
            server_ssh_allowed: Some(o.allow_ssh),
            block_inbound: Some(o.block_inbound),
            rosenpass_enabled: Some(o.quantum_resistant),
            // Peers without Rosenpass stay reachable.
            rosenpass_permissive: Some(o.quantum_resistant),
            ..Default::default()
        };
        let r = limit("login", LOGIN_TIMEOUT, self.rpc().login(req))
            .await
            .map_err(|e| login_error(e, setup_key.is_some()))?;
        if !r.needs_sso_login {
            return Ok(LoginOutcome::Ready);
        }
        let url = if r.verification_uri_complete.is_empty() { r.verification_uri } else { r.verification_uri_complete };
        Ok(LoginOutcome::NeedsBrowser { url, code: r.user_code })
    }

    async fn wait_login(&self, code: &str, hostname: &str) -> Result<()> {
        let req = pb::WaitSsoLoginRequest { user_code: code.to_owned(), hostname: hostname.to_owned() };
        limit("browser login", BROWSER_TIMEOUT, self.rpc().wait_sso_login(req)).await?;
        Ok(())
    }

    async fn up(&self) -> Result<()> {
        let req = pb::UpRequest { r#async: true, ..Default::default() };
        limit("connect", RPC_TIMEOUT, self.rpc().up(req)).await?;
        Ok(())
    }

    async fn down(&self) -> Result<()> {
        limit("disconnect", RPC_TIMEOUT, self.rpc().down(pb::DownRequest {})).await?;
        Ok(())
    }

    async fn deregister(&self) -> Result<()> {
        limit("deregister", RPC_TIMEOUT, self.rpc().logout(pb::LogoutRequest::default())).await?;
        Ok(())
    }

    async fn snapshot(&self) -> Result<Snapshot> {
        let req = pb::StatusRequest { get_full_peer_status: true, ..Default::default() };
        let r = limit("status", RPC_TIMEOUT, self.rpc().status(req)).await?;
        let full = r.full_status.unwrap_or_default();
        let local = full.local_peer_state.unwrap_or_default();
        let mgmt = full.management_state.unwrap_or_default();
        let state = match r.status.as_str() {
            "Connected" => State::Connected,
            "Connecting" => State::Connecting,
            "NeedsLogin" | "SessionExpired" => State::NeedsLogin,
            "LoginFailed" => State::Error,
            _ => State::Off,
        };
        let mut routes = vec![];
        if state == State::Connected {
            let nets = limit("networks", RPC_TIMEOUT, self.rpc().list_networks(pb::ListNetworksRequest {})).await?;
            routes = nets.routes.into_iter().map(|n| route(n, &full.peers)).collect();
        }
        let nameserver_domains: Vec<String> =
            full.dns_servers.into_iter().filter(|g| g.enabled).flat_map(|g| g.domains).collect();
        Ok(Snapshot {
            state,
            error: Some(mgmt.error).filter(|e| !e.is_empty()),
            management_url: mgmt.url,
            address: local.ip.parse().ok(),
            domains: wanted_domains(&local.fqdn, &nameserver_domains, &routes),
            fqdn: local.fqdn,
            interface: r.running_config.map(|c| c.interface_name).filter(|n| !n.is_empty()),
            peers: full.peers.into_iter().map(peer).collect(),
            routes,
        })
    }

    async fn profile(&self) -> Result<Profile> {
        let active = limit("profile", RPC_TIMEOUT, self.rpc().get_active_profile(pb::GetActiveProfileRequest {})).await?;
        let id = if active.id.is_empty() { active.profile_name.clone() } else { active.id };
        let req = pb::GetConfigRequest { profile_name: id, username: active.username };
        let config = limit("profile", RPC_TIMEOUT, self.rpc().get_config(req)).await?;
        let url = crate::model::validate_management_url(&config.management_url).unwrap_or(config.management_url);
        let name = if url.is_empty() { active.profile_name } else { InstalledProfile::title(&active.profile_name, &url) };
        Ok(Profile { name, management_url: url })
    }

    async fn select_routes(&self, ids: Vec<String>, selected: bool) -> Result<()> {
        let req = pb::SelectNetworksRequest { network_i_ds: ids, append: true, all: false };
        if selected {
            limit("select routes", RPC_TIMEOUT, self.rpc().select_networks(req)).await?;
        } else {
            limit("deselect routes", RPC_TIMEOUT, self.rpc().deselect_networks(req)).await?;
        }
        Ok(())
    }
}

fn peer(p: pb::PeerState) -> Peer {
    let link = match (p.conn_status.as_str(), p.relayed) {
        ("Connected", false) => Link::Direct,
        ("Connected", true) => Link::Relayed,
        ("Connecting", _) => Link::Connecting,
        ("Idle", _) => Link::Idle,
        _ => Link::Offline,
    };
    let latency = p.latency.filter(|_| matches!(link, Link::Direct | Link::Relayed));
    Peer {
        name: p.fqdn.split('.').next().filter(|n| !n.is_empty()).unwrap_or(&p.ip).to_owned(),
        ip: p.ip,
        link,
        latency_ms: latency
            .map(|l| (l.seconds.max(0) * 1000) as u32 + (l.nanos.max(0) as u32).div_ceil(1_000_000))
            .filter(|ms| *ms > 0),
        since: p.conn_status_update.map(|t| t.seconds).filter(|s| *s > 0),
        rx_bytes: p.bytes_rx.max(0) as u64,
        tx_bytes: p.bytes_tx.max(0) as u64,
    }
}

fn route(n: pb::Network, peers: &[pb::PeerState]) -> Route {
    // An exit node covering both families is written as "0.0.0.0/0, ::/0".
    let range = n.range.split(',').next().and_then(|r| r.trim().parse().ok()).filter(|_| n.domains.is_empty());
    let via = peers
        .iter()
        .find(|p| p.networks.iter().any(|r| *r == n.range || range.is_some_and(|x: ipnet::IpNet| *r == x.to_string())))
        .map(|p| p.fqdn.split('.').next().unwrap_or_default().to_owned())
        .filter(|v| !v.is_empty());
    Route { id: n.id, range, domains: n.domains, via, selected: n.selected, enabled: true }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_stack_exit_node_is_recognized() {
        let n = pb::Network { id: "exit".into(), range: "0.0.0.0/0, ::/0".into(), selected: false, ..Default::default() };
        let router = pb::PeerState { fqdn: "gw.example".into(), networks: vec!["0.0.0.0/0".into()], ..Default::default() };
        let r = route(n, &[router]);
        assert!(r.is_exit());
        assert_eq!(r.via.as_deref(), Some("gw"));
    }

    #[test]
    fn login_failures() {
        let problem = |text: &str, key| Fault::problem_of(&login_error(anyhow::anyhow!("login: {text}"), key));
        assert_eq!(problem("couldn't add peer: setup key is invalid", true), Problem::KeyRejected);
        assert_eq!(problem("create connection: dial context: context deadline exceeded", true), Problem::Unreachable);
        assert_eq!(problem("no answer within 45 s", false), Problem::Unreachable);
        assert_eq!(problem("peer is blocked", false), Problem::Other);
    }

    #[test]
    fn peer_states() {
        let p = |status: &str, relayed| {
            peer(pb::PeerState { conn_status: status.into(), relayed, ip: "100.64.0.1".into(), ..Default::default() })
        };
        assert_eq!(p("Connected", true).link, Link::Relayed);
        assert_eq!(p("Idle", false).link, Link::Idle);
        assert_eq!(p("Disconnected", false).link, Link::Offline);
        assert_eq!(p("Idle", false).name, "100.64.0.1");
    }
}
