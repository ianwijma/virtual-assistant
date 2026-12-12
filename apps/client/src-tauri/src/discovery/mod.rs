//! Finding the server on the home network. The server announces itself with
//! mDNS as a `_heem._tcp` service. While the set-up page's server step is
//! open, a search runs: servers appear as they are found and disappear when
//! they go away.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_protocol::session::ProtocolVersion;
use mdns_sd::{RecvTimeoutError, ScopedIp, ServiceDaemon, ServiceEvent};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime, State};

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
    /// Whether this app can work with the server's protocol version, by the
    /// same rule as `session.hello`.
    pub protocol_compatible: bool,
}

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

/// The server a resolved service describes, if it can be connected to and is
/// pinned.
fn server_of(info: &mdns_sd::ResolvedService, instance_suffix: &str) -> Option<FoundServer> {
    let addresses: Vec<(IpAddr, u32)> = info
        .get_addresses()
        .iter()
        .filter_map(|address| match address {
            ScopedIp::V4(v4) => Some((IpAddr::V4(*v4.addr()), 0)),
            ScopedIp::V6(v6) => Some((IpAddr::V6(*v6.addr()), v6.scope_id().index)),
            _ => None,
        })
        .collect();
    let address = choose_address(&addresses, info.get_port())?;
    // Only a pinned server is offered: trust on first use is for a typed
    // address, not for an announcement without a key.
    let fingerprint = info
        .get_property_val_str("fp")
        .filter(|text| is_fingerprint(text))
        .map(str::to_owned)?;
    let fullname = info.get_fullname();
    let household_name = info
        .get_property_val_str("name")
        .map(str::to_owned)
        .unwrap_or_else(|| {
            fullname
                .strip_suffix(instance_suffix)
                .unwrap_or(fullname)
                .to_owned()
        });
    let protocol_compatible = protocol_compatible(info.get_property_val_str("v"));
    Some(FoundServer {
        household_name,
        address,
        fingerprint,
        protocol_compatible,
    })
}

/// A running search for servers on the home network. It calls `on_change`
/// with the whole list whenever a server appears or goes away, until it is
/// stopped or dropped.
pub struct ServerSearch {
    daemon: ServiceDaemon,
    stopping: Arc<AtomicBool>,
}

impl ServerSearch {
    /// Starts browsing for `service_type`. A failure of the mDNS daemon gives
    /// `None`.
    pub fn start(
        service_type: &str,
        on_change: impl Fn(Vec<FoundServer>) + Send + 'static,
    ) -> Option<Self> {
        let daemon = match ServiceDaemon::new() {
            Ok(daemon) => daemon,
            Err(error) => {
                eprintln!("heem: could not start the mDNS browser: {error}");
                return None;
            }
        };
        let events = match daemon.browse(service_type) {
            Ok(events) => events,
            Err(error) => {
                eprintln!("heem: could not browse for servers: {error}");
                let _ = daemon.shutdown();
                return None;
            }
        };
        let stopping = Arc::new(AtomicBool::new(false));
        let instance_suffix = format!(".{service_type}");
        {
            let stopping = stopping.clone();
            std::thread::spawn(move || {
                let mut servers: BTreeMap<String, FoundServer> = BTreeMap::new();
                while !stopping.load(Ordering::Relaxed) {
                    let changed = match events.recv_timeout(Duration::from_millis(200)) {
                        Ok(ServiceEvent::ServiceResolved(info)) => found(
                            &mut servers,
                            info.get_fullname().to_string(),
                            server_of(&info, &instance_suffix),
                        ),
                        Ok(ServiceEvent::ServiceRemoved(_, fullname)) => {
                            gone(&mut servers, &fullname)
                        }
                        Ok(_) => false,
                        Err(RecvTimeoutError::Timeout) => false,
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                    if changed && !stopping.load(Ordering::Relaxed) {
                        on_change(sorted(&servers));
                    }
                }
            });
        }
        Some(Self { daemon, stopping })
    }

    /// Ends the search. It does not wait: the thread ends by itself within one
    /// poll.
    pub fn stop(self) {
        self.finish();
    }

    fn finish(&self) {
        self.stopping.store(true, Ordering::Relaxed);
        let _ = self.daemon.shutdown();
    }
}

impl Drop for ServerSearch {
    fn drop(&mut self) {
        self.finish();
    }
}

/// Browses for `service_type` for `wait` and returns the servers found by
/// then, sorted by household name. For tests.
#[cfg(test)]
fn find_servers_for(service_type: &str, wait: Duration) -> Vec<FoundServer> {
    let latest = Arc::new(Mutex::new(Vec::new()));
    let sink = latest.clone();
    let Some(search) = ServerSearch::start(service_type, move |list| *sink.lock().unwrap() = list)
    else {
        return Vec::new();
    };
    std::thread::sleep(wait);
    search.stop();
    std::mem::take(&mut *latest.lock().unwrap())
}

/// The running search, kept by the app while the set-up page's server step is
/// open.
#[derive(Default)]
pub struct Searching(Mutex<Option<ServerSearch>>);

/// The event that carries the list of servers found, whenever it changes.
pub const SERVERS_EVENT: &str = "discovery-servers";

/// The set-up page starts the search; the list of servers comes as events.
#[tauri::command]
pub async fn discovery_start<R: Runtime>(
    app: AppHandle<R>,
    searching: State<'_, Searching>,
) -> Result<(), String> {
    let mut running = searching.0.lock().unwrap();
    if let Some(search) = running.take() {
        search.stop();
    }
    let search = ServerSearch::start(SERVICE_TYPE, move |list| {
        let _ = app.emit(SERVERS_EVENT, list);
    })
    .ok_or_else(|| "could not search the home network".to_owned())?;
    *running = Some(search);
    Ok(())
}

/// The set-up page ends the search.
#[tauri::command]
pub async fn discovery_stop(searching: State<'_, Searching>) -> Result<(), String> {
    if let Some(search) = searching.0.lock().unwrap().take() {
        search.stop();
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod joined;

#[cfg(test)]
mod tests {
    use super::*;
    use heem_protocol::session::PROTOCOL_VERSION;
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

        let (sender, lists) = std::sync::mpsc::channel();
        let search = ServerSearch::start(&service_type, move |list| {
            let _ = sender.send(list);
        })
        .expect("the search starts");
        let has_household =
            |list: &Vec<FoundServer>| list.iter().any(|server| server.household_name == household);

        // The server appears.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let list = loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let list = lists
                .recv_timeout(left)
                .expect("the announced server is found");
            if has_household(&list) {
                break list;
            }
        };
        let server = list
            .iter()
            .find(|server| server.household_name == household)
            .unwrap();
        assert_eq!(server.fingerprint, TEST_FINGERPRINT);
        assert!(server.protocol_compatible);
        assert!(server.address.ends_with(":8443"), "{}", server.address);

        // It goes away again.
        let fullname = format!("{household}.{service_type}");
        let _ = announcer.unregister(&fullname).unwrap().recv();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let list = lists
                .recv_timeout(left)
                .expect("the server is dropped after it goes away");
            if !has_household(&list) {
                break;
            }
        }
        search.stop();
        let _ = announcer.shutdown();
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
