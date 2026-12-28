//! The native `Network`: a TLS WebSocket that trusts one key.
//!
//! A native app does not trust certificate authorities or names. It checks
//! that the SHA-256 of the server certificate's public key (the DER
//! `SubjectPublicKeyInfo`, as lowercase hex) is the fingerprint it pins. With
//! no pin, it trusts the key of the first connection and keeps it (trust on
//! first use). The handshake signatures are still verified.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};
use std::time::Duration;

use futures::stream::{FuturesUnordered, SplitSink};
use futures::{SinkExt, StreamExt};
use heem_core::ports::network::{Connection, Frame, Network};
use heem_core::ports::{PortError, Stream, boxed};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::time::Instant;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message as WireMessage;

type Socket = WebSocketStream<Listened<TlsStream<TcpStream>>>;

/// A stream that notes in the keep-alive that bytes came in. A large message counts
/// as heard while it still arrives, and not only when it is whole.
struct Listened<S> {
    stream: S,
    keep_alive: Arc<Mutex<KeepAlive>>,
}

impl<S: AsyncRead + Unpin> AsyncRead for Listened<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buffer.filled().len();
        let read = Pin::new(&mut self.stream).poll_read(context, buffer);
        if buffer.filled().len() > before {
            lock(&self.keep_alive).hear(Instant::now());
        }
        read
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Listened<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(context, bytes)
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(context)
    }
}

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

/// What the verifier answers to a key that is not the pinned one.
const OTHER_KEY: rustls::Error =
    rustls::Error::InvalidCertificate(rustls::CertificateError::ApplicationVerificationFailure);

/// Why a TLS handshake failed, on a connection that something had accepted.
fn handshake_error(error: &std::io::Error) -> PortError {
    let cause = error
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<rustls::Error>());
    if cause == Some(&OTHER_KEY) {
        PortError::refused("the server's key is not the pinned key")
    } else {
        PortError::not_found(format!("not a Heem server: {error}"))
    }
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
            Some(pin) if !pin.eq_ignore_ascii_case(&seen) => Err(OTHER_KEY),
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
    timing: Timing,
}

/// How long a dial may take and how a dead connection is found.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// A WebSocket ping is sent this often.
    pub ping_every: Duration,
    /// A connection is lost when nothing (a pong too) was heard for this long
    /// after a ping was attempted.
    pub lost_after: Duration,
    /// The dial, the TLS handshake and the WebSocket handshake together.
    pub dial_within: Duration,
    /// One write to the socket (a frame, a ping or the close) may take this long.
    /// A write that takes longer ends the connection. A large message gets more, by
    /// its size.
    pub write_within: Duration,
    /// How many bytes a second the slowest line that is still used takes. A large
    /// message may take as long as that needs, on top of the other limits.
    pub slowest_line: u32,
}

/// A message of at most this many bytes gets no extra time.
const SMALL_MESSAGE: usize = 64 * 1024;

impl Timing {
    /// The extra time for a message of this many bytes.
    fn extra_for(&self, bytes: usize) -> Duration {
        if bytes <= SMALL_MESSAGE {
            return Duration::ZERO;
        }
        Duration::from_secs_f64(bytes as f64 / f64::from(self.slowest_line.max(1)))
    }
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            ping_every: Duration::from_secs(15),
            lost_after: Duration::from_secs(30),
            dial_within: Duration::from_secs(10),
            write_within: Duration::from_secs(10),
            slowest_line: 16 * 1024,
        }
    }
}

/// What was heard from the peer and when a ping was last attempted, as timestamps: a
/// pong that comes at once after the ping can never be lost to a race.
struct KeepAlive {
    heard: Instant,
    /// The first ping attempt that the peer has not answered since.
    unanswered_ping: Option<Instant>,
    /// Until when the large messages that were sent may still be on their way. What
    /// is sent after them, a ping too, waits behind them.
    uploading_until: Option<Instant>,
    /// The number of the last ping. A pong brings the number of its ping back.
    last_ping: u64,
    /// The first ping after the last large message: its pong says that the message
    /// has arrived.
    ping_after_upload: u64,
}

impl KeepAlive {
    fn new(now: Instant) -> Self {
        Self {
            heard: now,
            unanswered_ping: None,
            uploading_until: None,
            last_ping: 0,
            ping_after_upload: 0,
        }
    }

    /// A message that gets this much extra time is sent now. Gives until when it may
    /// be on its way, behind the ones before it. Hold the lock until the message is
    /// in the queue, so that no ping slips in between.
    fn send(&mut self, now: Instant, extra: Duration) -> Instant {
        let free = self.uploading_until.map_or(now, |until| until.max(now));
        if !extra.is_zero() {
            self.uploading_until = Some(free + extra);
            self.ping_after_upload = self.last_ping + 1;
        }
        free + extra
    }

    /// The peer answered the ping that carried this. When that ping went out after
    /// the large messages, they have arrived, and the extra time ends.
    fn hear_pong(&mut self, payload: &[u8]) {
        let number = payload.try_into().map(u64::from_be_bytes);
        if number.is_ok_and(|number| number >= self.ping_after_upload) {
            self.uploading_until = None;
        }
    }

