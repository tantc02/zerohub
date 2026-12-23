//! The NetBird client that was installed without ZeroHub, with the network it is in. The user can
//! turn that network on and off from here. Nothing else about the client is ever changed: not its
//! settings, not its profiles, not its login.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tokio::sync::Mutex;
use zerohub_core::arbiter::Offer;
use zerohub_core::dns::{DnsPlan, resolver_address};
use zerohub_core::model::{Hue, NetworkView, Problem, Provider, SYSTEM_ID, State, validate_management_url};
use zerohub_core::provider::{Endpoint, Session, engine};

use crate::manager::Shared;
use crate::task::rules;

const PAUSE: Duration = Duration::from_secs(3);
/// While it connects.
const SHORT_PAUSE: Duration = Duration::from_millis(500);

type Attached = Option<Box<dyn Session>>;

pub struct Installed {
    endpoint: Endpoint,
    /// Held for a whole look or change, so that an old look never overwrites a newer one.
    session: Mutex<Attached>,
}

impl Installed {
    pub fn new(endpoint: Endpoint) -> Self {
        Self { endpoint, session: Mutex::default() }
    }
}

/// Looks once, then keeps watching.
pub async fn start(shared: Arc<Shared>) {
    let Some(installed) = &shared.installed else { return };
    look(&shared, installed, &mut *installed.session.lock().await).await;
    let shared = shared.clone();
    tokio::spawn(async move {
        let Some(installed) = &shared.installed else { return };
        loop {
            let connecting = shared.board().views.get(SYSTEM_ID).is_some_and(|v| v.state == State::Connecting);
            tokio::time::sleep(if connecting { SHORT_PAUSE } else { PAUSE }).await;
            look(&shared, installed, &mut *installed.session.lock().await).await;
        }
    });
}

/// Connects or disconnects it, and returns once the board knows.
pub async fn turn(shared: &Shared, on: bool) -> Result<()> {
    let installed = shared.installed.as_ref().context("no such network")?;
    let mut session = installed.session.lock().await;
    look(shared, installed, &mut session).await;
    let state = shared.board().views.get(SYSTEM_ID).map(|v| v.state);
    let client = session.as_ref().context("The NetBird app on this device does not run.")?;
    match (on, state) {
        (true, Some(State::Connected | State::Connecting)) | (false, Some(State::Off)) => return Ok(()),
        (true, Some(State::NeedsLogin)) => bail!("Sign in with the NetBird app first."),
        (true, _) => client.up().await?,
        (false, _) => client.down().await?,
    }
    look(shared, installed, &mut session).await;
    Ok(())
}

async fn look(shared: &Shared, installed: &Installed, session: &mut Attached) {
    let mut seen = match session.as_deref() {
        Some(known) => observe(known).await,
        None => Err(anyhow::anyhow!("not attached")),
    };
    if seen.is_err() {
        // The client may have been restarted, for example by an update.
        *session = engine(Provider::Netbird).attach(&installed.endpoint).await.ok();
        if let Some(new) = session.as_deref() {
            seen = observe(new).await;
        }
    }
    let mut board = shared.board();
    let Ok((view, offer)) = seen else {
        *session = None;
        board.arbiter.leave(SYSTEM_ID);
        board.views.remove(SYSTEM_ID);
        return;
    };
    match offer {
        Some(offer) => {
            board.reaches.insert(SYSTEM_ID.into(), offer.reach());
            // Never refused: it can also be turned on without ZeroHub, and then the others give way.
            let _ = board.arbiter.join(offer);
        }
        None if view.state == State::Connecting => board.arbiter.hold(SYSTEM_ID),
        None => board.arbiter.leave(SYSTEM_ID),
    }
    board.publish(view);
}

async fn observe(session: &dyn Session) -> Result<(NetworkView, Option<Offer>)> {
    let snap = session.snapshot().await?;
    // Unknown to older versions.
    let profile = session.profile().await.unwrap_or_default();
    let url = if profile.management_url.is_empty() { snap.management_url } else { profile.management_url };
    let mut view = NetworkView {
        id: SYSTEM_ID.into(),
        name: if profile.name.is_empty() { "NetBird".into() } else { profile.name },
        management_url: validate_management_url(&url).unwrap_or(url),
        hue: Hue::Orange,
        wanted: matches!(snap.state, State::Connected | State::Connecting),
        interface: snap.interface,
        state: snap.state,
        ..Default::default()
    };
    if snap.state == State::Error {
        view.problem = Some(Problem::Other);
        view.error = snap.error;
    }
    let Some(overlay) = snap.address.filter(|_| snap.state == State::Connected) else {
        return Ok((view, None));
    };
    if let Some(server) = resolver_address(overlay) {
        view.dns = rules(&DnsPlan { server, domains: snap.domains.clone() }).collect();
    }
    view.address = Some(overlay);
    view.fqdn = Some(snap.fqdn);
    view.peers = snap.peers;
    view.routes = snap.routes;
    for route in &mut view.routes {
        route.enabled = route.selected;
    }
    let offer = Offer {
        id: SYSTEM_ID.into(),
        name: view.name.clone(),
        managed: false,
        overlay,
        routes: view.routes.iter().filter(|r| r.selected).cloned().collect(),
        disabled_routes: Default::default(),
        domains: snap.domains,
    };
    Ok((view, Some(offer)))
}
