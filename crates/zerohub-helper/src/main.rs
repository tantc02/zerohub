//! ZeroHub's privileged part: runs one client per network and keeps them apart.

mod board;
mod clients;
mod hostdns;
mod manager;
mod platform;
mod server;
mod store;
mod system;
mod task;

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use zerohub_core::model::{Choice, Provider};
use zerohub_core::provider::{Endpoint, Mode, Paths, engine};

use clients::Clients;
use manager::{Config, Manager};

const USAGE: &str = "\
usage: zerohub-helper install --owner <uid or SID> --client <client>
                                                     install and start the service (administrator)
       zerohub-helper install-client <client>        put only a NetBird in place (administrator)
                 <client>: managed, the one that comes with ZeroHub
                           installed, the user's own although NetBird did not sign it
                           none, the helper takes the user's own if NetBird signed it
       zerohub-helper restart                        restart the service (administrator)
       zerohub-helper uninstall                      stop and remove the service, keep the networks
       zerohub-helper run --owner <uid or SID>       run in the foreground (administrator)
       zerohub-helper dev --dir <dir> --netbird <path>   run without privileges or network interfaces";

fn flag(args: &[String], name: &str) -> Result<String> {
    let at = args.iter().position(|a| a == name).with_context(|| format!("{name} is missing\n{USAGE}"))?;
    args.get(at + 1).cloned().with_context(|| format!("{name} needs a value"))
}

fn client(value: &str) -> Result<Option<Choice>> {
    Ok(match value {
        "managed" => Some(Choice::Managed),
        "installed" => Some(Choice::Installed),
        "none" => None,
        _ => bail!("unknown client {value}\n{USAGE}"),
    })
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("install") => platform::install(&flag(&args, "--owner")?, client(&flag(&args, "--client")?)?),
        Some("install-client") => platform::install_client(client(&flag(&args, "install-client")?)?),
        Some("restart") => platform::restart(),
        Some("uninstall") => platform::uninstall(),
        Some("run") => {
            let owner = flag(&args, "--owner")?;
            run_privileged(&owner, platform::stop_signal())
        }
        #[cfg(windows)]
        Some("service") => platform::run_service(),
        Some("dev") => {
            let installed = flag(&args, "--installed").ok().map(|socket| Endpoint::Socket(socket.into()));
            dev(PathBuf::from(flag(&args, "--dir")?), PathBuf::from(flag(&args, "--netbird")?), installed)
        }
        _ => bail!("{USAGE}"),
    }
}

pub fn run_privileged(owner: &str, stop: impl Future<Output = ()>) -> Result<()> {
    platform::prepare()?;
    let cfg = Config {
        paths: platform::paths(),
        clients: Clients::default(),
        mode: Mode::Tunnel,
        hostname: platform::hostname(),
        installed: Some(engine(Provider::Netbird).installed_endpoint()),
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

/// `installed`: a daemon that plays the client of the user. The real one is never touched.
fn dev(dir: PathBuf, netbird: PathBuf, installed: Option<Endpoint>) -> Result<()> {
    platform::refuse_admin()?;
    let dir = std::path::absolute(dir)?;
    std::fs::create_dir_all(&dir)?;
    let cfg = Config {
        paths: Paths { state: dir.join("state"), run: dir.join("run") },
        clients: Clients::fixed(netbird),
        mode: Mode::Netstack { socks_base: 12080 },
        hostname: "zerohub-dev".into(),
        installed,
    };
    let addr = platform::dev_addr(&dir);
    println!("listening on {addr}");
    run(cfg, &addr, &zerohub_core::ipc::current_owner()?, platform::stop_signal())
}
