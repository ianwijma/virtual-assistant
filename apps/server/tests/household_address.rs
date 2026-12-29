//! The household's one address: chosen in the set-up, named by the certificate
//! and told to the devices.

mod common;

use std::sync::Arc;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::settings::SETTING_CHANGED;
use heem_protocol::ids::{ChangeId, LogId};
use heem_protocol::session::{ServerAddressKind, ServerAddresses};
use heem_protocol::setup::{
    SetupAiProvider, SetupHousehold, SetupNeeded, SetupRefused, SetupRefusedReason, SetupSaved,
};
use heem_protocol::sync::{Change, NOT_ALLOWED, Push, PushResult};
use heem_server::RunningServer;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use serde_json::json;
use tokio::net::TcpStream;

/// The household step with this address, not yet confirmed. The names end in
/// `.invalid`, which never resolves.
fn household(address: &str) -> SetupHousehold {
    SetupHousehold {
        household_name: "Casa Test".to_string(),
        interface_language: "en".to_string(),
        time_zone: None,
        household_address: address.to_string(),
        household_address_confirmed: false,
    }
}

/// The same, sent again after the warning that the address leads elsewhere.
fn confirmed(address: &str) -> SetupHousehold {
    SetupHousehold {
        household_address_confirmed: true,
        ..household(address)
    }
}

/// Whether a new TLS connection that asks for this name trusts the certificate
/// of the server, against the server's own authority.
async fn certificate_names(server: &RunningServer, name: &str) -> bool {
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(CertificateDer::from_pem_slice(server.ca_certificate_pem.as_bytes()).unwrap())
        .unwrap();
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_root_certificates(roots)
    .with_no_client_auth();
    let tcp = TcpStream::connect(("127.0.0.1", server.https_addr.port()))
        .await
        .unwrap();
    tokio_rustls::TlsConnector::from(Arc::new(config))
        .connect(ServerName::try_from(name.to_owned()).unwrap(), tcp)
        .await
        .is_ok()
}

#[tokio::test]
async fn the_ai_provider_is_refused_while_no_address_is_chosen() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    client.sign_in_personal(&sink, "admin@example.org").await;

    let refused: SetupRefused = client
        .ask(&SetupAiProvider {
            assistant_name: "Heem".to_string(),
            language: "en".to_string(),
            provider_name: "openrouter".to_string(),
            model_name: String::new(),
            api_key: "sk-test-key".to_string(),
            household_address: "house.invalid".to_string(),
        })
        .await;
    assert_eq!(refused.reason, SetupRefusedReason::HouseholdAddressMissing);
    assert!(!server.state.identity.household_address_fixed().unwrap());
    server.shutdown().await;
}

#[tokio::test]
async fn the_address_of_the_set_up_is_served_told_and_then_fixed() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    assert!(!certificate_names(&server, "home.invalid").await);

    let refused: SetupRefused = client.ask(&household("https://home.invalid")).await;
    assert_eq!(refused.reason, SetupRefusedReason::HouseholdAddressNotValid);

    // The name does not lead here: nothing is saved without the confirmation.
    let refused: SetupRefused = client.ask(&household("home.invalid")).await;
    assert_eq!(
        refused.reason,
        SetupRefusedReason::HouseholdAddressElsewhere
    );
    assert!(!certificate_names(&server, "home.invalid").await);
    assert!(
        server
            .state
            .settings
            .audit()
            .list(&Default::default())
            .unwrap()
            .is_empty()
    );
    let _: SetupSaved = client.ask(&confirmed("Home.Invalid")).await;
    assert!(certificate_names(&server, "home.invalid").await);
    // Before the AI provider step the last one counts.
    let _: SetupSaved = client.ask(&confirmed("house.invalid")).await;
    assert!(certificate_names(&server, "house.invalid").await);

    let granted = client.sign_in_personal(&sink, "admin@example.org").await;
    let (needed, _) = client.expect::<SetupNeeded>().await;
    assert_eq!(
        needed.suggested_household_address.as_deref(),
        Some("house.invalid")
    );
    let provider = |seen: &str| SetupAiProvider {
        assistant_name: "Heem".to_string(),
        language: "en".to_string(),
        provider_name: "openrouter".to_string(),
        model_name: String::new(),
        api_key: "sk-test-key".to_string(),
        household_address: seen.to_string(),
    };
    // A window that still shows the address before the last one: it is told
    // the stored one, and nothing is saved.
    client.send(&provider("home.invalid")).await;
    let (needed, _) = client.expect::<SetupNeeded>().await;
    assert_eq!(
        needed.suggested_household_address.as_deref(),
        Some("house.invalid")
    );
    let (refused, _) = client.expect::<SetupRefused>().await;
    assert_eq!(refused.reason, SetupRefusedReason::HouseholdAddressChanged);
    assert!(!server.state.identity.household_address_fixed().unwrap());
    assert!(server.state.assistants.list().unwrap().is_empty());
    assert_eq!(server.state.vault.get("openrouter_api_key"), None);
    // The same address written another way is the same.
    let _: SetupSaved = client.ask(&provider("House.Invalid.")).await;

    let refused: SetupRefused = client.ask(&confirmed("other.invalid")).await;
    assert_eq!(refused.reason, SetupRefusedReason::HouseholdAddressFixed);
    // The stored address needs no confirmation again.
    let _: SetupSaved = client.ask(&household("house.invalid")).await;

    // It stays fixed when the assistant is deleted later.
    server
        .state
        .database
        .with(|connection| connection.execute("DELETE FROM assistants", []))
        .unwrap();
    let refused: SetupRefused = client.ask(&confirmed("other.invalid")).await;
    assert_eq!(refused.reason, SetupRefusedReason::HouseholdAddressFixed);

    // An admin's ordinary write is refused.
    let result: PushResult = client
        .ask(&Push {
            changes: vec![Change {
                change: ChangeId("address".to_string()),
                log: LogId::Household,
                record_key: None,
                based_on: None,
                creates_record: false,
                kind: SETTING_CHANGED.to_string(),
                data: json!({
                    "owner": "household",
                    "setting_key": "household_address",
                    "value": "other.invalid",
                }),
            }],
        })
        .await;
    assert!(result.accepted.is_empty());
    assert_eq!(result.refused[0].reason.as_deref(), Some(NOT_ALLOWED));

    let mut device = TestClient::connect(&server).await;
    device.hello(Some(&granted.credential)).await;
    let (told, _) = device.expect::<ServerAddresses>().await;
    let chosen = format!("house.invalid:{}", server.https_addr.port());
    assert_eq!(told.addresses[0].kind, ServerAddressKind::Household);
    assert_eq!(told.addresses[0].address, chosen);
    let listed = told.addresses.iter().filter(|a| a.address == chosen);
    assert_eq!(listed.count(), 1);

    server.shutdown().await;
    let server = start_server(folder.path()).await;
    assert!(certificate_names(&server, "house.invalid").await);
    server.shutdown().await;
}
