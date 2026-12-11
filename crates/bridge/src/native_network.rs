//! The native `Network`: a TLS WebSocket that trusts one key.
//!
//! A native app does not trust certificate authorities or names. It checks
//! that the SHA-256 of the server certificate's public key (the DER
//! `SubjectPublicKeyInfo`, as lowercase hex) is the fingerprint it pins. With
//! no pin, it trusts the key of the first connection and keeps it (trust on
//! first use). The handshake signatures are still verified.

use std::sync::{Arc, Mutex, MutexGuard};

use futures::stream::SplitSink;
use futures::{SinkExt, StreamExt};
use heem_core::ports::network::{Connection, Frame, Network};
use heem_core::ports::{PortError, Stream, boxed};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use sha2::{Digest, Sha256};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message as WireMessage;

type Socket = WebSocketStream<TlsStream<TcpStream>>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// The SHA-256 of a DER encoded public key, as lowercase hex.
pub fn fingerprint(public_key_der: &[u8]) -> String {
    Sha256::digest(public_key_der)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// One DER element: its whole bytes (header included), its content, and the rest.
fn element(input: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let length_byte = *input.get(1)?;
    let (header, length) = if length_byte < 0x80 {
        (2, usize::from(length_byte))
    } else {
        let count = usize::from(length_byte & 0x7f);
        if count == 0 || count > 4 {
            return None;
        }
        let digits = input.get(2..2 + count)?;
        (
            2 + count,
            digits
                .iter()
                .fold(0usize, |sum, digit| (sum << 8) | usize::from(*digit)),
        )
    };
    let end = header.checked_add(length)?;
    Some((
        input.get(..end)?,
        input.get(header..end)?,
        input.get(end..)?,
    ))
}

/// The `SubjectPublicKeyInfo` of a DER certificate.
fn public_key_info(certificate: &[u8]) -> Option<&[u8]> {
    let (_, certificate, _) = element(certificate)?;
    let (_, mut fields, _) = element(certificate)?;
    // [0] version is optional. Then: serial, signature, issuer, validity, subject.
    if *fields.first()? == 0xa0 {
        fields = element(fields)?.2;
    }
    for _ in 0..5 {
        fields = element(fields)?.2;
    }
    Some(element(fields)?.0)
}

/// The fingerprint of the key in a DER certificate.
fn certificate_fingerprint(certificate: &CertificateDer<'_>) -> Result<String, rustls::Error> {
    public_key_info(certificate)
        .map(fingerprint)
        .ok_or_else(|| rustls::Error::General("the server certificate cannot be read".into()))
}

/// Accepts the certificate whose key has the pinned fingerprint. With no pin it
/// accepts any well-formed certificate: the caller keeps the key afterwards.
#[derive(Debug)]
struct PinVerifier {
    pin: Option<String>,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for PinVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let seen = certificate_fingerprint(end_entity)?;
        match &self.pin {
            Some(pin) if !pin.eq_ignore_ascii_case(&seen) => Err(rustls::Error::General(
                "the server's key is not the pinned key".into(),
            )),
            _ => Ok(ServerCertVerified::assertion()),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// A TLS client configuration that trusts only the key with this fingerprint
/// (`None`: any well-formed certificate, as for trust on first use). The same
/// check the pinned network makes, for an HTTPS client.
pub fn pinned_client_config(pin: Option<String>) -> Result<rustls::ClientConfig, PortError> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = PinVerifier {
        pin,
        algorithms: provider.signature_verification_algorithms,
    };
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| PortError::other(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth())
}

/// Connects to `wss://host[:port]/path`, trusting only the pinned key.
pub struct PinnedNetwork {
    pin: Mutex<Option<String>>,
    provider: Arc<CryptoProvider>,
}

impl PinnedNetwork {
    /// A network that trusts the key with this fingerprint (lowercase hex of the
    /// SHA-256 of its DER public key info). `None`: trust the key of the first
    /// connection and keep it.
    pub fn new(pinned: Option<String>) -> Self {
        Self {
            pin: Mutex::new(pinned),
            provider: Arc::new(rustls::crypto::ring::default_provider()),
        }
    }

    /// The pinned fingerprint: the one given, or the one kept from the first connection.
    pub fn pinned(&self) -> Option<String> {
        lock(&self.pin).clone()
    }

    /// Replace the pin. `None` goes back to trust on first use.
    pub fn set_pinned(&self, pinned: Option<String>) {
        *lock(&self.pin) = pinned;
    }
}

/// The host and port of a `wss` URL. The port is 443 when there is none.
fn host_and_port(address: &str) -> Result<(String, u16), PortError> {
    let rest = address
        .strip_prefix("wss://")
        .ok_or_else(|| PortError::other(format!("not a wss address: {address}")))?;
    let authority = rest.split('/').next().unwrap_or(rest);
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (
            host,
            port.parse::<u16>()
                .map_err(|_| PortError::other(format!("bad port in {address}")))?,
        ),
        _ => (authority, 443),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() {
        return Err(PortError::other(format!("no host in {address}")));
    }
    Ok((host.to_owned(), port))
}

/// The text without a `%scope` zone id (up to the closing `]` or the end).
fn without_scope(text: &str) -> String {
    match text.split_once('%') {
        Some((before, after)) => match after.find(']') {
            Some(end) => format!("{before}{}", &after[end..]),
            None => before.to_owned(),
        },
        None => text.to_owned(),
    }
}

/// The socket address to dial. A link-local host such as `fe80::1%2` keeps
/// its interface index.
fn socket_address(host: &str, port: u16) -> Result<Option<std::net::SocketAddr>, PortError> {
    if !host.contains('%') {
        return Ok(None);
    }
    let address: std::net::SocketAddrV6 = format!("[{host}]:{port}")
        .parse()
        .map_err(|e: std::net::AddrParseError| PortError::other(e.to_string()))?;
    Ok(Some(std::net::SocketAddr::V6(address)))
}

#[async_trait::async_trait]
impl Network for PinnedNetwork {
    async fn connect(&self, address: &str) -> Result<Box<dyn Connection>, PortError> {
        let (host, port) = host_and_port(address)?;
        let pin = self.pinned();
        let verifier = PinVerifier {
            pin: pin.clone(),
            algorithms: self.provider.signature_verification_algorithms,
        };
        let config = rustls::ClientConfig::builder_with_provider(Arc::clone(&self.provider))
            .with_safe_default_protocol_versions()
            .map_err(|e| PortError::other(e.to_string()))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        let tcp = match socket_address(&host, port)? {
            Some(socket) => TcpStream::connect(socket).await,
            None => TcpStream::connect((host.as_str(), port)).await,
        }
        .map_err(|e| PortError::unavailable(e.to_string()))?;
        let name = ServerName::try_from(without_scope(&host))
            .map_err(|e| PortError::other(e.to_string()))?;
        let tls = tokio_rustls::TlsConnector::from(Arc::new(config))
            .connect(name, tcp)
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?;

        // Trust on first use: keep the key that this connection showed.
        if pin.is_none() {
            let seen = tls
                .get_ref()
                .1
                .peer_certificates()
                .and_then(|chain| chain.first())
                .and_then(|certificate| certificate_fingerprint(certificate).ok());
            let mut kept = lock(&self.pin);
            if kept.is_none() {
                *kept = seen;
            }
        }

        let (socket, _): (Socket, _) = tokio_tungstenite::client_async(without_scope(address), tls)
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?;
        let (write, mut read) = socket.split();
        let (frames, incoming) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Some(Ok(message)) = read.next().await {
                let frame = match message {
                    WireMessage::Text(text) => Frame::Text(text.as_str().to_owned()),
                    WireMessage::Binary(bytes) => Frame::Binary(bytes.to_vec()),
                    WireMessage::Close(_) => break,
                    _ => continue,
                };
                if frames.send(frame).is_err() {
                    break;
                }
            }
        });
        Ok(Box::new(PinnedConnection {
            write: tokio::sync::Mutex::new(write),
            incoming: Mutex::new(Some(incoming)),
        }))
    }
}

