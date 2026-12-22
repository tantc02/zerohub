//! What all network tasks share: the published views, the arbiter and the activity log.

use std::collections::{BTreeMap, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

use zerohub_core::arbiter::Arbiter;
use zerohub_core::model::{Event, Link, NetworkView, Preferences, Problem, Route, State};

/// Events kept in memory. They name peers and routes, so they are never written to disk.
const EVENTS: usize = 500;

#[derive(Default)]
pub struct Board {
    pub views: BTreeMap<String, NetworkView>,
    pub arbiter: Arbiter,
    pub preferences: Preferences,
    pub events: VecDeque<Event>,
}

impl Board {
    pub fn log(&mut self, network: &str, message: impl Into<String>) {
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        self.events.push_front(Event { at, network: network.to_owned(), message: message.into() });
        self.events.truncate(EVENTS);
    }

    /// Replaces the view of a network and logs what changed.
    pub fn publish(&mut self, view: NetworkView) {
        if let Some(old) = self.views.get(&view.id) {
            for message in changes(old, &view) {
                self.log(&view.id, message);
            }
        }
        self.views.insert(view.id.clone(), view);
    }
}

fn changes(old: &NetworkView, new: &NetworkView) -> Vec<String> {
    let mut out = vec![];
    if old.state != new.state {
        match new.state {
            State::Connected => {
                out.push(format!("Connected on {}", new.interface.as_deref().unwrap_or("its own interface")));
            }
            State::NeedsLogin => out.push("Sign-in expired. Sign in again to reconnect.".into()),
            State::Off => out.push("Turned off".into()),
            State::Connecting if old.state == State::Connected => out.push("Reconnecting".into()),
            State::Connecting => {}
            State::Error => out.push(match (new.problem, &new.error) {
                (Some(Problem::Unreachable), _) => "Server didn’t answer".into(),
                (Some(Problem::Stopped), _) => "Service stopped".into(),
                (_, error) => error.clone().unwrap_or_else(|| "Connection failed".into()),
            }),
        }
    }
    for warning in new.warnings.iter().filter(|w| !old.warnings.contains(w)) {
        out.push(warning.clone());
    }
    // Comparing with a view from before the connection would list everything as new.
    if old.state != State::Connected || new.state != State::Connected {
        return out;
    }
    for peer in &new.peers {
        let Some(before) = old.peers.iter().find(|p| p.ip == peer.ip) else { continue };
        let message = match (before.link, peer.link) {
            (Link::Relayed, Link::Direct) => "switched from relayed to direct",
            (Link::Direct, Link::Relayed) => "switched from direct to relayed",
            (Link::Direct | Link::Relayed, Link::Offline) => "went offline",
            _ => continue,
        };
        out.push(format!("{} {message}", peer.name));
    }
    if !old.routes.is_empty() {
        for route in new.routes.iter().filter(|r| old.routes.iter().all(|o| o.id != r.id)) {
            out.push(format!("New route {}{}", target(route), from(route)));
        }
    }
    out
}

fn target(route: &Route) -> String {
    route.range.map_or_else(|| route.domains.join(", "), |r| r.to_string())
}

fn from(route: &Route) -> String {
    route.via.as_ref().map(|v| format!(" from {v}")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zerohub_core::model::Peer;

    #[test]
    fn logs_changes_only() {
        let peer = |link| Peer {
            name: "db".into(),
            ip: "100.64.0.2".into(),
            link,
            latency_ms: None,
            since: None,
            rx_bytes: 0,
            tx_bytes: 0,
        };
        let view = |state, link| NetworkView {
            id: "a".into(),
            state,
            interface: Some("utun101".into()),
            peers: vec![peer(link)],
            ..Default::default()
        };
        let mut board = Board::default();
        board.publish(view(State::Connecting, Link::Offline));
        board.publish(view(State::Connected, Link::Relayed));
        board.publish(view(State::Connected, Link::Relayed));
        board.publish(view(State::Connected, Link::Direct));
        let log: Vec<_> = board.events.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(log, ["db switched from relayed to direct", "Connected on utun101"]);
    }
}
