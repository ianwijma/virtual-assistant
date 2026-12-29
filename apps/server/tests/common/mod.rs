//! Helpers the integration tests share: a server on a temporary folder, a small
//! HTTP and HTTPS client, and a test mail server.

#![allow(dead_code)] // each test file uses only some of these

pub mod client;
pub mod update_feed;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};

use heem_core::ports::tool::Tool;
use heem_server::{RunningServer, ServerConfig, start};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

/// Start a server on a folder with free ports and without the mDNS announcement.
pub async fn start_server(data_dir: &Path) -> RunningServer {
    start_server_with_tools(data_dir, Vec::new()).await
}

/// Like [`start_server`], with tools added besides the modules' tools.
pub async fn start_server_with_tools(
    data_dir: &Path,
    extra_tools: Vec<Arc<dyn Tool>>,
) -> RunningServer {
    let mut config = ServerConfig::new(data_dir);
    config.https_port = 0;
    config.http_port = 0;
    config.announce_on_mdns = false;
    config.extra_tools = extra_tools;
    start(config).await.expect("the server starts")
}

/// An answer to a test request.
pub struct Response {
    /// The status code.
    pub status: u16,
    /// The header lines, as one text.
    pub headers: String,
    /// The body, as text.
    pub body: String,
    /// The body, as bytes.
    pub body_bytes: Vec<u8>,
}

/// Ask the server's plain HTTP listener for a path.
pub async fn http_get(server: &RunningServer, path: &str) -> Response {
    let stream = TcpStream::connect(("127.0.0.1", server.http_addr.port()))
        .await
        .expect("connect to HTTP");
    request(stream, "GET", path, &[], &[]).await
}

/// Ask the server's HTTPS listener for a path, trusting only the given certificate authority.
pub async fn https_get(server: &RunningServer, ca_pem: &str, path: &str) -> Response {
    https_request(server, ca_pem, "GET", path, &[], &[]).await
}

/// Send any request to the server's HTTPS listener, with header lines and a body.
pub async fn https_request(
    server: &RunningServer,
    ca_pem: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Response {
    let port = server.https_addr.port();
    https_request_to_port(port, ca_pem, method, path, headers, body).await
}

/// Like [`https_request`], for a server that runs as a program of its own.
pub async fn https_request_to_port(
    port: u16,
    ca_pem: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Response {
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(CertificateDer::from_pem_slice(ca_pem.as_bytes()).expect("a certificate"))
        .expect("the authority is accepted");
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("protocol versions")
    .with_root_certificates(roots)
    .with_no_client_auth();
    let tcp = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect to HTTPS");
    let stream = tokio_rustls::TlsConnector::from(Arc::new(config))
        .connect(ServerName::try_from("localhost").unwrap(), tcp)
        .await
        .expect("the server's certificate is trusted");
    request(stream, method, path, headers, body).await
}

async fn request<S: AsyncReadExt + AsyncWriteExt + Unpin>(
    mut stream: S,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Response {
    let mut text = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    if !headers.iter().any(|(name, _)| *name == "Host") {
        text.push_str("Host: localhost\r\n");
    }
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    if !body.is_empty() {
        text.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    text.push_str("\r\n");
    stream.write_all(text.as_bytes()).await.unwrap();
    stream.write_all(body).await.unwrap();
    let mut raw = Vec::new();
    // The server closes the connection, sometimes without a TLS close notice.
    let _ = stream.read_to_end(&mut raw).await;
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("a complete answer");
    let body_bytes = raw[split + 4..].to_vec();
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let body = String::from_utf8_lossy(&body_bytes).to_string();
    let (head, body) = (head.as_str(), body);
    let (status_line, headers) = head.split_once("\r\n").unwrap_or((head, ""));
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .expect("a status code");
    Response {
        status,
        headers: headers.to_string(),
        body,
        body_bytes,
    }
}

/// A mail server that accepts every mail and keeps what it received.
pub struct SmtpSink {
    /// The port it listens on, on 127.0.0.1.
    pub port: u16,
    received: Arc<Mutex<Vec<String>>>,
}

impl SmtpSink {
    /// Start the mail server on a free port.
    pub async fn start() -> Self {
        Self::start_refusing(None).await
    }

    /// Start a mail server that refuses every mail to one address, if given.
    pub async fn start_refusing(address: Option<&str>) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let kept = received.clone();
        let refused = address.map(|address| format!("RCPT TO:<{address}>").to_ascii_uppercase());
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(talk(stream, kept.clone(), refused.clone()));
            }
        });
        Self { port, received }
    }

    /// The text of every mail received so far (headers and body).
    pub fn messages(&self) -> Vec<String> {
        self.received.lock().unwrap().clone()
    }
}

/// Speak just enough SMTP to take a mail.
async fn talk(stream: TcpStream, received: Arc<Mutex<Vec<String>>>, refused: Option<String>) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read);
    let mut mail = String::new();
    let mut in_body = false;
    if write.write_all(b"220 sink ESMTP\r\n").await.is_err() {
        return;
    }
    let mut line = String::new();
    loop {
        line.clear();
        if lines.read_line(&mut line).await.unwrap_or(0) == 0 {
            return;
        }
        let answer: &[u8] = if in_body {
            if line == ".\r\n" {
                in_body = false;
                received.lock().unwrap().push(std::mem::take(&mut mail));
                b"250 queued\r\n"
            } else {
                mail.push_str(&line);
                continue;
            }
        } else {
            let command = line.trim().to_ascii_uppercase();
            if command.starts_with("EHLO") || command.starts_with("HELO") {
                b"250 sink\r\n"
            } else if command == "DATA" {
                in_body = true;
                b"354 go ahead\r\n"
            } else if command == "QUIT" {
                let _ = write.write_all(b"221 bye\r\n").await;
                return;
            } else if refused.as_ref().is_some_and(|to| command.starts_with(to)) {
                b"550 no\r\n"
            } else {
                b"250 OK\r\n"
            }
        };
        if write.write_all(answer).await.is_err() {
            return;
        }
    }
}

/// The address a client connects to for a port on this machine.
pub fn local(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}
