//! Starting the server from an empty folder.

mod common;

use common::{http_get, https_get, start_server};

#[tokio::test]
async fn test_page_is_served_over_ipv6_too() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let port = server.http_addr.port();
    // A machine without an IPv6 loopback (or with IPv6 off) cannot run this check.
    if std::net::TcpListener::bind("[::1]:0").is_err() {
        eprintln!("no IPv6 loopback here, skipping");
        server.shutdown().await;
        return;
    }
    let mut stream = tokio::net::TcpStream::connect(("::1", port))
        .await
        .expect("the server must be reachable over ::1");
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw).await;
    assert!(String::from_utf8_lossy(&raw).starts_with("HTTP/1.1 200"));
    server.shutdown().await;
}

#[tokio::test]
async fn shutdown_lets_the_tool_server_port_go() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let address = server.state.tool_server.address();
    tokio::net::TcpStream::connect(address)
        .await
        .expect("the tool server listens while the server runs");
    server.shutdown().await;
    assert!(
        tokio::net::TcpStream::connect(address).await.is_err(),
        "the tool server's port must not accept a connection after shutdown"
    );
}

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
    for path in ["/", "/app/"] {
        let link = format!(
            "href=\"https://localhost:{}{path}\"",
            server.https_addr.port()
        );
        assert!(install_page.body.contains(&link), "{link}");
    }
    for path in ["/app", "/app/", "/app/lists/01JGABCDEF"] {
        assert_eq!(http_get(&server, path).await.body, install_page.body);
    }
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

#[tokio::test]
async fn missing_server_key_stops_the_start() {
    let folder = tempfile::tempdir().unwrap();
    start_server(folder.path()).await.shutdown().await;
    std::fs::remove_file(folder.path().join("server.key")).unwrap();

    let config = heem_server::bootstrap::ServerConfig {
        https_port: 0,
        http_port: 0,
        announce_on_mdns: false,
        ..heem_server::bootstrap::ServerConfig::new(folder.path())
    };
    let error = heem_server::bootstrap::start(config).await.err().unwrap();
    assert!(error.to_string().contains("server.key is missing"));
}

#[cfg(unix)]
#[tokio::test]
async fn new_data_folder_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let parent = tempfile::tempdir().unwrap();
    let data = parent.path().join("data");
    start_server(&data).await.shutdown().await;
    let mode = std::fs::metadata(&data).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}
