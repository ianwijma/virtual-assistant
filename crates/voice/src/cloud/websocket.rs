//! A TLS websocket to a cloud provider, with headers on the request.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use heem_core::ports::PortError;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Error as WebSocketError;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;

use super::status_error;

/// A connected websocket.
pub(super) type Socket = WebSocketStream<TlsStream<TcpStream>>;

/// How long the connection and the handshake may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Connect to a `wss://` address, with `headers` on the handshake request. The
/// header values are secrets: they are kept out of every error.
pub(super) async fn connect(
    provider: &str,
    url: &str,
    headers: &[(&'static str, String)],
) -> Result<Socket, PortError> {
    let mut request = url
        .into_client_request()
        .map_err(|_| PortError::other(format!("{provider}: bad address")))?;
    for (name, value) in headers {
        let mut value = HeaderValue::from_str(value)
            .map_err(|_| PortError::refused(format!("{provider}: the API key is not valid")))?;
        value.set_sensitive(true);
        request.headers_mut().insert(*name, value);
    }
    let uri = request.uri().clone();
    let host = uri
        .host()
        .ok_or_else(|| PortError::other(format!("{provider}: no host")))?
        .to_string();
    let port = uri.port_u16().unwrap_or(443);
    let server_name = ServerName::try_from(host.clone())
        .map_err(|_| PortError::other(format!("{provider}: bad host")))?;

    let handshake = async {
        let tcp = TcpStream::connect((host.as_str(), port))
            .await
            .map_err(|error| PortError::unavailable(format!("{provider}: {error}")))?;
        let tls = TlsConnector::from(tls_config())
            .connect(server_name, tcp)
            .await
            .map_err(|error| PortError::unavailable(format!("{provider}: {error}")))?;
        match tokio_tungstenite::client_async(request, tls).await {
            Ok((socket, _)) => Ok(socket),
            Err(WebSocketError::Http(response)) => {
                Err(status_error(provider, response.status().as_u16()))
            }
            Err(error) => Err(PortError::unavailable(format!("{provider}: {error}"))),
        }
    };
    tokio::time::timeout(CONNECT_TIMEOUT, handshake)
        .await
        .map_err(|_| PortError::unavailable(format!("{provider}: no answer")))?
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
