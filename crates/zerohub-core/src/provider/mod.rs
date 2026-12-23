//! The interface between ZeroHub and a kind of client.
//!
//! To add one: implement [`Engine`] and [`Session`], add a variant to
//! [`model::Provider`](crate::model::Provider) and return the engine from [`engine`]. The rules
//! for routes, DNS and exit nodes need no change, they work on [`Snapshot`].

pub mod netbird;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::Result;
use async_trait::async_trait;
use ipnet::IpNet;

use crate::model::{Choice, Network, Peer, Provider, Route, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Real network interfaces; needs root or LocalSystem.
    Tunnel,
    /// No interfaces, routes or DNS, only a SOCKS5 proxy. For development and tests.
    Netstack { socks_base: u16 },
}

/// The program that runs a network.
#[derive(Clone, Debug, Default)]
pub struct Binary {
    pub path: PathBuf,
    /// Shipped with ZeroHub and carrying the patches in `patches/`.
    pub bundled: bool,
}

#[derive(Clone, Debug)]
pub struct Paths {
    pub state: PathBuf,
    pub run: PathBuf,
}

impl Paths {
    /// Exists once the network was connected. Before that, starting it would only end in a
    /// login nobody asked for. Goes away together with the state of the network.
    pub fn signed_in(&self, id: &str) -> PathBuf {
        self.state.join(id).join("signed-in")
    }
}

/// Where a client accepts commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Endpoint {
    Socket(PathBuf),
    Pipe(String),
}

#[derive(Debug)]
pub struct LaunchSpec {
    pub args: Vec<OsString>,
    pub env: Vec<(&'static str, OsString)>,
    pub endpoint: Endpoint,
    pub state_dir: PathBuf,
}

#[derive(Debug)]
pub enum LoginOutcome {
    Ready,
    /// Open `url`, then call [`Session::wait_login`] with `code`.
    NeedsBrowser { url: String, code: String },
}

/// What a client reports about its network.
#[derive(Debug, Default)]
pub struct Snapshot {
    pub state: State,
    pub error: Option<String>,
    pub management_url: String,
    pub address: Option<IpNet>,
    pub fqdn: String,
    pub interface: Option<String>,
    pub peers: Vec<Peer>,
    pub routes: Vec<Route>,
    /// Every domain the network wants to answer for.
    pub domains: Vec<String>,
}

/// The network an installed client is set to. Empty where it does not say.
#[derive(Debug, Default)]
pub struct Profile {
    pub name: String,
    pub management_url: String,
}

/// How one kind of client is started.
#[async_trait]
pub trait Engine: Send + Sync {
    /// How many networks of this kind can run next to each other.
    fn capacity(&self, choice: Choice) -> u32;
    fn interface_name(&self, slot: u32) -> String;
    fn launch_spec(&self, net: &Network, binary: &Binary, paths: &Paths, mode: Mode) -> LaunchSpec;
    /// Creates the files the client needs before its first start.
    fn prepare(&self, net: &Network, state_dir: &Path) -> Result<()>;
    /// Called while disconnected: the next connection must use no route until told to with
    /// [`Session::select_routes`].
    fn hold_routes(&self, state_dir: &Path) -> Result<()>;
    async fn attach(&self, endpoint: &Endpoint) -> Result<Box<dyn Session>>;
    /// The client the user installed without ZeroHub.
    fn installed_endpoint(&self) -> Endpoint;
}

/// A running client. Every call has a time limit.
#[async_trait]
pub trait Session: Send + Sync {
    async fn login(&self, net: &Network, setup_key: Option<&str>, hostname: &str) -> Result<LoginOutcome>;
    /// Returns once the user finished in the browser.
    async fn wait_login(&self, code: &str, hostname: &str) -> Result<()>;
    /// Starts connecting without waiting for the result.
    async fn up(&self) -> Result<()>;
    async fn down(&self) -> Result<()>;
    /// Takes this device out of the network.
    async fn deregister(&self) -> Result<()>;
    async fn snapshot(&self) -> Result<Snapshot>;
    /// Only for the installed client.
    async fn profile(&self) -> Result<Profile>;
    async fn select_routes(&self, ids: Vec<String>, selected: bool) -> Result<()>;
}

pub fn engine(provider: Provider) -> &'static dyn Engine {
    match provider {
        Provider::Netbird => &netbird::NetBird,
    }
}