struct PinnedConnection {
    write: tokio::sync::Mutex<SplitSink<Socket, WireMessage>>,
    incoming: Mutex<Option<mpsc::UnboundedReceiver<Frame>>>,
}

#[async_trait::async_trait]
impl Connection for PinnedConnection {
    async fn send(&self, frame: Frame) -> Result<(), PortError> {
        let message = match frame {
            Frame::Text(text) => WireMessage::text(text),
            Frame::Binary(bytes) => WireMessage::binary(bytes),
        };
        self.write
            .lock()
            .await
            .send(message)
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))
    }

    fn incoming(&self) -> Stream<'static, Frame> {
        let receiver = lock(&self.incoming).take().expect("incoming is taken once");
        boxed(futures::stream::unfold(
            receiver,
            |mut receiver| async move { receiver.recv().await.map(|frame| (frame, receiver)) },
        ))
    }

    async fn close(&self) {
        let _ = self.write.lock().await.close().await;
    }
}

#[cfg(test)]
mod tests {
    use rcgen::{KeyPair, PublicKeyData};
    use rustls::pki_types::PrivateKeyDer;
    use tokio::net::TcpListener;

    use super::*;

    /// A TLS WebSocket server that answers one text frame with "echo: <text>".
    /// Gives its port and the fingerprint of its key.
    async fn echo_server() -> (u16, String) {
        let key = KeyPair::generate().unwrap();
        let certificate = rcgen::CertificateParams::new(vec!["not-the-name".into()])
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let expected = fingerprint(&key.subject_public_key_info());
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![certificate.der().clone()],
            PrivateKeyDer::try_from(key.serialize_der()).unwrap(),
        )
        .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let Ok((tcp, _)) = listener.accept().await else {
                    return;
                };
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let Ok(tls) = acceptor.accept(tcp).await else {
                        return;
                    };
                    let Ok(mut socket) = tokio_tungstenite::accept_async(tls).await else {
                        return;
                    };
                    while let Some(Ok(WireMessage::Text(text))) = socket.next().await {
                        let _ = socket
                            .send(WireMessage::text(format!("echo: {}", text.as_str())))
                            .await;
                    }
                });
            }
        });
        (port, expected)
    }

    async fn echo(network: &PinnedNetwork, port: u16) -> Result<String, PortError> {
        let connection = network
            .connect(&format!("wss://127.0.0.1:{port}/connection"))
            .await?;
        let mut incoming = connection.incoming();
        connection.send(Frame::Text("hi".into())).await?;
        match incoming.next().await {
            Some(Frame::Text(text)) => Ok(text),
            other => panic!("expected text, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn the_right_pin_connects_whatever_the_name_or_authority() {
        let (port, expected) = echo_server().await;
        let network = PinnedNetwork::new(Some(expected.clone()));
        assert_eq!(echo(&network, port).await.unwrap(), "echo: hi");
        assert_eq!(network.pinned(), Some(expected));
    }

    #[tokio::test]
    async fn a_wrong_pin_is_refused() {
        let (port, _) = echo_server().await;
        let network = PinnedNetwork::new(Some("0".repeat(64)));
        assert!(echo(&network, port).await.is_err());
    }

    #[tokio::test]
    async fn without_a_pin_the_first_key_is_kept_and_then_enforced() {
        let (port, expected) = echo_server().await;
        let network = PinnedNetwork::new(None);
        assert_eq!(network.pinned(), None);
        assert_eq!(echo(&network, port).await.unwrap(), "echo: hi");
        assert_eq!(network.pinned(), Some(expected));

        // Another server has another key: the kept pin refuses it.
        let (other_port, _) = echo_server().await;
        assert!(echo(&network, other_port).await.is_err());
    }

    #[test]
    fn the_address_gives_host_and_port() {
        let parse = |a| host_and_port(a).unwrap();
        assert_eq!(
            parse("wss://example.org/connection"),
            ("example.org".into(), 443)
        );
        assert_eq!(
            parse("wss://10.0.0.2:8443/connection"),
            ("10.0.0.2".into(), 8443)
        );
        assert!(host_and_port("ws://example.org/connection").is_err());
    }

    #[test]
    fn a_link_local_address_keeps_its_interface_for_the_dial_only() {
        let address = "wss://[fe80::1%2]:8443/connection";
        let (host, port) = host_and_port(address).unwrap();
        assert_eq!(host, "fe80::1%2");
        let Some(std::net::SocketAddr::V6(socket)) = socket_address(&host, port).unwrap() else {
            panic!("expected an IPv6 socket address");
        };
        assert_eq!(socket.scope_id(), 2);
        assert_eq!(without_scope(&host), "fe80::1");
        assert_eq!(without_scope(address), "wss://[fe80::1]:8443/connection");
    }

    #[test]
    fn a_plain_address_is_unchanged() {
        for address in [
            "wss://10.0.0.2:8443/connection",
            "wss://example.org/connection",
        ] {
            assert_eq!(without_scope(address), address);
        }
        assert_eq!(socket_address("10.0.0.2", 8443).unwrap(), None);
    }
}
