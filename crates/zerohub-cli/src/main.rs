//! Command line client of the helper.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use zerohub_core::ipc::{HELPER_ADDR, call};
use zerohub_core::model::{Choice, ExitChoice, Link, NetworkView, Options, Overview, Provider, Request, Response, State};

const USAGE: &str = "\
usage: zerohub list
       zerohub add <name> <management-url> [--no-routes]
       zerohub connect <name> [--setup-key-file <file>]
       zerohub switch <name>              connects it and turns off networks with the same addresses
       zerohub disconnect <name>
       zerohub exit <name> <route-id>     send internet traffic through an exit node
       zerohub exit none
       zerohub use installed|managed|off  which NetBird runs the networks
       zerohub status --json
       zerohub log
       zerohub rename <name> <new-name>   changes the name in ZeroHub only
       zerohub remove <name>      also takes this computer out of the network";

struct Client(String);

impl Client {
    async fn call(&self, request: Request) -> Result<Response> {
        match call(&self.0, &request).await? {
            Response::Error { message, .. } => bail!("{message}"),
            response => Ok(response),
        }
    }

    async fn overview(&self) -> Result<Overview> {
        match self.call(Request::Overview).await? {
            Response::Overview { overview } => Ok(*overview),
            _ => bail!("unexpected answer from the helper"),
        }
    }

    async fn find(&self, name: &str) -> Result<NetworkView> {
        let mut found = self.overview().await?.networks.into_iter().filter(|n| n.managed && (n.name == name || n.id == name));
        let first = found.next().with_context(|| format!("no network \"{name}\""))?;
        if found.next().is_some() {
            bail!("several networks are named \"{name}\", use the id");
        }
        Ok(first)
    }
}

fn print(n: &NetworkView) {
    let connected = n.peers.iter().filter(|p| matches!(p.link, Link::Direct | Link::Relayed)).count();
    println!(
        "{:<14} {:<12} {:<20} {:<14} {}/{} peers  {}",
        n.name,
        format!("{:?}", n.state),
        n.address.map(|a| a.to_string()).unwrap_or_default(),
        n.interface.as_deref().unwrap_or_default(),
        connected,
        n.peers.len(),
        if n.managed { n.id.as_str() } else { "(not managed by ZeroHub)" },
    );
    for (label, value) in [("error", n.error.as_ref()), ("log in at", n.login_url.as_ref())] {
        if let Some(value) = value {
            println!("  {label}: {value}");
        }
    }
    for w in &n.warnings {
        println!("  warning: {w}");
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let client = Client(std::env::var("ZEROHUB_HELPER_ADDR").unwrap_or_else(|_| HELPER_ADDR.into()));
    match args[..] {
        ["list"] => {
            let overview = client.overview().await?;
            overview.networks.iter().for_each(print);
            let name = |id: &str| overview.networks.iter().find(|n| n.id == id).map_or(id.to_owned(), |n| n.name.clone());
            let join = |ranges: &[_]| ranges.iter().map(ToString::to_string).collect::<Vec<String>>().join(", ");
            for c in &overview.clashes {
                println!("can’t be on together: {} and {}, {}", name(&c.networks[0]), name(&c.networks[1]), join(&c.ranges));
            }
            for k in &overview.kept_off {
                let by: Vec<_> = k.by.iter().map(|id| name(id)).collect();
                println!("{} {}: same addresses as {}", name(&k.network), if k.turned_off { "was turned off" } else { "stayed off" }, by.join(", "));
            }
            for o in &overview.overlaps {
                let all: Vec<_> = o.networks.iter().map(|id| name(id)).collect();
                println!("{} is used by the installed client, not by {}", o.range, all.join(", "));
            }
        }
        ["use", which] => {
            let choice = match which {
                "installed" => Choice::Installed,
                "managed" => Choice::Managed,
                "off" => Choice::Off,
                _ => bail!("{USAGE}"),
            };
            client.call(Request::Use { provider: Provider::Netbird, choice }).await?;
        }
        ["status", "--json"] => println!("{}", serde_json::to_string_pretty(&client.overview().await?)?),
        ["log"] => {
            for e in client.overview().await?.events {
                println!("{} {} {}", e.at / 1000, e.network, e.message);
            }
        }
        ["add", name, url, ref rest @ ..] if matches!(rest, [] | ["--no-routes"]) => {
            let request = Request::Add {
                provider: Provider::Netbird,
                name: name.into(),
                management_url: url.into(),
                hue: None,
            };
            if let (Response::Network { network }, ["--no-routes"]) = (client.call(request).await?, rest) {
                let options = Options { accept_routes: false, ..network.options };
                client.call(Request::SetOptions { id: network.id, options }).await?;
            }
            println!("added; connect with: zerohub connect \"{name}\"");
        }
        [verb @ ("connect" | "switch"), name, ref rest @ ..] if matches!((verb, rest), (_, []) | ("connect", ["--setup-key-file", _])) => {
            let setup_key = match rest {
                [_, file] => Some(std::fs::read_to_string(file).with_context(|| file.to_string())?.trim().to_owned()),
                _ => None,
            };
            let id = client.find(name).await?.id;
            let mut switch = vec![];
            if verb == "switch" {
                let clashes = client.overview().await?.clashes;
                switch.extend(clashes.into_iter().filter(|c| c.networks.contains(&id)).flat_map(|c| c.networks).filter(|n| *n != id));
            }
            client.call(Request::Connect { id: id.clone(), setup_key, switch }).await?;
            let mut shown = None;
            loop {
                let overview = client.overview().await?;
                let n = overview.networks.iter().find(|n| n.id == id).context("the network was removed")?.clone();
                match n.state {
                    State::Connected => return Ok(print(&n)),
                    State::Off if overview.kept_off.iter().any(|k| k.network == id) => {
                        bail!("it was turned off, because it uses the same addresses as a network that is on; see: zerohub list")
                    }
                    State::Error | State::Off => bail!("{}", n.error.unwrap_or_else(|| "disconnected".into())),
                    _ if n.login_url != shown => {
                        if let Some(url) = &n.login_url {
                            println!("Log in at:\n\n  {url}\n");
                        }
                        shown = n.login_url;
                    }
                    _ => {}
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
        ["disconnect", name] => {
            let id = client.find(name).await?.id;
            client.call(Request::Disconnect { id }).await?;
        }
        ["exit", "none"] => {
            client.call(Request::SetExit { exit: None }).await?;
        }
        ["exit", name, route] => {
            let network = client.find(name).await?.id;
            client.call(Request::SetExit { exit: Some(ExitChoice { network, route: route.into() }) }).await?;
        }
        ["rename", name, new] => {
            let id = client.find(name).await?.id;
            client.call(Request::Rename { id, name: new.into() }).await?;
        }
        ["remove", name] => {
            let id = client.find(name).await?.id;
            client.call(Request::Remove { id }).await?;
        }
        _ => bail!("{USAGE}"),
    }
    Ok(())
}
