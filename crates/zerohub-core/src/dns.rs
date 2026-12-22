//! Which names of a network go to its own resolver. NetBird runs with `--disable-dns`; the
//! helper writes these rules under names of its own, so networks do not overwrite each other.

use std::net::{IpAddr, Ipv4Addr};

use ipnet::IpNet;

use crate::model::Route;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DnsPlan {
    pub server: IpAddr,
    pub domains: Vec<String>,
}

/// NetBird answers DNS on the second last address of the overlay range.
pub fn resolver_address(overlay: IpNet) -> Option<IpAddr> {
    let IpNet::V4(net) = overlay else { return None };
    (net.prefix_len() <= 30).then(|| IpAddr::V4(Ipv4Addr::from(u32::from(net.broadcast()) - 1)))
}

/// Lowercases, strips a wildcard and the trailing dot. Returns None for the catch-all and for
/// anything that is not a plain host name: the result ends up in a root `scutil` script.
pub fn normalize_domain(raw: &str) -> Option<String> {
    let d = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    let d = d.strip_prefix("*.").unwrap_or(&d);
    let valid = !d.is_empty()
        && d.len() <= 253
        && d.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });
    valid.then(|| d.to_owned())
}

/// Every domain the network wants to answer for: its own, those of its nameserver groups and
/// those of its domain routes, which NetBird only learns when it sees the query.
pub fn wanted_domains(fqdn: &str, nameserver_domains: &[String], routes: &[Route]) -> Vec<String> {
    let own = fqdn.split_once('.').map(|(_, d)| d.to_owned());
    let mut out: Vec<String> = own
        .iter()
        .chain(nameserver_domains)
        .chain(routes.iter().flat_map(|r| &r.domains))
        .filter_map(|d| normalize_domain(d))
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolver_is_second_last_address() {
        let at = |s: &str| resolver_address(s.parse().unwrap()).map(|a| a.to_string());
        assert_eq!(at("100.92.14.7/16").as_deref(), Some("100.92.255.254"));
        assert_eq!(at("10.1.2.3/24").as_deref(), Some("10.1.2.254"));
        assert_eq!(at("10.1.2.3/32"), None);
        assert_eq!(at("fd00::1/64"), None);
    }

    #[test]
    fn rejects_catch_all_and_injection() {
        assert_eq!(normalize_domain("*.Reddit.com.").as_deref(), Some("reddit.com"));
        for bad in ["", ".", "*", "a b", "a\nremove State:/x", "a..b", "a/b", "\"\""] {
            assert_eq!(normalize_domain(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn collects_domains_once() {
        let route = |d: &str, selected| Route { id: d.into(), range: None, domains: vec![d.into()], via: None, selected, enabled: selected };
        let got = wanted_domains(
            "me.nb.example.com",
            &["reddit.com".into(), ".".into()],
            &[route("*.reddit.com", true), route("medium.com", true), route("off.com", false)],
        );
        assert_eq!(got, ["medium.com", "nb.example.com", "off.com", "reddit.com"]);
    }
}
