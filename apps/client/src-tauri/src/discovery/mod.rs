//! Finding the server on the home network. The server announces itself with
//! mDNS as a `_heem._tcp` service. The set-up page asks for the servers that
//! answer within a short wait, and picks one.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent};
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
    /// The fingerprint of the server's key, when the announcement has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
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
                // An IPv4 address is used, so `host:port` needs no brackets or
                // scope id. A LAN address first: loopback and link-local
                // addresses rarely reach the server from another machine.
                let addresses = info.get_addresses_v4();
                let Some(address) = addresses
                    .iter()
                    .filter(|address| !address.is_loopback() && !address.is_link_local())
                    .min()
                    .or_else(|| addresses.iter().filter(|a| !a.is_loopback()).min())
                    .or_else(|| addresses.iter().min())
                    .copied()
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
                    address: format!("{address}:{}", info.get_port()),
                    fingerprint: info.get_property_val_str("fp").map(str::to_owned),
                };
                by_service.insert(fullname, found);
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

    // Needs multicast on a network interface, like the server's own mDNS tests.
    #[test]
    fn finds_an_announced_server() {
        // A service type of its own, so a real server on the network does not
        // get in the way.
        let service_type = format!("_heemt{}._tcp.local.", std::process::id());
        let household = format!("Heem Discovery {}", std::process::id());
        let announcer = ServiceDaemon::new().unwrap();
        let properties = [("name", household.as_str()), ("fp", "test-fingerprint"), ("v", "1")];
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
        assert_eq!(server.fingerprint.as_deref(), Some("test-fingerprint"));
        assert!(server.address.ends_with(":8443"), "{}", server.address);
    }

    // By hand, with a real server running on the network:
    // `cargo test --manifest-path apps/client/src-tauri/Cargo.toml -- --ignored finds_a_running_server`
    #[test]
    #[ignore = "needs a running Heem server on the network"]
    fn finds_a_running_server() {
        let found = find_servers_for(SERVICE_TYPE, Duration::from_secs(5));
        println!("{found:?}");
        assert!(found.iter().any(|server| server.fingerprint.is_some()));
    }
}
