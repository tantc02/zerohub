//! ZeroHub's privileged part: runs one client per network and keeps them apart.

mod board;
mod hostdns;
mod manager;
mod platform;
mod server;
mod store;
mod system;
mod task;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use zerohub_core::provider::{Binary, Mode, Paths};

use manager::{Config, Manager};

const USAGE: &str = "\
usage: zerohub-helper install --owner <uid or SID>   install and start the service (administrator)
       zerohub-helper install-client                 put only the NetBird client in place (administrator)
       zerohub-helper restart                        restart the service (administrator)
       zerohub-helper uninstall                      stop and remove the service, keep the networks
       zerohub-helper run --owner <uid or SID>       run in the foreground (administrator)
       zerohub-helper dev --dir <dir> --netbird <path>   run without privileges or network interfaces";

fn flag(args: &[String], name: &str) -> Result<String> {
    let at = args.iter().position(|a| a == name).with_context(|| format!("{name} is missing\n{USAGE}"))?;
    args.get(at + 1).cloned().with_context(|| format!("{name} needs a value"))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("install") => platform::install(&flag(&args, "--owner")?),
        Some("install-client") => platform::install_client(),
        Some("restart") => platform::restart(),
        Some("uninstall") => platform::uninstall(),
        Some("run") => {
            let owner = flag(&args, "--owner")?;
            run_privileged(&owner, platform::stop_signal())
        }
        #[cfg(windows)]
        Some("service") => platform::run_service(),
        Some("dev") => dev(PathBuf::from(flag(&args, "--dir")?), PathBuf::from(flag(&args, "--netbird")?)),
        _ => bail!("{USAGE}"),
    }
}

pub fn run_privileged(owner: &str, stop: impl Future<Output = ()>) -> Result<()> {
    platform::prepare()?;
    let cfg = Config {
        paths: platform::paths(),
        binary: platform::client_binary()?,
        mode: Mode::Tunnel,
        hostname: platform::hostname(),
    };
    run(cfg, zerohub_core::ipc::HELPER_ADDR, owner, stop)
}

fn run(cfg: Config, addr: &str, owner: &str, stop: impl Future<Output = ()>) -> Result<()> {
    tokio::runtime::Runtime::new()?.block_on(async {
        let manager = Manager::start(cfg).await?;
        let result = tokio::select! {
            r = server::listen(addr, owner, manager.clone()) => r,
            () = stop => Ok(()),
        };
        manager.shutdown().await;
        result
    })
}

fn dev(dir: PathBuf, netbird: PathBuf) -> Result<()> {
    platform::refuse_admin()?;
    let dir = std::path::absolute(dir)?;
    std::fs::create_dir_all(&dir)?;
    let cfg = Config {
        paths: Paths { state: dir.join("state"), run: dir.join("run") },
        binary: Binary { path: netbird, bundled: false },
        mode: Mode::Netstack { socks_base: 12080 },
        hostname: "zerohub-dev".into(),
    };
    let addr = platform::dev_addr(&dir);
    println!("listening on {addr}");
    run(cfg, &addr, &zerohub_core::ipc::current_owner()?, platform::stop_signal())
}
