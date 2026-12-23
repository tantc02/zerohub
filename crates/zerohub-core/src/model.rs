//! Networks, their state, and the requests and answers of the helper.

use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

use anyhow::{Result, bail, ensure};
use ipnet::IpNet;
use serde::{Deserialize, Serialize};

/// Id under which the NetBird client that ZeroHub does not manage is reported.
pub const SYSTEM_ID: &str = "system";

/// The kind of client behind a network. NetBird is the only one so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    Netbird,
}

/// Which copy of a client runs the networks of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// The one the user installed. ZeroHub never changes it.
    Installed,
    /// The one that comes with ZeroHub.
    Managed,
    /// None, its networks stay off.
    Off,
}

/// What carries the networks of one kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceState {
    pub provider: Provider,
    pub choice: Choice,
    /// Of the copy the helper runs. None if it is missing.
    pub version: Option<String>,
    /// How many networks it can run.
    pub capacity: u32,
}

/// The color a network owns everywhere in the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hue {
    #[default]
    Blue,
    Orange,
    Teal,
    Pink,
    Purple,
    Gray,
    Green,
    Indigo,
    Cyan,
    Red,
    Amber,
    Crimson,
    Violet,
    Brown,
    Grass,
}

impl Hue {
    pub const ALL: [Self; 15] = [
        Self::Blue,
        Self::Orange,
        Self::Teal,
        Self::Pink,
        Self::Purple,
        Self::Gray,
        Self::Green,
        Self::Indigo,
        Self::Cyan,
        Self::Red,
        Self::Amber,
        Self::Crimson,
        Self::Violet,
        Self::Brown,
        Self::Grass,
    ];

    /// The first color nobody uses, or the least used one.
    pub fn next(used: &[Self]) -> Self {
        let count = |hue: &Self| used.iter().filter(|u| *u == hue).count();
        Self::ALL.into_iter().min_by_key(count).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Connect together with the app.
    pub auto_connect: bool,
    /// Use the routes other peers share.
    pub accept_routes: bool,
    pub use_dns: bool,
    pub allow_ssh: bool,
    pub block_inbound: bool,
    /// Rosenpass key exchange on top of WireGuard.
    pub quantum_resistant: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            auto_connect: true,
            accept_routes: true,
            use_dns: true,
            allow_ssh: false,
            block_inbound: false,
            quantum_resistant: false,
        }
    }
}

impl Options {
    /// Whether going from `self` to `new` needs a new connection.
    pub fn needs_reconnect(&self, new: &Self) -> bool {
        let connection = |o: &Self| (o.accept_routes, o.allow_ssh, o.block_inbound, o.quantum_resistant);
        connection(self) != connection(new)
    }
}

/// A network ZeroHub manages, as stored on disk. Fields added after the first version have
/// defaults, so that older files still load.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Network {
    pub id: String,
    #[serde(default)]
    pub provider: Provider,
    pub name: String,
    pub management_url: String,
    #[serde(default)]
    pub hue: Hue,
    /// Picks the interface name. Unique, starts at 1.
    pub slot: u32,
    pub wg_port: u16,
    #[serde(default)]
    pub options: Options,
    /// Routes the user switched off, by route id.
    #[serde(default)]
    pub disabled_routes: BTreeSet<String>,
    /// The user wants this network connected.
    pub enabled: bool,
    /// What it reached when it was last connected. None before the first time.
    #[serde(default)]
    pub reach: Option<Reach>,
}

/// The addresses behind a network. Remembered, so that networks can be compared before they connect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reach {
    /// The network's own range, where its peers are.
    pub overlay: IpNet,
    /// By route id, without exit nodes.
    pub routes: BTreeMap<String, IpNet>,
}

/// Choices that concern several networks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub exit: Option<ExitChoice>,
    /// Missing until the user or the first setup chose one.
    pub choices: BTreeMap<Provider, Choice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitChoice {
    pub network: String,
    pub route: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Off,
    Connecting,
    NeedsLogin,
    Connected,
    Error,
}

/// Why a network is in [`State::Error`], as far as it changes what the user can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// The management server did not answer. Tried again on its own.
    Unreachable,
    /// The client process ended or does not start. Waits for the user.
    Stopped,
    /// The server does not accept the setup key.
    KeyRejected,
    Other,
}