    /// Anything from the peer: a pong too, and a part of a message.
    fn hear(&mut self, now: Instant) {
        self.heard = now;
    }

    /// Called before the ping is written. Gives the ping, with its number. Hold the
    /// lock until it is in the queue.
    fn attempt_ping(&mut self, now: Instant) -> WireMessage {
        if self.unanswered().is_none() {
            self.unanswered_ping = Some(now);
        }
        self.last_ping += 1;
        WireMessage::Ping(self.last_ping.to_be_bytes().to_vec().into())
    }

    /// The ping attempt that nothing was heard after.
    fn unanswered(&self) -> Option<Instant> {
        self.unanswered_ping.filter(|ping| *ping > self.heard)
    }

    /// When the connection is lost if nothing is heard before: `lost_after` after the
    /// first unanswered ping attempt, or after the large messages before it. `None`
    /// when no ping waits for an answer.
    fn lost_at(&self, lost_after: Duration) -> Option<Instant> {
        self.unanswered().map(|ping| {
            let written = self.uploading_until.map_or(ping, |until| until.max(ping));
            written + lost_after
        })
    }
}

/// A job for the task that owns the socket's write half.
enum Write {
    /// A message. `done` hears how the write ended; a ping has none.
    Message {
        message: WireMessage,
        done: Option<oneshot::Sender<Result<(), PortError>>>,
    },
    /// The close handshake, the last write.
    Close { done: oneshot::Sender<()> },
}

/// The one task that writes to the socket. Every write has a deadline. A write that
/// fails or takes too long ends the task and signals `failed`, so the reader ends the
/// connection. The end of the task closes the queue, so later sends fail at once.
async fn write_loop(
    mut sink: SplitSink<Socket, WireMessage>,
    mut jobs: mpsc::UnboundedReceiver<Write>,
    timing: Timing,
    failed: Arc<Notify>,
    reader_ended: Arc<Notify>,
) {
    loop {
        let job = tokio::select! {
            biased;
            job = jobs.recv() => job,
            () = reader_ended.notified() => None,
        };
        let Some(job) = job else { break };
        match job {
            Write::Message { message, done } => {
                // The sender gave up (its wait ended): do not write the message late.
                if done.as_ref().is_some_and(oneshot::Sender::is_closed) {
                    continue;
                }
                let within = timing.write_within + timing.extra_for(message.len());
                let result = match tokio::time::timeout(within, sink.send(message)).await {
                    Ok(Ok(())) => Ok(()),
                    Ok(Err(error)) => Err(PortError::unavailable(error.to_string())),
                    Err(_) => Err(PortError::unavailable("a write took too long")),
                };
                let broken = result.is_err();
                if let Some(done) = done {
                    let _ = done.send(result);
                }
                if broken {
                    failed.notify_one();
                    break;
                }
            }
            Write::Close { done } => {
                let _ = tokio::time::timeout(timing.write_within, sink.close()).await;
                let _ = done.send(());
                break;
            }
        }
    }
    jobs.close();
}

impl PinnedNetwork {
    /// A network that trusts the key with this fingerprint (lowercase hex of the
    /// SHA-256 of its DER public key info). `None`: trust the key of the first
    /// connection and keep it.
    pub fn new(pinned: Option<String>) -> Self {
        Self {
            pin: Mutex::new(pinned),
            provider: Arc::new(rustls::crypto::ring::default_provider()),
            timing: Timing::default(),
        }
    }

    /// Other ping, lost-connection and dial times than the defaults.
    pub fn with_timing(mut self, timing: Timing) -> Self {
        self.timing = timing;
        self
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
        self.dial_in_time(address)
            .await
            .map(|connection| Box::new(connection) as Box<dyn Connection>)
    }
}

/// Asks an open connection itself whether the server still answers on it.
#[derive(Clone)]
pub struct Pulse {
    jobs: mpsc::UnboundedSender<Write>,
    keep_alive: Arc<Mutex<KeepAlive>>,
    heard: Arc<Notify>,
}

impl Pulse {
    /// Send a ping on the connection, and say whether anything is heard on it
    /// from now until this long after the ping was written. A slow upload may
    /// hold the ping up: that write has its own limit. False at once when the
    /// connection has ended.
    pub async fn beats(&self, within: Duration) -> bool {
        let asked = Instant::now();
        let (done, written) = oneshot::channel();
        let queued = {
            let mut keep_alive = lock(&self.keep_alive);
            self.jobs.send(Write::Message {
                message: keep_alive.attempt_ping(asked),
                done: Some(done),
            })
        };
        if queued.is_err() {
            return false;
        }
        let answer = async {
            loop {
                // Made before the look, so what is heard in between counts.
                let heard = self.heard.notified();
                if lock(&self.keep_alive).heard >= asked {
                    return;
                }
                heard.await;
            }
        };
        let silence = async {
            if matches!(written.await, Ok(Ok(()))) {
                tokio::time::sleep(within).await;
            }
        };
        tokio::select! {
            biased;
            () = answer => true,
            () = silence => false,
            () = self.jobs.closed() => false,
        }
    }
}

