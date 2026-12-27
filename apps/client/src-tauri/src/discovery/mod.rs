//! Finding the server on the home network. The server announces itself with
//! mDNS as a `_heem._tcp` service. While the set-up page's server step is
//! open, a search runs: servers appear as they are found and disappear when
//! they go away. The desktop browses with `mdns-sd`, Android with the system's
//! own `NsdManager`; both make the same list from what they hear.

use std::collections::BTreeMap;
use std::net::IpAddr;

use heem_protocol::session::{ProtocolVersion, ServerAddressKind};
use serde::Serialize;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(desktop)]
pub mod desktop;

/// A server that answered: what the set-up page shows and connects to.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoundServer {
    /// The household's name, from the announcement.
    pub household_name: String,
    /// `host:port`, as `session.connect` takes it.
    pub address: String,
    /// The fingerprint of the server's key, from the announcement.
    pub fingerprint: String,
    /// Whether this app can work with the server's protocol version, by the
    /// same rule as `session.hello`.
    pub protocol_compatible: bool,
}

/// The event that carries the list of servers found, whenever it changes.
pub const SERVERS_EVENT: &str = "discovery-servers";

/// Whether the announced protocol major (the TXT `v`) works with this app.
/// Only a readable major that the rule rejects does not: a missing or
/// unreadable one is left to `session.hello` to check.
fn protocol_compatible(version: Option<&str>) -> bool {
    match version.and_then(|text| text.parse::<u16>().ok()) {
        Some(major) => ProtocolVersion::works_with_major(major),
        None => true,
    }
}