/// An error with a known [`Problem`]. Travels inside of `anyhow::Error`.
#[derive(Debug)]
pub struct Fault {
    pub problem: Problem,
    pub message: String,
}

impl Fault {
    pub fn new(problem: Problem, message: impl Into<String>) -> Self {
        Self { problem, message: message.into() }
    }

    pub fn problem_of(error: &anyhow::Error) -> Problem {
        error.downcast_ref::<Self>().map_or(Problem::Other, |fault| fault.problem)
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Fault {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    Direct,
    Relayed,
    Connecting,
    /// Reachable, but there was no traffic that needed a tunnel yet.
    Idle,
    Offline,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peer {
    pub name: String,
    pub ip: String,
    pub link: Link,
    pub latency_ms: Option<u32>,
    /// Unix time of the last change of `link`.
    pub since: Option<i64>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub id: String,
    /// None for a route that is defined by domains.
    pub range: Option<IpNet>,
    pub domains: Vec<String>,
    /// The peer that carries it, when known.
    pub via: Option<String>,
    /// In use on this device.
    pub selected: bool,
    /// Not switched off by the user. A route can be enabled and yet unused, see [`Overlap`].
    pub enabled: bool,
}

impl Route {
    pub fn is_exit(&self) -> bool {
        self.range.is_some_and(|r| r.prefix_len() == 0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsRule {
    pub domain: String,
    pub server: IpAddr,
}

/// What the interface shows for one network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetworkView {
    pub id: String,
    pub provider: Provider,
    pub name: String,
    pub management_url: String,
    pub hue: Hue,
    /// False for the client that is only observed.
    pub managed: bool,
    /// The user switched it on, whatever its state.
    pub wanted: bool,
    pub options: Options,
    pub state: State,
    pub login_url: Option<String>,
    /// Set in [`State::Error`] only.
    pub problem: Option<Problem>,
    pub error: Option<String>,
    pub address: Option<IpNet>,
    pub fqdn: Option<String>,
    pub interface: Option<String>,
    pub wg_port: Option<u16>,
    pub peers: Vec<Peer>,
    /// Bytes per second.
    pub rx_rate: u64,
    pub tx_rate: u64,
    pub routes: Vec<Route>,
    pub dns: Vec<DnsRule>,
    pub warnings: Vec<String>,
}

/// A range that networks offer although the installed client uses it. ZeroHub cannot change that.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overlap {
    pub range: IpNet,
    /// Ids of the networks that go without it.
    pub networks: Vec<String>,
}

/// Two networks that use the same addresses, so only one of them can be on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clash {
    pub networks: [String; 2],
    /// The shared ranges, the first few.
    pub ranges: Vec<IpNet>,
}

/// A network that is off because of others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptOff {
    pub network: String,
    /// The networks that were on.
    pub by: Vec<String>,
    /// It had connected before its addresses were known. Otherwise it was skipped.
    pub turned_off: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// Unix time in milliseconds.
    pub at: i64,
    pub network: String,
    pub message: String,
}

/// Where the next network would run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextNetwork {
    pub interface: String,
    pub wg_port: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Overview {
    pub helper_version: String,
    pub services: Vec<ServiceState>,
    pub networks: Vec<NetworkView>,
    pub overlaps: Vec<Overlap>,
    pub clashes: Vec<Clash>,
    /// Until the user has seen it or connects something.
    pub kept_off: Vec<KeptOff>,
    pub exit: Option<ExitChoice>,
    /// Newest first.
    pub events: Vec<Event>,
    /// None when no more networks fit.
    pub next: Option<NextNetwork>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Overview,
    Add {
        #[serde(default)]
        provider: Provider,
        name: String,
        management_url: String,
        /// The first free one if missing.
        #[serde(default)]
        hue: Option<Hue>,
    },
    Remove {
        id: String,
    },
    /// Changes the name in ZeroHub only.
    Rename {
        id: String,
        name: String,
    },
    Connect {
        id: String,
        #[serde(default)]
        setup_key: Option<String>,
        /// Networks the user agreed to turn off for this one. Refused if another one is in the way.
        #[serde(default)]
        switch: Vec<String>,
    },
    Disconnect {
        id: String,
    },
    /// Connects every network, or those that connect together with the app.
    ConnectAll {
        #[serde(default)]
        auto_only: bool,
    },
    DisconnectAll,
    SetOptions {
        id: String,
        options: Options,
    },
    SetRoute {
        id: String,
        route: String,
        enabled: bool,
    },
    SetExit {
        exit: Option<ExitChoice>,
    },
    /// The user has read why these networks are off.
    Dismiss {
        networks: Vec<String>,
    },
    /// Changes what carries the networks of one kind. Restarts them.
    Use {
        provider: Provider,
        choice: Choice,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Response {
    Overview { overview: Box<Overview> },
    Network { network: Box<NetworkView> },
    Done,
    Error { problem: Problem, message: String },
}

pub fn validate_name(name: &str) -> Result<()> {
    ensure!(!name.trim().is_empty(), "Enter a name");
    ensure!(name.chars().count() <= 64, "Use at most 64 characters");
    ensure!(!name.chars().any(char::is_control), "The name contains control characters");
    Ok(())
}

/// Returns the normalized URL. Plain http would expose the login, so only loopback may use it.
pub fn validate_management_url(raw: &str) -> Result<String> {
    let Ok(url) = url::Url::parse(raw.trim()) else {
        bail!("Start the address with https://");
    };
    ensure!(is_secure(&url), "Start the address with https://");
    ensure!(url.username().is_empty() && url.password().is_none(), "Remove the user name from the address");
    Ok(url.origin().ascii_serialization())
}

/// Whether a login page may be opened in the browser. The address comes from the management
/// server, so anything but a web page (a file, another app's scheme) is refused.
pub fn validate_login_url(raw: &str) -> Result<url::Url> {
    let url = url::Url::parse(raw)?;
    ensure!(is_secure(&url), "the server sent a login address that is not https");
    Ok(url)
}

fn is_secure(url: &url::Url) -> bool {
    let loopback = match url.host() {
        Some(url::Host::Domain(d)) => d == "localhost",
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => return false,
    };
    url.scheme() == "https" || (url.scheme() == "http" && loopback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_repeat_only_when_all_are_taken() {
        assert_eq!(Hue::next(&[]), Hue::Blue);
        assert_eq!(Hue::next(&[Hue::Blue, Hue::Teal]), Hue::Orange);
        assert_eq!(Hue::next(&Hue::ALL), Hue::Blue);
    }

    #[test]
    fn management_urls() {
        assert_eq!(validate_management_url(" https://vpn.example.com/ ").unwrap(), "https://vpn.example.com");
        assert_eq!(validate_management_url("http://127.0.0.1:8080").unwrap(), "http://127.0.0.1:8080");
        for bad in ["http://vpn.example.com", "vpn.example.com", "file:///etc/passwd", "https://u:p@example.com", ""] {
            assert!(validate_management_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn login_urls_are_web_pages() {
        assert!(validate_login_url("https://id.example.com/auth?x=1").is_ok());
        for bad in ["http://id.example.com", "file:///Applications/Calculator.app", "ms-settings:", "javascript:alert(1)"] {
            assert!(validate_login_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn older_files_load() {
        let old = r#"{"id":"a","name":"A","management_url":"https://a.b","slot":1,"wg_port":1,"client_routes":true,"enabled":true}"#;
        let net: Network = serde_json::from_str(old).unwrap();
        assert_eq!((net.provider, net.hue, net.options), (Provider::Netbird, Hue::Blue, Options::default()));
        let unknown = old.replacen('{', r#"{"provider":"other","#, 1);
        assert!(serde_json::from_str::<Network>(&unknown).is_err());
    }

    #[test]
    fn names() {
        assert!(validate_name("Công ty").is_ok());
        assert!(validate_name(" ").is_err());
        assert!(validate_name("a\nb").is_err());
    }

    #[test]
    fn preferences_survive_json() {
        let mut p = Preferences::default();
        p.exit = Some(ExitChoice { network: "a".into(), route: "b".into() });
        p.choices.insert(Provider::Netbird, Choice::Installed);
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&text).unwrap(), p);
        let old = text.replacen('{', r#"{"winners":{"10.0.0.0/8":"a"},"#, 1);
        assert_eq!(serde_json::from_str::<Preferences>(&old).unwrap(), p, "a choice of the first version is ignored");
    }
}