/// The first of these attempts that succeeds, with its place in the list. Each
/// gets `head_start` before the next one starts next to it, and the next one
/// starts at once when all that were started have failed. The others are
/// dropped. When all fail, the error is that of the first in the list.
async fn first_of<T>(
    attempts: Vec<impl Future<Output = Result<T, PortError>>>,
    head_start: Duration,
) -> Result<(usize, T), PortError> {
    let mut waiting = attempts.into_iter().enumerate();
    let mut started = FuturesUnordered::new();
    let mut first_error: Option<(usize, PortError)> = None;
    loop {
        if let Some((index, attempt)) = waiting.next() {
            started.push(async move { (index, attempt.await) });
        }
        let more = waiting.len() > 0;
        let next_start = tokio::time::sleep(head_start);
        tokio::pin!(next_start);
        loop {
            tokio::select! {
                ended = started.next() => match ended {
                    Some((index, Ok(made))) => return Ok((index, made)),
                    Some((index, Err(error))) => {
                        if first_error.as_ref().is_none_or(|(first, _)| index < *first) {
                            first_error = Some((index, error));
                        }
                        if more && started.is_empty() {
                            break;
                        }
                    }
                    None => {
                        return Err(first_error.map_or_else(
                            || PortError::unavailable("no address to connect to"),
                            |(_, error)| error,
                        ));
                    }
                },
                () = &mut next_start, if more => break,
            }
        }
    }
}

/// How long one address of a name is tried alone. A name may still give an old
/// address of the server next to the new one.
const NAME_HEAD_START: Duration = Duration::from_millis(250);

/// The most addresses of one name that are tried.
const MOST_OF_A_NAME: usize = 8;

