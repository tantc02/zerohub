//! Decides which networks can be on together, and what each of them may use. Pure rules, no side
//! effects; the helper applies the result.
//!
//! Networks that share addresses are never on together: a packet could not tell which one it is
//! for. The client ZeroHub does not manage can also be turned on without it. It is never refused, so
//! the others give way to it.

use std::collections::BTreeSet;

use ipnet::IpNet;

use crate::model::{Preferences, Reach, Route};

/// More routes than this are not remembered. A connected network is always compared in full.
const REMEMBERED: usize = 1000;

/// What a connected network has and wants.
#[derive(Clone, Debug)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub managed: bool,
    pub overlay: IpNet,
    pub routes: Vec<Route>,
    pub disabled_routes: BTreeSet<String>,
    pub domains: Vec<String>,
}

impl Offer {
    /// Ranges the user has not switched off, without exit nodes.
    fn ranges(&self) -> impl Iterator<Item = IpNet> {
        self.routes
            .iter()
            .filter(|r| !r.is_exit() && !self.disabled_routes.contains(&r.id))
            .filter_map(|r| r.range.map(|range| range.trunc()))
    }

    /// Everything that must not belong to another network too.
    fn addresses(&self) -> BTreeSet<IpNet> {
        self.ranges().chain([self.overlay.trunc()]).collect()
    }

    pub fn reach(&self) -> Reach {
        let route = |r: &Route| Some((r.id.clone(), r.range?.trunc()));
        Reach {
            overlay: self.overlay.trunc(),
            routes: self.routes.iter().filter(|r| !r.is_exit()).filter_map(route).take(REMEMBERED).collect(),
        }
    }
}

impl Reach {
    pub fn addresses(&self, disabled_routes: &BTreeSet<String>) -> BTreeSet<IpNet> {
        let enabled = self.routes.iter().filter(|(id, _)| !disabled_routes.contains(*id)).map(|(_, range)| *range);
        enabled.chain([self.overlay]).collect()
    }
}

/// The ranges that are in both. Of two that contain each other, the smaller one.
pub fn shared(a: &BTreeSet<IpNet>, b: &BTreeSet<IpNet>) -> BTreeSet<IpNet> {
    let mut out = BTreeSet::new();
    for range in a {
        // Sorted by address, everything inside of a range comes right after it.
        out.extend(b.range(range..).take_while(|other| range.contains(*other)));
        if std::iter::successors(range.supernet(), IpNet::supernet).any(|larger| b.contains(&larger)) {
            out.insert(*range);
        }
    }
    out
}

/// A network must not stay connected, because these use the same addresses.
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    pub by: Vec<String>,
    pub ranges: BTreeSet<IpNet>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    /// Ids of the routes to use.
    pub routes: BTreeSet<String>,
    /// Domains to send to this network's resolver.
    pub domains: Vec<String>,
    pub warnings: Vec<String>,
}

struct Entry {
    offer: Offer,
    /// False while it reconnects. It keeps its place, or a short break would cost the user a network.
    live: bool,
}

/// The networks that are on, in the order they connected.
#[derive(Default)]
pub struct Arbiter {
    entries: Vec<Entry>,
}

impl Arbiter {
    /// Adds or updates a connected network. Err means it must not stay connected.
    ///
    /// Only the network that joins or changes is refused, so what the administrators of one network
    /// do never turns off another.
    pub fn join(&mut self, mut offer: Offer) -> Result<(), Refusal> {
        offer.overlay = offer.overlay.trunc();
        let known = self.entries.iter().position(|e| e.offer.id == offer.id);
        if offer.managed {
            self.check(&offer, known.map(|at| &self.entries[at].offer))?;
        }
        let entry = Entry { offer, live: true };
        match known {
            Some(at) => self.entries[at] = entry,
            None => self.entries.push(entry),
        }
        Ok(())
    }

    fn check(&self, offer: &Offer, before: Option<&Offer>) -> Result<(), Refusal> {
        let mine = offer.addresses();
        // What did not change was fine before, except for a client that came without asking.
        let same = before.is_some_and(|b| b.addresses() == mine);
        let (mut by, mut ranges) = (vec![], BTreeSet::new());
        for other in self.entries.iter().map(|e| &e.offer).filter(|o| o.id != offer.id && !(same && o.managed)) {
            let common = shared(&mine, &other.addresses());
            if !common.is_empty() {
                by.push(other.id.clone());
                ranges.extend(common);
            }
        }
        if by.is_empty() { Ok(()) } else { Err(Refusal { by, ranges }) }
    }

