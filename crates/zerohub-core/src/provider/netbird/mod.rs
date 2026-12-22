//! NetBird: one daemon per network, controlled over its gRPC interface.

mod client;
mod launch;

use std::path::Path;

use anyhow::Result;
use async_trait::async_trait;

use super::{Binary, Endpoint, Engine, LaunchSpec, Mode, Paths, Session};
use crate::model::Network;

pub use client::{Client, InstalledProfile};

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
