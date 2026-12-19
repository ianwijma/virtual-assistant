//! A TLS websocket to a cloud provider, with headers on the request.
//!
//! The opening handshake is written here, not by tungstenite: tungstenite's
//! client handshake traces the whole request, headers and all, so an API key
//! could reach a trace log. Here the request is never logged. tungstenite takes
//! over once the connection is upgraded.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use heem_core::ports::PortError;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::handshake::client::generate_key;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::Role;

use super::status_error;

/// A connected websocket.
pub(super) type Socket = WebSocketStream<TlsStream<TcpStream>>;

/// How long the connection and the handshake may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// The longest handshake answer read.
const MAX_ANSWER_BYTES: usize = 16 * 1024;

/// Connect to a `wss://` address, with `headers` on the handshake request. The
/// header values are secrets: they are kept out of every error and every log.
pub(super) async fn connect(
    provider: &str,
    url: &str,
    headers: &[(&'static str, String)],
) -> Result<Socket, PortError> {
    let url = reqwest::Url::parse(url)
        .map_err(|_| PortError::other(format!("{provider}: bad address")))?;
    let host = url
        .host_str()
        .ok_or_else(|| PortError::other(format!("{provider}: no host")))?
        .to_string();
    let port = url.port().unwrap_or(443);
    let server_name = ServerName::try_from(host.clone())
        .map_err(|_| PortError::other(format!("{provider}: bad host")))?;
    let target = match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_string(),
    };
    let key = generate_key();
    let request = handshake_request(provider, &host, &target, &key, headers)?;

    let handshake = async {
        let tcp = TcpStream::connect((host.as_str(), port))
            .await
            .map_err(|error| PortError::unavailable(format!("{provider}: {error}")))?;
        let mut tls = TlsConnector::from(tls_config())
            .connect(server_name, tcp)
            .await
            .map_err(|error| PortError::unavailable(format!("{provider}: {error}")))?;
        tls.write_all(request.as_bytes())
            .await
            .map_err(|error| PortError::unavailable(format!("{provider}: {error}")))?;
        tls.flush()
            .await
            .map_err(|error| PortError::unavailable(format!("{provider}: {error}")))?;
        let answer = read_answer(provider, &mut tls).await?;
        check_answer(provider, &answer, &key)?;
        Ok(WebSocketStream::from_raw_socket(tls, Role::Client, None).await)
    };
    tokio::time::timeout(CONNECT_TIMEOUT, handshake)
        .await
        .map_err(|_| PortError::unavailable(format!("{provider}: no answer")))?
}

/// The opening request. A header value with a line break is refused, so a key
/// cannot add lines to the request.
fn handshake_request(
    provider: &str,
    host: &str,
    target: &str,
    key: &str,
    headers: &[(&'static str, String)],
) -> Result<String, PortError> {
    let mut request = format!(
        "GET {target} HTTP/1.1\r\nHost: {host}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\
         Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {key}\r\n"
    );
    for (name, value) in headers {
        if value.contains(['\r', '\n']) {
            return Err(PortError::refused(format!(
                "{provider}: the API key is not valid"
            )));
        }
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    Ok(request)
}

/// Read the answer's head, up to the blank line, one byte at a time so that
/// nothing after it is taken from the websocket.
async fn read_answer(provider: &str, tls: &mut TlsStream<TcpStream>) -> Result<String, PortError> {
    let mut answer = Vec::new();
    while !answer.ends_with(b"\r\n\r\n") {
        if answer.len() >= MAX_ANSWER_BYTES {
            return Err(PortError::unavailable(format!(
                "{provider}: the handshake answer is too long"
            )));
        }
        let byte = tls
            .read_u8()
            .await
            .map_err(|error| PortError::unavailable(format!("{provider}: {error}")))?;
        answer.push(byte);
    }
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

/// The answer must switch to the websocket protocol (`Upgrade: websocket`,
/// `Connection: Upgrade`) and prove it read our key.
fn check_answer(provider: &str, answer: &str, key: &str) -> Result<(), PortError> {
    let mut lines = answer.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| PortError::unavailable(format!("{provider}: no HTTP answer")))?;
    if status != 101 {
        return Err(status_error(provider, status));
    }
    let headers: Vec<(&str, &str)> = lines
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.trim(), value.trim()))
        })
        .collect();
    let header = |wanted: &str| {
        headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
            .map(|(_, value)| *value)
    };
    let upgrades = header("upgrade").is_some_and(|value| value.eq_ignore_ascii_case("websocket"));
    let connection_upgrades = header("connection").is_some_and(|value| {
        value
            .split(',')
            .any(|token| token.trim().eq_ignore_ascii_case("upgrade"))
    });
    let accept = header("sec-websocket-accept");
    if !upgrades
        || !connection_upgrades
        || accept != Some(derive_accept_key(key.as_bytes()).as_str())
    {
        return Err(PortError::unavailable(format!(
            "{provider}: the handshake answer is not a websocket"
        )));
    }
    Ok(())
}

/// The TLS settings: the roots of the machine.
fn tls_config() -> Arc<ClientConfig> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let mut roots = rustls::RootCertStore::empty();
            roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let config = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("the ring provider has the default protocol versions")
                .with_root_certificates(roots)
                .with_no_client_auth();
            Arc::new(config)
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_must_switch_and_carry_the_accept_key() {
        let key = "dGhlIHNhbXBsZSBub25jZQ==";
        let good = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\
                    Connection: Upgrade\r\n\
                    sec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n";
        assert!(check_answer("test", good, key).is_ok());
        let no_upgrade = "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\n\
                          sec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n";
        assert!(check_answer("test", no_upgrade, key).is_err());
        let refused = "HTTP/1.1 401 Unauthorized\r\n\r\n";
        assert_eq!(
            check_answer("test", refused, key).unwrap_err().kind,
            heem_core::ports::PortErrorKind::Refused
        );
    }

    #[test]
    fn a_key_with_a_line_break_is_refused() {
        let headers = [("X-API-Key", "abc\r\nEvil: 1".to_string())];
        assert!(handshake_request("test", "host", "/", "key", &headers).is_err());
    }
}