    /// The connection is gone, but the user still wants it.
    pub fn hold(&mut self, id: &str) {
        self.entries.iter_mut().filter(|e| e.offer.id == id).for_each(|e| e.live = false);
    }

    pub fn leave(&mut self, id: &str) {
        self.entries.retain(|e| e.offer.id != id);
    }

    fn live(&self) -> impl Iterator<Item = &Offer> {
        self.entries.iter().filter(|e| e.live).map(|e| &e.offer)
    }

    pub fn verdict(&self, id: &str, prefs: &Preferences) -> Verdict {
        let mut verdict = Verdict::default();
        let Some(me) = self.live().find(|o| o.id == id) else { return verdict };
        for route in me.routes.iter().filter(|r| !me.disabled_routes.contains(&r.id)) {
            let chosen = || prefs.exit.as_ref().is_some_and(|e| e.network == me.id && e.route == route.id);
            if !route.is_exit() || chosen() {
                verdict.routes.insert(route.id.clone());
            }
        }
        for domain in &me.domains {
            // The names of the installed client cannot be changed from here.
            let by = |managed| self.live().filter(move |o| o.managed == managed);
            let first = by(false).chain(by(true)).find(|o| o.domains.contains(domain));
            match first {
                Some(holder) if holder.id != me.id => verdict
                    .warnings
                    .push(format!("Names in {domain} are answered by {}. Use IP addresses here.", holder.name)),
                _ => verdict.domains.push(domain.clone()),
            }
        }
        verdict
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ExitChoice;

    fn route(id: &str, range: &str) -> Route {
        let (range, domains) = match range.parse() {
            Ok(r) => (Some(r), vec![]),
            Err(_) => (None, vec![range.to_owned()]),
        };
        Route { id: id.into(), range, domains, via: None, selected: false, enabled: true }
    }

    fn offer(id: &str, overlay: &str, routes: &[(&str, &str)], domains: &[&str]) -> Offer {
        Offer {
            id: id.into(),
            name: id.to_uppercase(),
            managed: id != "system",
            overlay: overlay.parse().unwrap(),
            routes: routes.iter().map(|(i, r)| route(i, r)).collect(),
            disabled_routes: BTreeSet::new(),
            domains: domains.iter().map(|d| d.to_string()).collect(),
        }
    }

    fn routes(a: &Arbiter, id: &str, p: &Preferences) -> Vec<String> {
        a.verdict(id, p).routes.into_iter().collect()
    }

    fn clash(result: Result<(), Refusal>) -> (Vec<String>, Vec<String>) {
        match result {
            Err(Refusal { by, ranges }) => (by, ranges.iter().map(ToString::to_string).collect()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn finds_what_is_shared() {
        let set = |l: &[&str]| l.iter().map(|r| r.parse().unwrap()).collect::<BTreeSet<IpNet>>();
        let a = set(&["10.0.0.0/8", "172.20.0.0/16", "192.168.1.0/24", "fd00::/64"]);
        let b = set(&["9.0.0.0/8", "10.20.0.0/16", "10.20.8.0/24", "11.0.0.0/8", "172.16.0.0/12", "192.168.2.0/24", "fd00::1/128"]);
        let both = set(&["10.20.0.0/16", "10.20.8.0/24", "172.20.0.0/16", "fd00::1/128"]);
        assert_eq!(shared(&a, &b), both);
        assert_eq!(shared(&b, &a), both);
        assert_eq!(shared(&a, &a), a);
        assert!(shared(&a, &set(&["8.8.8.8/32"])).is_empty());
    }

    #[test]
    fn the_later_of_two_with_the_same_addresses_is_refused() {
        let mut a = Arbiter::default();
        a.join(offer("a", "100.70.0.1/16", &[("lan", "10.20.0.0/16")], &[])).unwrap();
        a.join(offer("c", "100.72.0.1/16", &[("db", "10.8.0.0/24")], &[])).unwrap();
        let b = || offer("b", "100.71.0.1/16", &[("all", "10.0.0.0/8"), ("x", "172.20.0.0/16")], &[]);
        assert_eq!(clash(a.join(b())), (vec!["a".into(), "c".into()], vec!["10.8.0.0/24".into(), "10.20.0.0/16".into()]));
        a.leave("a");
        a.leave("c");
        a.join(b()).unwrap();
        assert_eq!(routes(&a, "b", &Preferences::default()), ["all", "x"]);
    }

    #[test]
    fn the_own_ranges_of_networks_count_too() {
        let mut a = Arbiter::default();
        a.join(offer("a", "100.92.1.1/16", &[], &[])).unwrap();
        assert_eq!(clash(a.join(offer("b", "100.92.9.9/16", &[], &[]))).0, ["a"]);
        assert_eq!(clash(a.join(offer("b", "100.71.0.1/16", &[("evil", "100.92.0.5/32")], &[]))).1, ["100.92.0.5/32"]);
        a.join(offer("a", "100.92.1.1/16", &[], &[])).expect("an update is no clash");
    }

    #[test]
    fn only_the_network_that_changes_is_refused() {
        let mut a = Arbiter::default();
        let first = || offer("a", "100.70.0.1/16", &[("lan", "10.20.0.0/16")], &[]);
        a.join(first()).unwrap();
        a.join(offer("b", "100.71.0.1/16", &[], &[])).unwrap();
        assert_eq!(clash(a.join(offer("b", "100.71.0.1/16", &[("new", "10.20.1.0/24")], &[]))).0, ["a"]);
        a.join(first()).expect("the other one stays");
    }

    #[test]
    fn a_network_that_reconnects_keeps_its_place() {
        let mut a = Arbiter::default();
        let first = || offer("a", "100.70.0.1/16", &[("lan", "10.20.0.0/16")], &["a.com"]);
        a.join(first()).unwrap();
        a.hold("a");
        assert!(a.verdict("a", &Preferences::default()).routes.is_empty());
        let mut b = offer("b", "100.71.0.1/16", &[("lan", "10.20.0.0/16")], &["a.com"]);
        assert_eq!(clash(a.join(b.clone())).0, ["a"]);
        b.disabled_routes.insert("lan".into());
        a.join(b).expect("a route that is switched off does not count");
        assert_eq!(a.verdict("b", &Preferences::default()).domains, ["a.com"], "it answers for no names meanwhile");
        a.join(first()).unwrap();
        assert_eq!(routes(&a, "a", &Preferences::default()), ["lan"]);
    }

    #[test]
    fn what_is_remembered_equals_what_was_connected() {
        let mut o = offer("a", "100.70.9.1/16", &[("lan", "10.20.1.0/16"), ("exit", "0.0.0.0/0"), ("off", "10.9.0.0/16"), ("d", "a.com")], &[]);
        o.disabled_routes.insert("off".into());
        assert_eq!(o.reach().routes.len(), 2);
        assert_eq!(o.reach().addresses(&o.disabled_routes), o.addresses());
    }

    #[test]
    fn the_others_give_way_to_the_installed_client() {
        let mut a = Arbiter::default();
        let first = || offer("a", "100.70.0.1/16", &[("lan", "10.0.0.0/8")], &[]);
        a.join(first()).unwrap();
        a.join(offer("system", "100.71.0.1/16", &[("s", "10.20.0.0/16")], &[])).expect("it is never refused");
        assert_eq!(clash(a.join(first())), (vec!["system".into()], vec!["10.20.0.0/16".into()]), "though nothing changed for a");
        a.leave("system");
        a.join(first()).unwrap();
    }

    #[test]
    fn exit_nodes_are_used_only_when_chosen() {
        let mut a = Arbiter::default();
        let mut p = Preferences::default();
        a.join(offer("a", "100.70.0.1/16", &[("exit", "0.0.0.0/0")], &[])).unwrap();
        a.join(offer("b", "100.71.0.1/16", &[("exit", "0.0.0.0/0")], &[])).unwrap();
        assert!(routes(&a, "a", &p).is_empty() && routes(&a, "b", &p).is_empty());
        p.exit = Some(ExitChoice { network: "b".into(), route: "exit".into() });
        assert!(routes(&a, "a", &p).is_empty());
        assert_eq!(routes(&a, "b", &p), ["exit"]);
    }

    #[test]
    fn a_domain_has_one_owner() {
        let mut a = Arbiter::default();
        let p = Preferences::default();
        a.join(offer("a", "100.70.0.1/16", &[], &["netbird.cloud"])).unwrap();
        a.join(offer("b", "100.71.0.1/16", &[], &["netbird.cloud", "b.com"])).unwrap();
        let v = a.verdict("b", &p);
        assert_eq!(v.domains, ["b.com"]);
        assert_eq!(v.warnings.len(), 1);
        a.leave("a");
        assert_eq!(a.verdict("b", &p).domains, ["netbird.cloud", "b.com"]);
    }
}
