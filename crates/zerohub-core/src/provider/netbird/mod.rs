//! NetBird: one daemon per network, controlled over its gRPC interface.

mod client;
mod launch;

use std::path::Path;

use anyhow::Result;
use async_trait::async_trait;

use super::{Binary, Endpoint, Engine, LaunchSpec, Mode, Paths, Session};
use crate::model::Network;

pub use client::{Client, InstalledProfile};

/// The oldest client the helper can use: the build that comes with ZeroHub, see
/// scripts/build-netbird.sh.
pub const MIN_VERSION: &str = "0.85.2";

/// Whether `version`, as printed by `netbird version`, is recent enough.
pub fn is_supported(version: &str) -> bool {
    let numbers = |v: &str| v.trim().split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u32>>>();
    numbers(version).is_some_and(|v| Some(v) >= numbers(MIN_VERSION))
}

pub struct NetBird;

#[async_trait]
impl Engine for NetBird {
    fn capacity(&self, binary: Option<&Binary>) -> u32 {
        launch::capacity(binary)
    }

    fn interface_name(&self, slot: u32) -> String {
        launch::interface_name(slot)
    }

    fn launch_spec(&self, net: &Network, binary: &Binary, paths: &Paths, mode: Mode) -> LaunchSpec {
        launch::spec(net, binary, paths, mode)
    }

    fn prepare(&self, net: &Network, state_dir: &Path) -> Result<()> {
        launch::seed_state(net, state_dir)
    }

    fn hold_routes(&self, state_dir: &Path) -> Result<()> {
        launch::hold_routes(state_dir)
    }

    async fn attach(&self, endpoint: &Endpoint) -> Result<Box<dyn Session>> {
        Ok(Box::new(Client::connect(endpoint).await?))
    }

    fn installed_endpoint(&self) -> Endpoint {
        if cfg!(windows) { Endpoint::Pipe("netbird".into()) } else { Endpoint::Socket("/var/run/netbird.sock".into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_supported("0.85.2\n") && is_supported("0.100.0") && is_supported("1.0.0"));
        assert!(!is_supported("0.85.1") && !is_supported("0.9.9") && !is_supported("development") && !is_supported(""));
    }
}
