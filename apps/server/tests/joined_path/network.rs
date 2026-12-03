//! A test-local `Network`: the TLS WebSocket to the server, trusting only the
//! server's certificate authority.

use std::sync::{Arc, Mutex};

use futures::stream::SplitSink;
use futures::{SinkExt, StreamExt};
use heem_core::ports::network::{Connection, Frame, Network};
use heem_core::ports::{PortError, Stream, boxed};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message as WireMessage;

type Socket = WebSocketStream<TlsStream<TcpStream>>;

/// Connects to the test server on `127.0.0.1`. The address is the `wss` URL.
pub struct TlsNetwork {
    pub ca_pem: String,
    pub port: u16,
}

#[async_trait::async_trait]
impl Network for TlsNetwork {
    async fn connect(&self, address: &str) -> Result<Box<dyn Connection>, PortError> {
        let mut roots = rustls::RootCertStore::empty();
        roots
            .add(CertificateDer::from_pem_slice(self.ca_pem.as_bytes()).expect("a certificate"))
            .expect("the authority is accepted");
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("protocol versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
        let tcp = TcpStream::connect(("127.0.0.1", self.port))
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?;
        let tls = tokio_rustls::TlsConnector::from(Arc::new(config))
            .connect(ServerName::try_from("localhost").unwrap(), tcp)
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?;
        let (socket, _): (Socket, _) = tokio_tungstenite::client_async(address, tls)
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
        Ok(Box::new(TlsConnection {
            write: tokio::sync::Mutex::new(write),
            incoming: Mutex::new(Some(incoming)),
        }))
    }
}

struct TlsConnection {
    write: tokio::sync::Mutex<SplitSink<Socket, WireMessage>>,
    incoming: Mutex<Option<mpsc::UnboundedReceiver<Frame>>>,
}

#[async_trait::async_trait]
impl Connection for TlsConnection {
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
        let receiver = self
            .incoming
            .lock()
            .unwrap()
            .take()
            .expect("incoming is taken once");
        boxed(futures::stream::unfold(
            receiver,
            |mut receiver| async move { receiver.recv().await.map(|frame| (frame, receiver)) },
        ))
    }

    async fn close(&self) {
        let _ = self.write.lock().await.close().await;
    }
}
