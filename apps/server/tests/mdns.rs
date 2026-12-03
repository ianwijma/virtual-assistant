//! The server announces itself on the home network.

use std::time::{Duration, Instant};

use heem_server::pairing::announce::{SERVICE_TYPE, announce};
use mdns_sd::{ServiceDaemon, ServiceEvent};

// Needs multicast on a network interface. If the machine has none, this fails
// and can be skipped with `--skip announced_server_is_found`.
#[test]
fn announced_server_is_found() {
    let household = format!("Heem Test {}", std::process::id());
    let announcement = announce(&household, 8443, "abc123").unwrap();

    let browser = ServiceDaemon::new().unwrap();
    let events = browser.browse(SERVICE_TYPE).unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut found = None;
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match events.recv_timeout(left) {
            Ok(ServiceEvent::ServiceResolved(info))
                if info.get_fullname().starts_with(&household) =>
            {
                found = Some(info);
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let info = found.expect("the announced server is found");
    assert_eq!(info.get_port(), 8443);
    assert_eq!(info.get_property_val_str("fp"), Some("abc123"));
    assert_eq!(info.get_property_val_str("name"), Some(household.as_str()));
    assert_eq!(info.get_property_val_str("v"), Some("1"));

    announcement.stop();
    let _ = browser.shutdown();
}
