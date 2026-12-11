//! Finding the server on the home network. The server announces itself with
//! mDNS as a `_heem._tcp` service. The set-up page asks for the servers that
//! answer within a short wait, and picks one.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

use mdns_sd::{ScopedIp, ServiceDaemon, ServiceEvent};
use serde::Serialize;

/// The service type the server announces.
pub const SERVICE_TYPE: &str = "_heem._tcp.local.";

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
/// IPv6 one written with its interface (`[fe80::1%2]:8443`), then loopback
/// ones. A link-local IPv6 address without an interface is skipped: it cannot
/// be dialled.
fn choose_address(addresses: &[(IpAddr, u32)], port: u16) -> Option<String> {
    let rank = |(address, scope): &(IpAddr, u32)| match address {
        IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_link_local() => Some(0),
        IpAddr::V6(v6) if !v6.is_loopback() && (v6.segments()[0] & 0xffc0) != 0xfe80 => Some(1),
        IpAddr::V4(v4) if !v4.is_loopback() => Some(2),
        IpAddr::V6(v6) if !v6.is_loopback() && *scope != 0 => Some(3),
        IpAddr::V4(_) => Some(4),
        IpAddr::V6(v6) if v6.is_loopback() => Some(5),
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

/// Browses for `service_type` for `wait` and returns the servers that
/// resolved, sorted by household name. A failure of the mDNS daemon gives an
/// empty list.
pub fn find_servers_for(service_type: &str, wait: Duration) -> Vec<FoundServer> {
    let daemon = match ServiceDaemon::new() {
        Ok(daemon) => daemon,
        Err(error) => {
            eprintln!("heem: could not start the mDNS browser: {error}");
            return Vec::new();
        }
    };
    let events = match daemon.browse(service_type) {
        Ok(events) => events,
        Err(error) => {
            eprintln!("heem: could not browse for servers: {error}");
            let _ = daemon.shutdown();
            return Vec::new();
        }
    };

    let instance_suffix = format!(".{service_type}");
    let mut by_service: BTreeMap<String, FoundServer> = BTreeMap::new();
    let deadline = Instant::now() + wait;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left) {
            Ok(ServiceEvent::ServiceResolved(info)) => {
                let addresses: Vec<(IpAddr, u32)> = info
                    .get_addresses()
                    .iter()
                    .filter_map(|address| match address {
                        ScopedIp::V4(v4) => Some((IpAddr::V4(*v4.addr()), 0)),
                        ScopedIp::V6(v6) => Some((IpAddr::V6(*v6.addr()), v6.scope_id().index)),
                        _ => None,
                    })
                    .collect();
                let Some(address) = choose_address(&addresses, info.get_port()) else {
                    continue;
                };
                // Only a pinned server is offered: trust on first use is for
                // a typed address, not for an announcement without a key.
                let Some(fingerprint) = info
                    .get_property_val_str("fp")
                    .filter(|text| is_fingerprint(text))
                    .map(str::to_owned)
                else {
                    continue;
                };
                let fullname = info.get_fullname().to_string();
                let household_name = info
                    .get_property_val_str("name")
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        fullname
                            .strip_suffix(&instance_suffix)
                            .unwrap_or(&fullname)
                            .to_owned()
                    });
                let found = FoundServer {
                    household_name,
                    address,
                    fingerprint,
                };
                by_service.insert(fullname, found);
            }
            Ok(ServiceEvent::ServiceRemoved(_, fullname)) => {
                by_service.remove(&fullname);
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let _ = daemon.shutdown();

    let mut found: Vec<FoundServer> = by_service.into_values().collect();
    found.sort_by(|a, b| a.household_name.cmp(&b.household_name));
    found
}

/// The set-up page's search for servers on the home network.
#[tauri::command]
pub async fn find_servers() -> Vec<FoundServer> {
    tauri::async_runtime::spawn_blocking(|| find_servers_for(SERVICE_TYPE, Duration::from_secs(2)))
        .await
        .unwrap_or_default()
}

#[cfg(test)]
mod joined;

#[cfg(test)]
mod tests {
    use super::*;
    use mdns_sd::ServiceInfo;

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

    const TEST_FINGERPRINT: &str =
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn an_empty_or_malformed_fingerprint_is_not_one() {
        assert!(!is_fingerprint(""));
        assert!(!is_fingerprint(&TEST_FINGERPRINT[..63]));
        assert!(!is_fingerprint(&TEST_FINGERPRINT.to_uppercase()));
        assert!(!is_fingerprint(&"g".repeat(64)));
        assert!(is_fingerprint(TEST_FINGERPRINT));
    }

    // Needs multicast on a network interface, like the server's own mDNS tests.
    #[test]
    fn finds_an_announced_server() {
        // A service type of its own, so a real server on the network does not
        // get in the way.
        let service_type = format!("_heemt{}._tcp.local.", std::process::id());
        let household = format!("Heem Discovery {}", std::process::id());
        let announcer = ServiceDaemon::new().unwrap();
        let properties = [
            ("name", household.as_str()),
            ("fp", TEST_FINGERPRINT),
            ("v", "1"),
        ];
        let service = ServiceInfo::new(
            &service_type,
            &household,
            "heem-discovery-test.local.",
            "",
            8443,
            &properties[..],
        )
        .unwrap()
        .enable_addr_auto();
        announcer.register(service).unwrap();

        let found = find_servers_for(&service_type, Duration::from_secs(5));
        let _ = announcer.shutdown();

        let server = found
            .iter()
            .find(|server| server.household_name == household)
            .expect("the announced server is found");
        assert_eq!(server.fingerprint, TEST_FINGERPRINT);
        assert!(server.address.ends_with(":8443"), "{}", server.address);
    }

    // By hand, with a real server running on the network:
    // `cargo test --manifest-path apps/client/src-tauri/Cargo.toml -- --ignored finds_a_running_server`
    #[test]
    #[ignore = "needs a running Heem server on the network"]
    fn finds_a_running_server() {
        let found = find_servers_for(SERVICE_TYPE, Duration::from_secs(5));
        println!("{found:?}");
        assert!(!found.is_empty());
    }
}
