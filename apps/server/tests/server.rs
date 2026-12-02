//! Starting the server from an empty folder.

mod common;

use common::{http_get, https_get, start_server};

#[tokio::test]
async fn empty_folder_serves_certificate_and_test_page() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;

    let certificate = http_get(&server, "/ca.crt").await;
    assert_eq!(certificate.status, 200);
    assert!(certificate.headers.contains("application/x-x509-ca-cert"));
    assert!(certificate.body.starts_with("-----BEGIN CERTIFICATE-----"));
    assert_eq!(certificate.body, server.ca_certificate_pem);

    let install_page = http_get(&server, "/").await;
    assert_eq!(install_page.status, 200);
    assert!(install_page.body.contains("/ca.crt"));
    assert!(
        install_page
            .body
            .contains(&format!("https://localhost:{}/", server.https_addr.port()))
    );
    assert_eq!(http_get(&server, "/other").await.status, 404);

    let test_page = https_get(&server, &certificate.body, "/").await;
    assert_eq!(test_page.status, 200);
    assert!(test_page.body.contains("test page"));

    #[cfg(unix)]
    for name in ["ca.key", "server.key", "vault.json"] {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(folder.path().join(name))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{name}");
    }

    server.shutdown().await;
}

#[tokio::test]
async fn restart_keeps_the_keys() {
    let folder = tempfile::tempdir().unwrap();
    let first = start_server(folder.path()).await;
    let fingerprint = first.server_key_fingerprint.clone();
    let certificate = first.ca_certificate_pem.clone();
    assert_eq!(fingerprint.len(), 64);
    first.shutdown().await;

    let second = start_server(folder.path()).await;
    assert_eq!(second.server_key_fingerprint, fingerprint);
    assert_eq!(second.ca_certificate_pem, certificate);
    assert_eq!(second.ca_certificate_fingerprint.len(), 32 * 3 - 1);
    let test_page = https_get(&second, &certificate, "/").await;
    assert_eq!(test_page.status, 200);
    second.shutdown().await;
}

#[tokio::test]
async fn missing_authority_key_stops_the_start() {
    let folder = tempfile::tempdir().unwrap();
    start_server(folder.path()).await.shutdown().await;
    std::fs::remove_file(folder.path().join("ca.key")).unwrap();

    let config = heem_server::bootstrap::ServerConfig {
        https_port: 0,
        http_port: 0,
        announce_on_mdns: false,
        ..heem_server::bootstrap::ServerConfig::new(folder.path())
    };
    let error = heem_server::bootstrap::start(config).await.err().unwrap();
    assert!(error.to_string().contains("ca.key is missing"));
}
