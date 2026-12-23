//! What all network tasks share: the published views, the arbiter and the activity log.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

use zerohub_core::arbiter::Arbiter;
use zerohub_core::model::{Event, KeptOff, Link, NetworkView, Preferences, Problem, Reach, Route, State};

/// Events kept in memory. They name peers and routes, so they are never written to disk.
const EVENTS: usize = 500;

#[derive(Default)]
pub struct Board {
    pub views: BTreeMap<String, NetworkView>,
    pub arbiter: Arbiter,
    pub preferences: Preferences,
    pub events: VecDeque<Event>,
    /// What each network reaches, as far as it is known.
    pub reaches: BTreeMap<String, Reach>,
    pub kept_off: Vec<KeptOff>,
    /// Turned off by the helper and not by the user. The manager still has to note it.
    pub turned_off: BTreeSet<String>,
}

impl Board {
    pub fn log(&mut self, network: &str, message: impl Into<String>) {
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        self.events.push_front(Event { at, network: network.to_owned(), message: message.into() });
        self.events.truncate(EVENTS);
    }

    pub fn names(&self, ids: &[String]) -> String {
        let names: Vec<&str> = ids.iter().map(|id| self.views.get(id).map_or(id.as_str(), |v| &v.name)).collect();
        match names.split_last() {
            Some((last, [])) => (*last).to_owned(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        }
    }

    /// Notes that a network is off because others use its addresses. `view`: it had connected.
    pub fn keep_off(&mut self, id: &str, by: Vec<String>, ranges: &[String], view: Option<NetworkView>) {
        let what = if view.is_some() { "Turned off" } else { "Stayed off" };
        let verb = if by.len() == 1 { "is on and uses" } else { "are on and use" };
        let message = format!("{what}. {} {verb} the same addresses, {}", self.names(&by), ranges.join(", "));
        self.log(id, message);
        self.kept_off.retain(|k| k.network != id);
        self.kept_off.push(KeptOff { network: id.to_owned(), by, turned_off: view.is_some() });
        if let Some(view) = view {
            self.turned_off.insert(id.to_owned());
            // Not through `publish`, which would log a plain "Turned off" as well.
            self.views.insert(id.to_owned(), view);
        }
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