/// The device's own address towards `server`, as the system would choose it
/// now. None when there is no way there. Nothing is sent: connecting a UDP
/// socket only looks the way up.
pub fn own_address_towards(server: SocketAddr) -> Option<IpAddr> {
    let any: IpAddr = match server {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let socket = std::net::UdpSocket::bind((any, 0)).ok()?;
    socket.connect(server).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

/// The connection that [`PinnedNetwork::connect_first`] made.
pub struct Arrived {
    /// Which of the addresses it is, by its place in the list.
    pub index: usize,
    /// The server's end of the connection, when the system tells it.
    pub server: Option<SocketAddr>,
    pub pulse: Pulse,
    pub connection: Box<dyn Connection>,
}

impl PinnedNetwork {
    /// Connect to the first of these addresses (`wss` URLs, in the order to
    /// prefer them) that answers with the pinned key. Each address gets
    /// `head_start` before the next one is tried next to it, and the next one
    /// starts at once when all that were tried have failed. The connections that
    /// come too late are dropped, and nothing was sent on them.
    ///
    /// Without a pin only the first address is tried: the key of the first
    /// connection is trusted then, and that may be only the one that was asked for.
    ///
    /// When all fail, the error is that of the first address.
    pub async fn connect_first(
        &self,
        addresses: &[String],
        head_start: Duration,
    ) -> Result<Arrived, PortError> {
        let addresses = match self.pinned() {
            Some(_) => addresses,
            None => &addresses[..addresses.len().min(1)],
        };
        let dials = addresses
            .iter()
            .map(|address| self.dial_in_time(address))
            .collect();
        let (index, connection) = first_of(dials, head_start).await?;
        Ok(Arrived {
            index,
            server: connection.server,
            pulse: connection.pulse.clone(),
            connection: Box::new(connection),
        })
    }

    /// Whether the server with the pinned key answers at this address (a `wss`
    /// URL) within this time. It ends after the TLS handshake: nothing is sent,
    /// and the server does not see a device. Without a pin it is never so.
    pub async fn answers(&self, address: &str, within: Duration) -> bool {
        let Some(pin) = self.pinned() else {
            return false;
        };
        matches!(
            tokio::time::timeout(within, self.secure(address, Some(pin))).await,
            Ok(Ok(_))
        )
    }

    async fn dial_in_time(&self, address: &str) -> Result<PinnedConnection, PortError> {
        tokio::time::timeout(self.timing.dial_within, self.dial(address))
            .await
            .unwrap_or_else(|_| Err(PortError::unavailable("the dial took too long")))
    }

    /// The dial and the TLS handshake, which checks the key. A name may give
    /// more than one address: each is tried up to and including the key.
    async fn secure(
        &self,
        address: &str,
        pin: Option<String>,
    ) -> Result<TlsStream<TcpStream>, PortError> {
        let (host, port) = host_and_port(address)?;
        let name = ServerName::try_from(without_scope(&host))
            .map_err(|e| PortError::other(e.to_string()))?;
        let servers: Vec<SocketAddr> = match socket_address(&host, port)? {
            Some(server) => vec![server],
            None => tokio::net::lookup_host((host.as_str(), port))
                .await
                .map_err(|e| PortError::unavailable(e.to_string()))?
                .take(MOST_OF_A_NAME)
                .collect(),
        };
        self.secure_one_of(&servers, name, pin).await
    }

    /// The first of these addresses that answers with the key.
    async fn secure_one_of(
        &self,
        servers: &[SocketAddr],
        name: ServerName<'static>,
        pin: Option<String>,
    ) -> Result<TlsStream<TcpStream>, PortError> {
        let verifier = PinVerifier {
            pin,
            algorithms: self.provider.signature_verification_algorithms,
        };
        let config = rustls::ClientConfig::builder_with_provider(Arc::clone(&self.provider))
            .with_safe_default_protocol_versions()
            .map_err(|e| PortError::other(e.to_string()))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
        let attempts = servers
            .iter()
            .map(|server| {
                let (connector, name) = (connector.clone(), name.clone());
                async move {
                    let tcp = TcpStream::connect(server)
                        .await
                        .map_err(|e| PortError::unavailable(e.to_string()))?;
                    connector
                        .connect(name, tcp)
                        .await
                        .map_err(|e| handshake_error(&e))
                }
            })
            .collect();
        let (_, tls) = first_of(attempts, NAME_HEAD_START).await?;
        Ok(tls)
    }

    /// The dial, the TLS handshake and the WebSocket handshake.
    async fn dial(&self, address: &str) -> Result<PinnedConnection, PortError> {
        let pin = self.pinned();
        let tls = self.secure(address, pin.clone()).await?;
        let server = tls.get_ref().0.peer_addr().ok();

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

        let keep_alive = Arc::new(Mutex::new(KeepAlive::new(Instant::now())));
        let listened = Listened {
            stream: tls,
            keep_alive: Arc::clone(&keep_alive),
        };
        let handshake = tokio_tungstenite::client_async(without_scope(address), listened);
        let (socket, _): (Socket, _) = handshake
            .await
            .map_err(|e| PortError::not_found(format!("not a Heem server: {e}")))?;
        let (write, mut read) = socket.split();
        let stop = Arc::new(Notify::new());
        let reader_ended = Arc::new(Notify::new());
        let (jobs, queue) = mpsc::unbounded_channel();
        tokio::spawn(write_loop(
            write,
            queue,
            self.timing,
            Arc::clone(&stop),
            Arc::clone(&reader_ended),
        ));
        let (frames, incoming) = mpsc::unbounded_channel();
        let timing = self.timing;
        let stopped = Arc::clone(&stop);
        let heard = Arc::new(Notify::new());
        let pulse = Pulse {
            jobs: jobs.clone(),
            keep_alive: Arc::clone(&keep_alive),
            heard: Arc::clone(&heard),
        };

        // The pinger only queues a ping, after it noted the attempt: it never waits
        // for the socket, and the write deadline covers a stalled sink.
        let pinger = tokio::spawn({
            let jobs = jobs.clone();
            let keep_alive = Arc::clone(&keep_alive);
            async move {
                let mut pings =
                    tokio::time::interval_at(Instant::now() + timing.ping_every, timing.ping_every);
                pings.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    pings.tick().await;
                    let mut keep_alive = lock(&keep_alive);
                    let ping = Write::Message {
                        message: keep_alive.attempt_ping(Instant::now()),
                        done: None,
                    };
                    if jobs.send(ping).is_err() {
                        return;
                    }
                }
            }
        });

        // Ends (and so ends the incoming stream) when the peer closes, when the
        // connection is closed, when the writer failed, or when nothing was heard
        // for `lost_after` since a ping attempt. Any bytes, a pong too, count as heard.
        tokio::spawn(async move {
            loop {
                let deadline = lock(&keep_alive)
                    .lost_at(timing.lost_after)
                    .unwrap_or_else(|| Instant::now() + timing.ping_every);
                tokio::select! {
                    message = read.next() => {
                        let Some(Ok(message)) = message else { break };
                        lock(&keep_alive).hear(Instant::now());
                        heard.notify_waiters();
                        let frame = match message {
                            WireMessage::Text(text) => Frame::Text(text.as_str().to_owned()),
                            WireMessage::Binary(bytes) => Frame::Binary(bytes.to_vec()),
                            WireMessage::Close(_) => break,
                            WireMessage::Pong(payload) => {
                                lock(&keep_alive).hear_pong(&payload);
                                continue;
                            }
                            _ => continue,
                        };
                        if frames.send(frame).is_err() {
                            break;
                        }
                    }
                    () = tokio::time::sleep_until(deadline) => {
                        let lost = lock(&keep_alive)
                            .lost_at(timing.lost_after)
                            .is_some_and(|at| Instant::now() >= at);
                        if lost {
                            break;
                        }
                    }
                    () = stopped.notified() => break,
                }
            }
            pinger.abort();
            // Ends the writer, which closes the socket.
            reader_ended.notify_one();
        });
        Ok(PinnedConnection {
            jobs,
            stop,
            timing,
            incoming: Mutex::new(Some(incoming)),
            server,
            pulse,
        })
    }
}

struct PinnedConnection {
    server: Option<SocketAddr>,
    pulse: Pulse,
    jobs: mpsc::UnboundedSender<Write>,
    stop: Arc<Notify>,
    timing: Timing,
    incoming: Mutex<Option<mpsc::UnboundedReceiver<Frame>>>,
}

#[async_trait::async_trait]
impl Connection for PinnedConnection {
    /// Queues the frame for the writer and waits for it to be written. Never waits
    /// longer than the write deadline, counted from when the large messages before it
    /// must have gone: a send that waits that long (the writer is stuck or far behind)
    /// ends the connection. Once the writer has ended, a send fails at once.
    async fn send(&self, frame: Frame) -> Result<(), PortError> {
        let message = match frame {
            Frame::Text(text) => WireMessage::text(text),
            Frame::Binary(bytes) => WireMessage::binary(bytes),
        };
        let extra = self.timing.extra_for(message.len());
        let (done, written) = oneshot::channel();
        let closed = || PortError::unavailable("the connection is closed");
        let gone_by = {
            let mut keep_alive = lock(&self.pulse.keep_alive);
            let gone_by = keep_alive.send(Instant::now(), extra);
            self.jobs
                .send(Write::Message {
                    message,
                    done: Some(done),
                })
                .map_err(|_| closed())?;
            gone_by
        };
        match tokio::time::timeout_at(gone_by + self.timing.write_within, written).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(closed()),
            Err(_) => {
                self.stop.notify_one();
                Err(PortError::unavailable("a write took too long"))
            }
        }
    }

    fn incoming(&self) -> Stream<'static, Frame> {
        let receiver = lock(&self.incoming).take().expect("incoming is taken once");
        boxed(futures::stream::unfold(
            receiver,
            |mut receiver| async move { receiver.recv().await.map(|frame| (frame, receiver)) },
        ))
    }

    async fn close(&self) {
        // The close is queued first, so the writer sends it before it hears that the
        // reader ended. Then the incoming stream ends at once: a stalled write must
        // not hold it up.
        let (done, closed) = oneshot::channel();
        let queued = self.jobs.send(Write::Close { done }).is_ok();
        self.stop.notify_one();
        if queued {
            let _ = tokio::time::timeout(self.timing.write_within, closed).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::PortErrorKind;
    use rcgen::{KeyPair, PublicKeyData};
    use rustls::pki_types::PrivateKeyDer;
    use tokio::net::TcpListener;

    use super::*;

    /// A TLS WebSocket server that answers one text frame with "echo: <text>".
    /// Gives its port and the fingerprint of its key.
    async fn echo_server() -> (u16, String) {
        server(false).await
    }

    /// The same, or a `silent` one that accepts the connection and then never
    /// reads or writes again (so it never answers a ping).
    async fn server(silent: bool) -> (u16, String) {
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
                    if silent {
                        std::future::pending::<()>().await;
                    }
                    // Reading also answers pings with pongs.
                    while let Some(Ok(message)) = socket.next().await {
                        let WireMessage::Text(text) = message else {
                            continue;
                        };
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

    /// An address that accepts a connection and then says nothing, such as the
    /// page of a hotel's network.
    async fn silent_address() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let _held = listener.accept().await;
            std::future::pending::<()>().await;
        });
        format!("wss://127.0.0.1:{port}/connection")
    }

    fn url(port: u16) -> String {
        format!("wss://127.0.0.1:{port}/connection")
    }

    #[tokio::test]
    async fn the_next_address_is_tried_when_the_first_is_silent_or_a_stranger() {
        let head_start = Duration::from_millis(50);
        let (home, pin) = echo_server().await;
        let (stranger, _) = echo_server().await;
        let network = PinnedNetwork::new(Some(pin));

        let silent = [silent_address().await, url(home)];
        let arrived = network.connect_first(&silent, head_start).await.unwrap();
        assert_eq!(arrived.index, 1);
        assert_eq!(arrived.server.unwrap().port(), home);

        // A stranger's key is refused, also when the stranger is first.
        let strange = [url(stranger), url(home)];
        let arrived = network.connect_first(&strange, head_start).await.unwrap();
        assert_eq!(arrived.index, 1);
    }

    /// A name gives the server's old address, where a stranger is now, and the
    /// new one.
    #[tokio::test]
    async fn every_address_of_a_name_is_tried_up_to_the_key() {
        let (home, pin) = echo_server().await;
        let (stranger, _) = echo_server().await;
        let at = |port| SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let name = || ServerName::try_from("home.local").unwrap();
        let network = PinnedNetwork::new(Some(pin.clone()));
        let tls = network
            .secure_one_of(&[at(stranger), at(home)], name(), Some(pin.clone()))
            .await
            .unwrap();
        assert_eq!(tls.get_ref().0.peer_addr().unwrap(), at(home));
        let refused = network
            .secure_one_of(&[at(stranger)], name(), Some(pin))
            .await;
        assert_eq!(refused.err().unwrap().kind, PortErrorKind::Refused);
    }

    #[tokio::test]
    async fn the_pulse_tells_an_open_connection_from_a_silent_and_an_ended_one() {
        let (home, pin) = echo_server().await;
        let network = PinnedNetwork::new(Some(pin));
        let head_start = Duration::from_secs(1);
        let arrived = network
            .connect_first(&[url(home)], head_start)
            .await
            .unwrap();
        assert!(arrived.pulse.beats(Duration::from_secs(5)).await);
        arrived.connection.close().await;
        assert!(!arrived.pulse.beats(Duration::from_secs(5)).await);

        let (silent, pin) = server(true).await;
        let network = PinnedNetwork::new(Some(pin));
        let arrived = network
            .connect_first(&[url(silent)], head_start)
            .await
            .unwrap();
        assert!(!arrived.pulse.beats(Duration::from_millis(200)).await);
    }

    #[tokio::test]
    async fn the_pulse_waits_for_a_ping_that_a_slow_upload_holds_up() {
        let (jobs, mut queue) = mpsc::unbounded_channel();
        let pulse = Pulse {
            jobs,
            keep_alive: Arc::new(Mutex::new(KeepAlive::new(Instant::now()))),
            heard: Arc::new(Notify::new()),
        };
        // The writer gets to the ping long after the limit, and the server
        // answers it.
        let server = pulse.clone();
        tokio::spawn(async move {
            let Some(Write::Message { done, .. }) = queue.recv().await else {
                panic!("expected the ping");
            };
            tokio::time::sleep(Duration::from_millis(500)).await;
            let _ = done.expect("the pulse hears of the write").send(Ok(()));
            lock(&server.keep_alive).hear(Instant::now());
            server.heard.notify_waiters();
            std::future::pending::<()>().await;
        });
        assert!(pulse.beats(Duration::from_millis(200)).await);
    }

    #[tokio::test]
    async fn the_first_address_wins_when_all_answer() {
        let (home, pin) = echo_server().await;
        let network = PinnedNetwork::new(Some(pin));
        let both = [url(home), url(home)];
        let arrived = network.connect_first(&both, Duration::from_secs(5)).await;
        assert_eq!(arrived.unwrap().index, 0);
    }

    #[tokio::test]
    async fn when_all_fail_the_first_address_says_why() {
        let (stranger, _) = echo_server().await;
        let closed = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let nothing = closed.local_addr().unwrap().port();
        drop(closed);
        let network = PinnedNetwork::new(Some("0".repeat(64)));
        let failed = network
            .connect_first(&[url(stranger), url(nothing)], Duration::from_millis(50))
            .await;
        assert_eq!(failed.err().unwrap().kind, PortErrorKind::Refused);
        let failed = network
            .connect_first(&[url(nothing), url(stranger)], Duration::from_millis(50))
            .await;
        assert_eq!(failed.err().unwrap().kind, PortErrorKind::Unavailable);
    }

    #[tokio::test]
    async fn without_a_pin_only_the_first_address_is_tried() {
        let (home, _) = echo_server().await;
        let closed = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let nothing = closed.local_addr().unwrap().port();
        drop(closed);
        let network = PinnedNetwork::new(None);
        let addresses = [url(nothing), url(home)];
        let failed = network
            .connect_first(&addresses, Duration::from_millis(50))
            .await;
        assert!(failed.is_err());
        assert_eq!(network.pinned(), None);
    }

    #[tokio::test]
    async fn what_is_no_heem_server_is_told_apart() {
        // Answers with something that is not TLS, as a web server on port 80.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            use tokio::io::AsyncWriteExt;
            let (mut tcp, _) = listener.accept().await.unwrap();
            let _ = tcp.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").await;
            std::future::pending::<()>().await;
        });
        let network = PinnedNetwork::new(None);
        let failed = network.connect(&url(port)).await;
        assert_eq!(failed.err().unwrap().kind, PortErrorKind::NotFound);
        let failed = network.connect("wss://host:port/connection").await;
        assert_eq!(failed.err().unwrap().kind, PortErrorKind::Other);
    }

    #[tokio::test]
    async fn only_the_pinned_server_answers() {
        let (home, pin) = echo_server().await;
        let within = Duration::from_secs(5);
        let network = PinnedNetwork::new(Some(pin));
        assert!(network.answers(&url(home), within).await);
        let (stranger, _) = echo_server().await;
        assert!(!network.answers(&url(stranger), within).await);
        assert!(!PinnedNetwork::new(None).answers(&url(home), within).await);
    }

    #[test]
    fn the_own_address_towards_a_server_is_found_without_sending() {
        let server = "127.0.0.1:9".parse().unwrap();
        assert_eq!(
            own_address_towards(server),
            Some(IpAddr::V4(Ipv4Addr::LOCALHOST))
        );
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

    #[tokio::test]
    async fn a_silent_peer_ends_the_connection_but_an_answering_one_stays() {
        let timing = Timing {
            ping_every: Duration::from_millis(50),
            lost_after: Duration::from_millis(300),
            dial_within: Duration::from_secs(5),
            write_within: Duration::from_secs(5),
            ..Timing::default()
        };

        // Pings are answered by a server that reads: still open well past `lost_after`.
        let (port, expected) = echo_server().await;
        let network = PinnedNetwork::new(Some(expected)).with_timing(timing);
        let connection = network
            .connect(&format!("wss://127.0.0.1:{port}/connection"))
            .await
            .unwrap();
        let mut incoming = connection.incoming();
        let waited = tokio::time::timeout(Duration::from_millis(900), incoming.next()).await;
        assert!(waited.is_err(), "the connection must stay open");
        connection.send(Frame::Text("hi".into())).await.unwrap();
        assert_eq!(incoming.next().await, Some(Frame::Text("echo: hi".into())));

        // A server that never answers: the stream ends after `lost_after`.
        let (port, expected) = server(true).await;
        let network = PinnedNetwork::new(Some(expected)).with_timing(timing);
        let connection = network
            .connect(&format!("wss://127.0.0.1:{port}/connection"))
            .await
            .unwrap();
        let mut incoming = connection.incoming();
        let ended = tokio::time::timeout(Duration::from_secs(10), incoming.next()).await;
        assert_eq!(ended, Ok(None), "the silent connection must be lost");
    }

    #[tokio::test]
    async fn a_send_that_gave_up_before_the_writer_took_it_is_not_written() {
        let (port, expected) = echo_server().await;
        let network = PinnedNetwork::new(Some(expected));
        let connection = network
            .dial(&format!("wss://127.0.0.1:{port}/connection"))
            .await
            .unwrap();
        let mut incoming = connection.incoming();
        // A queued message whose sender already gave up.
        let (done, gave_up) = oneshot::channel();
        drop(gave_up);
        let _ = connection.jobs.send(Write::Message {
            message: WireMessage::text("ghost"),
            done: Some(done),
        });
        connection.send(Frame::Text("real".into())).await.unwrap();
        assert_eq!(
            incoming.next().await,
            Some(Frame::Text("echo: real".into()))
        );
        let more = tokio::time::timeout(Duration::from_millis(300), incoming.next()).await;
        assert!(more.is_err(), "the abandoned message was written: {more:?}");
    }

    #[tokio::test]
    async fn a_stalled_sink_ends_the_connection_within_the_write_deadline() {
        let write_within = Duration::from_millis(400);
        let timing = Timing {
            // Neither the ping nor the silence limit may be what ends it.
            ping_every: Duration::from_secs(600),
            lost_after: Duration::from_secs(600),
            dial_within: Duration::from_secs(5),
            write_within,
            // No extra time for the large messages below.
            slowest_line: u32::MAX,
        };
        // The peer accepts the connection and then never reads: its buffers fill.
        let (port, expected) = server(true).await;
        let network = PinnedNetwork::new(Some(expected)).with_timing(timing);
        let connection = network
            .connect(&format!("wss://127.0.0.1:{port}/connection"))
            .await
            .unwrap();
        let mut incoming = connection.incoming();

        let started = std::time::Instant::now();
        let mut failed_after = None;
        for _ in 0..4000 {
            let begun = std::time::Instant::now();
            if connection
                .send(Frame::Binary(vec![0; 256 * 1024]))
                .await
                .is_err()
            {
                failed_after = Some(begun.elapsed());
                break;
            }
        }
        let failed_after = failed_after.expect("a send must fail once the buffers are full");
        assert!(
            failed_after < write_within + Duration::from_secs(2),
            "the failing send waited {failed_after:?}"
        );
        let ended =
            tokio::time::timeout(write_within + Duration::from_secs(2), incoming.next()).await;
        assert_eq!(ended, Ok(None), "the connection must end");
        assert!(started.elapsed() < Duration::from_secs(60));

        // Once the writer ended, a send fails at once.
        let at_once = tokio::time::timeout(
            Duration::from_millis(100),
            connection.send(Frame::Text("late".into())),
        )
        .await;
        assert!(matches!(at_once, Ok(Err(_))), "{at_once:?}");
        tokio::time::timeout(Duration::from_millis(500), connection.close())
            .await
            .expect("close must not wait");
    }

    #[tokio::test]
    async fn a_healthy_idle_peer_stays_connected_over_three_silence_limits() {
        let timing = Timing {
            ping_every: Duration::from_millis(40),
            lost_after: Duration::from_millis(200),
            dial_within: Duration::from_secs(5),
            write_within: Duration::from_secs(5),
            ..Timing::default()
        };
        let (port, expected) = echo_server().await;
        let network = PinnedNetwork::new(Some(expected)).with_timing(timing);
        let connection = network
            .connect(&format!("wss://127.0.0.1:{port}/connection"))
            .await
            .unwrap();
        let mut incoming = connection.incoming();
        let waited = tokio::time::timeout(Duration::from_millis(700), incoming.next()).await;
        assert!(waited.is_err(), "the connection must stay open");
        connection.send(Frame::Text("hi".into())).await.unwrap();
        assert_eq!(incoming.next().await, Some(Frame::Text("echo: hi".into())));
    }

    #[test]
    fn a_pong_right_after_the_ping_attempt_always_counts() {
        let limit = Duration::from_secs(30);
        let start = Instant::now();
        let mut alive = KeepAlive::new(start);
        assert_eq!(alive.lost_at(limit), None);

        // The ping is noted before it is written; the pong follows at once.
        let ping = start + Duration::from_secs(15);
        alive.attempt_ping(ping);
        assert_eq!(alive.lost_at(limit), Some(ping + limit));
        alive.hear(ping + Duration::from_micros(1));
        assert_eq!(alive.lost_at(limit), None);

        // The next unanswered ping counts from its own attempt.
        let later = ping + Duration::from_secs(15);
        alive.attempt_ping(later);
        alive.attempt_ping(later + Duration::from_secs(15));
        assert_eq!(alive.lost_at(limit), Some(later + limit));
    }

    #[test]
    fn a_large_message_gets_time_by_its_size_and_so_does_what_waits_behind_it() {
        let timing = Timing::default();
        let limit = timing.lost_after;
        let start = Instant::now();
        let mut alive = KeepAlive::new(start);
        // Speech and other small messages keep the short limit.
        assert!(timing.extra_for(SMALL_MESSAGE).is_zero());
        assert_eq!(alive.send(start, Duration::ZERO), start);

        // A report with four pictures over a line of 16 KB a second.
        let extra = timing.extra_for(2_700_000);
        assert!(extra > Duration::from_secs(160) && extra < Duration::from_secs(170));
        assert_eq!(alive.send(start, extra), start + extra);
        // The pong comes only after the report, and so does the next message.
        alive.attempt_ping(start + timing.ping_every);
        assert_eq!(alive.lost_at(limit), Some(start + extra + limit));
        let next = start + Duration::from_secs(20);
        assert_eq!(alive.send(next, Duration::ZERO), start + extra);
        // Afterwards the short limit holds again.
        let after = start + extra + Duration::from_secs(60);
        alive.hear(after);
        alive.attempt_ping(after + timing.ping_every);
        let lost = after + timing.ping_every + limit;
        assert_eq!(alive.lost_at(limit), Some(lost));
        assert_eq!(alive.send(after, Duration::ZERO), after);
    }

    #[test]
    fn the_extra_time_ends_with_the_pong_of_a_ping_after_the_upload() {
        let limit = Duration::from_secs(30);
        let start = Instant::now();
        let second = |count| start + Duration::from_secs(count);
        let mut alive = KeepAlive::new(start);
        let payload = |ping: WireMessage| ping.into_data().to_vec();
        let before = payload(alive.attempt_ping(second(1)));
        alive.send(second(2), Duration::from_secs(160));
        let after = payload(alive.attempt_ping(second(3)));

        // The answer to the earlier ping says nothing of the upload.
        alive.hear(second(4));
        alive.hear_pong(&before);
        alive.attempt_ping(second(5));
        assert_eq!(alive.lost_at(limit), Some(second(162) + limit));

        // This one says that it arrived: a connection that dies now is seen soon.
        alive.hear(second(6));
        alive.hear_pong(&after);
        alive.attempt_ping(second(7));
        assert_eq!(alive.lost_at(limit), Some(second(7) + limit));
        assert_eq!(alive.send(second(8), Duration::ZERO), second(8));
    }

    #[tokio::test]
    async fn a_part_of_a_message_counts_as_heard() {
        let start = Instant::now();
        let keep_alive = Arc::new(Mutex::new(KeepAlive::new(start)));
        let (near, mut far) = tokio::io::duplex(64);
        let mut listened = Listened {
            stream: near,
            keep_alive: Arc::clone(&keep_alive),
        };
        tokio::time::sleep(Duration::from_millis(5)).await;
        lock(&keep_alive).attempt_ping(Instant::now());
        tokio::time::sleep(Duration::from_millis(5)).await;
        assert!(lock(&keep_alive).unanswered().is_some());
        tokio::io::AsyncWriteExt::write_all(&mut far, b"part")
            .await
            .unwrap();
        let mut part = [0; 4];
        tokio::io::AsyncReadExt::read_exact(&mut listened, &mut part)
            .await
            .unwrap();
        assert!(lock(&keep_alive).unanswered().is_none());
    }

    #[tokio::test]
    async fn a_dial_that_never_finishes_is_given_up() {
        // Accepts the TCP connection, then never answers the TLS handshake.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let _held = listener.accept().await;
            std::future::pending::<()>().await;
        });
        let network = PinnedNetwork::new(None).with_timing(Timing {
            dial_within: Duration::from_millis(200),
            ..Timing::default()
        });
        let result = network
            .connect(&format!("wss://127.0.0.1:{port}/connection"))
            .await;
        assert!(result.is_err());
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
