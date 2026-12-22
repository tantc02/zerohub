//! Decides which network gets what several of them want: an address range, a route, a domain or
//! the exit node. Pure rules, no side effects; the helper applies the result.
//!
//! The client ZeroHub does not manage always comes first, because its routes and DNS cannot be
//! changed from here. After it, the network that connected first wins unless the user chose.

use std::collections::BTreeSet;

use ipnet::IpNet;

use crate::model::{Overlap, Preferences, Route};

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
    fn ranges(&self) -> impl Iterator<Item = (&Route, IpNet)> {
        self.routes
            .iter()
            .filter(|r| !r.is_exit() && !self.disabled_routes.contains(&r.id))
            .filter_map(|r| r.range.map(|range| (r, range.trunc())))
    }

    fn offers(&self, range: IpNet) -> bool {
        self.ranges().any(|(_, r)| r == range)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    /// Ids of the routes to use.
    pub routes: BTreeSet<String>,
    /// Domains to send to this network's resolver.
    pub domains: Vec<String>,
    pub warnings: Vec<String>,
}

/// The connected networks, in the order they connected.
#[derive(Default)]
pub struct Arbiter {
    offers: Vec<Offer>,
}

fn overlaps(a: &IpNet, b: &IpNet) -> bool {
    a.contains(b) || b.contains(a)
}

impl Arbiter {
    /// Adds or updates a connected network. Err means it must not stay connected.
    pub fn join(&mut self, mut offer: Offer) -> Result<(), String> {
        offer.overlay = offer.overlay.trunc();
        if offer.managed
            && let Some(other) = self.others(&offer.id).find(|o| overlaps(&o.overlay, &offer.overlay))
        {
            return Err(format!(
                "Its address range {} overlaps {} of {}. Change the network range in one of the two dashboards.",
                offer.overlay, other.overlay, other.name
            ));
        }
        match self.offers.iter_mut().find(|o| o.id == offer.id) {
            Some(known) => *known = offer,
            None => self.offers.push(offer),
        }
        Ok(())
    }

    pub fn leave(&mut self, id: &str) {
        self.offers.retain(|o| o.id != id);
    }

    fn others(&self, id: &str) -> impl Iterator<Item = &Offer> {
        self.offers.iter().filter(move |o| o.id != id)
    }

    /// By precedence: the unmanaged client, then in order of connection.
    fn ranked(&self) -> impl Iterator<Item = &Offer> {
        let managed = |m| self.offers.iter().filter(move |o| o.managed == m);
        managed(false).chain(managed(true))
    }

    fn winner(&self, range: IpNet, prefs: &Preferences) -> Option<&Offer> {
        let first = self.ranked().find(|o| o.offers(range))?;
        if !first.managed {
            return Some(first);
        }
        let chosen = prefs.winners.get(&range);
        self.offers.iter().find(|o| Some(&o.id) == chosen && o.offers(range)).or(Some(first))
    }

    pub fn verdict(&self, id: &str, prefs: &Preferences) -> Verdict {
        let mut verdict = Verdict::default();
        let Some(me) = self.offers.iter().find(|o| o.id == id) else { return verdict };
        for route in me.routes.iter().filter(|r| !me.disabled_routes.contains(&r.id)) {
            let used = match route.range {
                _ if route.is_exit() => {
                    prefs.exit.as_ref().is_some_and(|e| e.network == me.id && e.route == route.id)
                }
                None => true,
                Some(range) => {
                    let range = range.trunc();
                    // A route into another network's own range would cut off its peers.
                    if let Some(other) = self.others(id).find(|o| o.overlay.contains(&range)) {
                        verdict.warnings.push(format!("{range} is not used, it belongs to {}", other.name));
                        false
                    } else {
                        self.winner(range, prefs).is_some_and(|w| w.id == me.id)
                    }
                }
            };
            if used {
                verdict.routes.insert(route.id.clone());
            }
        }
        for domain in &me.domains {
            match self.ranked().find(|o| o.domains.contains(domain)) {
                Some(holder) if holder.id != me.id => verdict
                    .warnings
                    .push(format!("Names in {domain} are answered by {}. Use IP addresses here.", holder.name)),
                _ => verdict.domains.push(domain.clone()),
            }
        }
        verdict
    }

