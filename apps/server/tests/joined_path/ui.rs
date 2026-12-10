//! A stand-in for a UI: it sends JSON text through a `Bridge` over a
//! `RelayCore`, and reads what comes back.

use std::sync::Arc;
use std::time::Duration;

use heem_bridge::Bridge;
use heem_bridge::relay::RelayCore;
use heem_core::ports::network::Network;
use heem_core::ports::storage::{LastPageStore, SignInStore};
use heem_protocol::{Envelope, Message};
use serde_json::{Value, json};
use tokio::sync::mpsc;

/// How long the UI waits for a message before it gives up.
const WAIT: Duration = Duration::from_secs(10);

pub struct Ui {
    bridge: Bridge,
    received: mpsc::UnboundedReceiver<Envelope>,
    next_id: u32,
}

impl Ui {
    /// A UI whose core connects to `address` over `network`.
    pub fn start(network: Arc<dyn Network>, address: &str) -> Self {
        Self::with_relay(RelayCore::new(network, address))
    }

    /// Like `start`, with the sign-in and the page location kept in these
    /// stores, as the browser keeps them in the tab's temporary storage.
    pub fn start_with_stores(
        network: Arc<dyn Network>,
        address: &str,
        sign_in: Arc<dyn SignInStore>,
        last_page: Arc<dyn LastPageStore>,
    ) -> Self {
        Self::with_relay(RelayCore::new(network, address).with_stores(sign_in, last_page))
    }

    fn with_relay(relay: RelayCore) -> Self {
        let relay = Arc::new(relay);
        let bridge = Bridge::new(relay.clone());
        let (sender, received) = mpsc::unbounded_channel();
        bridge.subscribe(move |text| {
            let _ = sender.send(Envelope::from_json(text).expect("the relay gives envelopes"));
        });
        let ui = bridge.ui();
        tokio::spawn(async move { relay.run(ui).await });
        Self {
            bridge,
            received,
            next_id: 1,
        }
    }

    /// Send JSON text for a message, as the UI code does. Gives the id used.
    pub async fn send(&mut self, kind: &str, body: Value) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let text = json!({ "type": kind, "id": id, "body": body }).to_string();
        self.bridge.send(&text).await.expect("the bridge takes it");
        id
    }

    /// The next message from the server.
    pub async fn next(&mut self) -> Envelope {
        tokio::time::timeout(WAIT, self.received.recv())
            .await
            .expect("the server answers in time")
            .expect("the connection stays open")
    }

    /// Wait for the next message of a type, skipping the others.
    pub async fn expect<M: Message>(&mut self) -> (M, Envelope) {
        loop {
            let envelope = tokio::time::timeout(WAIT, self.received.recv())
                .await
                .unwrap_or_else(|_| panic!("no {} in time", M::TYPE))
                .unwrap_or_else(|| panic!("the connection closed before {}", M::TYPE));
            if let Some(decoded) = envelope.decode::<M>() {
                return (decoded.expect("the body fits"), envelope);
            }
        }
    }

    /// Send a message and wait for the answer of a type, which names this message in `re`.
    pub async fn ask<M: Message>(&mut self, kind: &str, body: Value) -> M {
        let id = self.send(kind, body).await;
        let (answer, envelope) = self.expect::<M>().await;
        assert_eq!(envelope.re.map(|re| re.0), Some(id), "{} answers", M::TYPE);
        answer
    }
}
