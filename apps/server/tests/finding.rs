//! A device finds the server on the network and checks its key.

mod common;

use std::net::IpAddr;
use std::time::{Duration, Instant};

use common::client::{TestClient, public_key_fingerprint};
use heem_protocol::setup::{SetupHousehold, SetupSaved};
use heem_server::pairing::announce::SERVICE_TYPE;
use heem_server::{ServerConfig, start};
use mdns_sd::{ServiceDaemon, ServiceEvent};

// Needs multicast on a network interface, like `announced_server_is_found`.
#[tokio::test]
async fn a_device_finds_the_server_and_checks_its_key() {
    let folder = tempfile::tempdir().unwrap();
    let mut config = ServerConfig::new(folder.path());
    config.https_port = 0;
    config.http_port = 0;
    config.announce_on_mdns = true;
    let server = start(config).await.expect("the server starts");

    // Naming the household announces the server again under its name.
    let household = format!("Heem Finding {}", std::process::id());
    let mut setup = TestClient::connect(&server).await;
    setup.hello(None).await;
    let _: SetupSaved = setup
        .ask(&SetupHousehold {
            household_name: household.clone(),
            interface_language: "en".to_string(),
            time_zone: None,
            household_address: "finding.invalid".to_string(),
            household_address_confirmed: true,
        })
        .await;

    let browser = ServiceDaemon::new().unwrap();
    let events = browser.browse(SERVICE_TYPE).unwrap();
    let found = tokio::task::spawn_blocking({
        let household = household.clone();
        move || {
            let deadline = Instant::now() + Duration::from_secs(15);
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                match events.recv_timeout(left) {
                    Ok(ServiceEvent::ServiceResolved(info))
                        if info.get_fullname().starts_with(&household) =>
                    {
                        return Some(info);
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            None
        }
    })
    .await
    .unwrap()
    .expect("the announced server is found");
    let _ = browser.shutdown();

    let fingerprint = found
        .get_property_val_str("fp")
        .expect("a fingerprint")
        .to_string();
    assert_eq!(found.get_property_val_str("name"), Some(household.as_str()));
    assert_eq!(fingerprint, server.server_key_fingerprint);

    // The server at that port presents a certificate with that key.
    // It listens on IPv4 only, so the answer must carry an IPv4 address.
    let address = found
        .get_addresses_v4()
        .into_iter()
        .min()
        .map(IpAddr::V4)
        .expect("the answer has an IPv4 address");
    let mut device =
        TestClient::connect_to(address, found.get_port(), &server.ca_certificate_pem).await;
    assert_eq!(
        public_key_fingerprint(&device.server_certificate),
        fingerprint
    );
    let welcome = device.hello(None).await;
    assert_eq!(welcome.household_name, household);

    drop(device);
    drop(setup);
    server.shutdown().await;
}
