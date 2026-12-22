//! NetBird: one daemon per network, controlled over its gRPC interface.

mod client;
pub mod installed;
mod launch;

use std::path::Path;

use anyhow::Result;
use async_trait::async_trait;

use super::{Binary, Endpoint, Engine, LaunchSpec, Mode, Paths, Session};
use crate::model::{Choice, Network};

pub use client::{Client, InstalledProfile};

/// The build that comes with ZeroHub, see scripts/build-netbird.sh.
pub const BUNDLED_VERSION: &str = "0.85.2";

pub struct NetBird;

#[async_trait]
impl Engine for NetBird {
    fn capacity(&self, choice: Choice) -> u32 {
        launch::capacity(choice)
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
