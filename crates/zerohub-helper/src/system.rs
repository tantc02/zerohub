//! Watches the NetBird client that was installed without ZeroHub. Read-only: its routes and
//! names count when networks are compared, and nothing about it is changed.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use zerohub_core::arbiter::Offer;
use zerohub_core::dns::{DnsPlan, resolver_address};
use zerohub_core::model::{NetworkView, Provider, SYSTEM_ID, State};
use zerohub_core::provider::{Session, engine};

use crate::manager::Shared;
use crate::task::rules;

type Attached = Option<Box<dyn Session>>;

/// Looks once, then keeps watching.
pub async fn start(shared: Arc<Shared>) {
    let mut session = observe(&shared, None).await;
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            session = observe(&shared, session).await;
        }
    });
}

async fn observe(shared: &Shared, session: Attached) -> Attached {
    match look(session).await {
        Ok((session, view, offer)) => {
            let mut board = shared.board();
            match offer {
                // Never refused, the arbiter knows it is not ours.
                Some(offer) => {
                    let _ = board.arbiter.join(offer);
                }
                None => board.arbiter.leave(SYSTEM_ID),
            }
            board.views.insert(SYSTEM_ID.into(), view);
            Some(session)
        }
        Err(_) => {
            let mut board = shared.board();
            board.arbiter.leave(SYSTEM_ID);
            board.views.remove(SYSTEM_ID);
            None
        }
    }
}

async fn look(session: Attached) -> Result<(Box<dyn Session>, NetworkView, Option<Offer>)> {
    let engine = engine(Provider::Netbird);
    let session = match session {
        Some(s) => s,
        None => engine.attach(&engine.installed_endpoint()).await?,
    };
    let snap = session.snapshot().await?;
    let mut view = NetworkView {
        id: SYSTEM_ID.into(),
        name: "NetBird".into(),
        management_url: snap.management_url,
        interface: snap.interface,
        state: snap.state,
        ..Default::default()
    };
    let Some(overlay) = snap.address.filter(|_| snap.state == State::Connected) else {
        return Ok((session, view, None));
    };
    if let Some(server) = resolver_address(overlay) {
        view.dns = rules(&DnsPlan { server, domains: snap.domains.clone() }).collect();
    }
    view.address = Some(overlay);
    view.fqdn = Some(snap.fqdn);
    view.peers = snap.peers;
    view.routes = snap.routes;
    let offer = Offer {
        id: SYSTEM_ID.into(),
        name: view.name.clone(),
        managed: false,
        overlay,
        routes: view.routes.iter().filter(|r| r.selected).cloned().collect(),
        disabled_routes: Default::default(),
        domains: snap.domains,
    };
    Ok((session, view, Some(offer)))
}
