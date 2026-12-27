//! The desktop's search for servers, with `mdns-sd`.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mdns_sd::{RecvTimeoutError, ScopedIp, ServiceDaemon, ServiceEvent};
use tauri::{AppHandle, Emitter, Runtime, State};

use super::{FoundServer, SERVERS_EVENT, announced_server, found, gone, sorted};

/// The service type the server announces.
pub const SERVICE_TYPE: &str = "_heem._tcp.local.";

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
    let fullname = info.get_fullname();
    announced_server(
        fullname.strip_suffix(instance_suffix).unwrap_or(fullname),
        &addresses,
        info.get_port(),
        info.get_property_val_str("fp"),
        info.get_property_val_str("name"),
        info.get_property_val_str("v"),
    )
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

/// The address (`host:port`) at which the server with this key announces itself
/// now, if it does within this time.
pub async fn find_by_key(fingerprint: &str, within: Duration) -> Option<String> {
    let (sender, mut lists) = tokio::sync::mpsc::unbounded_channel();
    let search = ServerSearch::start(SERVICE_TYPE, move |list| {
        let _ = sender.send(list);
    })?;
    let found = tokio::time::timeout(within, async {
        while let Some(list) = lists.recv().await {
            let server = list
                .into_iter()
                .find(|server| server.fingerprint.eq_ignore_ascii_case(fingerprint));
            if let Some(server) = server {
                return Some(server.address);
            }
        }
        None
    })
    .await;
    search.stop();
    found.ok().flatten()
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
mod tests {
    use super::*;
    use crate::discovery::tests::TEST_FINGERPRINT;
    use mdns_sd::ServiceInfo;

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