/// A key fingerprint: a SHA-256 as 64 lowercase hex characters.
fn is_fingerprint(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The `host:port` to connect to, from the addresses with their interface
/// index (0 for IPv4 or an unknown one). A LAN IPv4 address first, then a
/// routable IPv6 one (in brackets), then another IPv4 one, then a link-local
/// IPv6 one written with its interface (`[fe80::1%2]:8443`), then a Tailscale
/// one, which works only while Tailscale is on, then loopback ones. A
/// link-local IPv6 address without an interface is skipped: it cannot be
/// dialled.
fn choose_address(addresses: &[(IpAddr, u32)], port: u16) -> Option<String> {
    let rank = |(address, scope): &(IpAddr, u32)| match address {
        _ if ServerAddressKind::of_ip(*address) == ServerAddressKind::Tailscale => Some(4),
        IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_link_local() => Some(0),
        IpAddr::V6(v6) if !v6.is_loopback() && (v6.segments()[0] & 0xffc0) != 0xfe80 => Some(1),
        IpAddr::V4(v4) if !v4.is_loopback() => Some(2),
        IpAddr::V6(v6) if !v6.is_loopback() && *scope != 0 => Some(3),
        IpAddr::V4(_) => Some(5),
        IpAddr::V6(v6) if v6.is_loopback() => Some(6),
        IpAddr::V6(_) => None,
    };
    addresses
        .iter()
        .filter_map(|entry| rank(entry).map(|rank| (rank, entry)))
        .min()
        .map(|(rank, (address, scope))| match address {
            IpAddr::V4(v4) => format!("{v4}:{port}"),
            IpAddr::V6(v6) if rank == 3 => format!("[{v6}%{scope}]:{port}"),
            IpAddr::V6(v6) => format!("[{v6}]:{port}"),
        })
}

/// The server an announcement describes, if it can be connected to and is
/// pinned. `fingerprint`, `name` and `version` are the TXT `fp`, `name` and
/// `v`; without a name the instance name is shown.
fn announced_server(
    instance_name: &str,
    addresses: &[(IpAddr, u32)],
    port: u16,
    fingerprint: Option<&str>,
    name: Option<&str>,
    version: Option<&str>,
) -> Option<FoundServer> {
    let address = choose_address(addresses, port)?;
    // Only a pinned server is offered: trust on first use is for a typed
    // address, not for an announcement without a key.
    let fingerprint = fingerprint.filter(|text| is_fingerprint(text))?;
    Some(FoundServer {
        household_name: name.unwrap_or(instance_name).to_owned(),
        address,
        fingerprint: fingerprint.to_owned(),
        protocol_compatible: protocol_compatible(version),
    })
}

/// The servers found so far, sorted by household name.
fn sorted(servers: &BTreeMap<String, FoundServer>) -> Vec<FoundServer> {
    let mut list: Vec<FoundServer> = servers.values().cloned().collect();
    list.sort_by(|a, b| a.household_name.cmp(&b.household_name));
    list
}

/// A service resolved (`Some`) or turned out unusable (`None`, which drops an
/// earlier entry of the same name). Returns whether the list changed.
fn found(
    servers: &mut BTreeMap<String, FoundServer>,
    fullname: String,
    server: Option<FoundServer>,
) -> bool {
    match server {
        Some(server) => servers.insert(fullname, server.clone()).as_ref() != Some(&server),
        None => servers.remove(&fullname).is_some(),
    }
}

/// A service went away. Returns whether the list changed.
fn gone(servers: &mut BTreeMap<String, FoundServer>, fullname: &str) -> bool {
    servers.remove(fullname).is_some()
}

#[cfg(all(test, desktop))]
pub(crate) mod joined;

#[cfg(test)]
mod tests {
    use super::*;
    use heem_protocol::session::PROTOCOL_VERSION;

    #[test]
    fn a_lan_ipv4_address_wins_over_the_others() {
        let addresses = [
            ("::1".parse().unwrap(), 0),
            ("fe80::1".parse().unwrap(), 3),
            ("2001:db8::1".parse().unwrap(), 0),
            ("192.168.1.5".parse().unwrap(), 0),
        ];
        assert_eq!(
            choose_address(&addresses, 8443).as_deref(),
            Some("192.168.1.5:8443")
        );
    }

    #[test]
    fn a_home_address_wins_over_a_lower_tailscale_one() {
        let addresses = [
            ("100.101.102.103".parse().unwrap(), 0),
            ("fd7a:115c:a1e0::5".parse().unwrap(), 0),
            ("192.168.1.68".parse().unwrap(), 0),
        ];
        assert_eq!(
            choose_address(&addresses, 443).as_deref(),
            Some("192.168.1.68:443")
        );
    }

    #[test]
    fn a_link_local_ipv6_address_keeps_its_interface() {
        let addresses = [("fe80::1".parse().unwrap(), 3)];
        assert_eq!(
            choose_address(&addresses, 8443).as_deref(),
            Some("[fe80::1%3]:8443")
        );
    }

    #[test]
    fn a_link_local_ipv6_address_without_an_interface_is_skipped() {
        assert_eq!(
            choose_address(&[("fe80::1".parse().unwrap(), 0)], 8443),
            None
        );
    }

    pub(super) const TEST_FINGERPRINT: &str =
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn an_empty_or_malformed_fingerprint_is_not_one() {
        assert!(!is_fingerprint(""));
        assert!(!is_fingerprint(&TEST_FINGERPRINT[..63]));
        assert!(!is_fingerprint(&TEST_FINGERPRINT.to_uppercase()));
        assert!(!is_fingerprint(&"g".repeat(64)));
        assert!(is_fingerprint(TEST_FINGERPRINT));
    }

    #[test]
    fn only_a_pinned_server_is_offered_and_the_instance_name_stands_in() {
        let addresses = [("192.168.1.5".parse().unwrap(), 0)];
        let server =
            |fingerprint| announced_server("Home", &addresses, 8443, fingerprint, None, None);
        assert_eq!(server(None), None);
        assert_eq!(server(Some("abc")), None);
        let offered = server(Some(TEST_FINGERPRINT)).unwrap();
        assert_eq!(offered.household_name, "Home");
        assert_eq!(offered.address, "192.168.1.5:8443");
    }

    #[test]
    fn only_a_readable_other_protocol_major_is_incompatible() {
        let major = PROTOCOL_VERSION.major;
        assert!(protocol_compatible(Some(&major.to_string())));
        assert!(!protocol_compatible(Some(&(major + 1).to_string())));
        // Left to `session.hello`.
        assert!(protocol_compatible(None));
        assert!(protocol_compatible(Some("")));
        assert!(protocol_compatible(Some("x")));
    }

    #[test]
    fn a_server_is_listed_when_found_and_dropped_when_gone() {
        let server = FoundServer {
            household_name: "Home".into(),
            address: "192.168.1.5:8443".into(),
            fingerprint: TEST_FINGERPRINT.into(),
            protocol_compatible: true,
        };
        let mut servers = BTreeMap::new();
        assert!(found(&mut servers, "a".into(), Some(server.clone())));
        assert!(!found(&mut servers, "a".into(), Some(server.clone())));
        assert_eq!(sorted(&servers), vec![server]);
        assert!(gone(&mut servers, "a"));
        assert!(!gone(&mut servers, "a"));
        assert!(sorted(&servers).is_empty());
    }
}