    pub fn overlaps(&self, prefs: &Preferences) -> Vec<Overlap> {
        let ranges: BTreeSet<IpNet> = self.offers.iter().flat_map(|o| o.ranges().map(|(_, r)| r)).collect();
        ranges
            .into_iter()
            .filter_map(|range| {
                let holders: Vec<&Offer> = self.offers.iter().filter(|o| o.offers(range)).collect();
                (holders.len() > 1).then(|| Overlap {
                    range,
                    winner: self.winner(range, prefs).expect("has holders").id.clone(),
                    can_choose: holders.iter().all(|o| o.managed),
                    networks: holders.iter().map(|o| o.id.clone()).collect(),
                })
            })
            .collect()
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

    #[test]
    fn colliding_overlay_is_refused_until_the_other_leaves() {
        let mut a = Arbiter::default();
        a.join(offer("a", "100.92.1.1/16", &[], &[])).unwrap();
        assert!(a.join(offer("b", "100.92.9.9/16", &[], &[])).unwrap_err().contains("of A"));
        a.join(offer("a", "100.92.1.1/16", &[], &[])).expect("an update is no collision");
        a.leave("a");
        a.join(offer("b", "100.92.9.9/16", &[], &[])).unwrap();
    }

    #[test]
    fn installed_client_is_never_refused() {
        let mut a = Arbiter::default();
        a.join(offer("a", "100.92.1.1/16", &[], &[])).unwrap();
        a.join(offer("system", "100.92.2.2/16", &[], &[])).unwrap();
        assert!(a.join(offer("a", "100.92.1.1/16", &[], &[])).is_err());
    }

    #[test]
    fn same_range_goes_to_first_then_to_choice() {
        let mut a = Arbiter::default();
        let mut p = Preferences::default();
        a.join(offer("a", "100.70.0.1/16", &[("lan", "10.20.0.0/16"), ("db", "10.8.0.0/24")], &[])).unwrap();
        a.join(offer("b", "100.71.0.1/16", &[("office", "10.20.0.0/16"), ("x", "172.20.0.0/16")], &[])).unwrap();
        assert_eq!(routes(&a, "a", &p), ["db", "lan"]);
        assert_eq!(routes(&a, "b", &p), ["x"], "the loser keeps its other routes");
        p.winners.insert("10.20.0.0/16".parse().unwrap(), "b".into());
        assert_eq!(routes(&a, "a", &p), ["db"]);
        assert_eq!(routes(&a, "b", &p), ["office", "x"]);
        let o = &a.overlaps(&p)[0];
        assert_eq!((o.winner.as_str(), o.can_choose, o.networks.len()), ("b", true, 2));
        a.leave("b");
        assert_eq!(routes(&a, "a", &p), ["db", "lan"], "the range returns when the winner leaves");
        assert!(a.overlaps(&p).is_empty());
    }

    #[test]
    fn installed_client_keeps_its_ranges() {
        let mut a = Arbiter::default();
        let mut p = Preferences::default();
        a.join(offer("a", "100.70.0.1/16", &[("lan", "10.0.0.0/8")], &[])).unwrap();
        a.join(offer("system", "100.71.0.1/16", &[("s", "10.0.0.0/8")], &[])).unwrap();
        p.winners.insert("10.0.0.0/8".parse().unwrap(), "a".into());
        assert!(routes(&a, "a", &p).is_empty());
        assert!(!a.overlaps(&p)[0].can_choose);
    }

    #[test]
    fn a_disabled_route_is_no_overlap() {
        let mut a = Arbiter::default();
        let mut off = offer("a", "100.70.0.1/16", &[("lan", "10.0.0.0/8")], &[]);
        off.disabled_routes.insert("lan".into());
        a.join(off).unwrap();
        a.join(offer("b", "100.71.0.1/16", &[("lan", "10.0.0.0/8")], &[])).unwrap();
        let p = Preferences::default();
        assert!(routes(&a, "a", &p).is_empty());
        assert_eq!(routes(&a, "b", &p), ["lan"]);
        assert!(a.overlaps(&p).is_empty());
    }

    #[test]
    fn exit_nodes_are_used_only_when_chosen() {
        let mut a = Arbiter::default();
        let mut p = Preferences::default();
        a.join(offer("a", "100.70.0.1/16", &[("exit", "0.0.0.0/0")], &[])).unwrap();
        a.join(offer("b", "100.71.0.1/16", &[("exit", "0.0.0.0/0")], &[])).unwrap();
        assert!(routes(&a, "a", &p).is_empty() && routes(&a, "b", &p).is_empty());
        assert!(a.overlaps(&p).is_empty());
        p.exit = Some(ExitChoice { network: "b".into(), route: "exit".into() });
        assert!(routes(&a, "a", &p).is_empty());
        assert_eq!(routes(&a, "b", &p), ["exit"]);
    }

    #[test]
    fn a_route_into_another_overlay_is_dropped() {
        let mut a = Arbiter::default();
        a.join(offer("a", "100.70.0.1/16", &[], &[])).unwrap();
        a.join(offer("b", "100.71.0.1/16", &[("evil", "100.70.0.5/32")], &[])).unwrap();
        let v = a.verdict("b", &Preferences::default());
        assert!(v.routes.is_empty());
        assert_eq!(v.warnings.len(), 1);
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
