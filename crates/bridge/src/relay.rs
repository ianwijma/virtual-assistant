//! The device core that relays between the UI and the server.
//!
//! It opens the connection, sends `session.hello` itself, and passes
//! envelopes both ways as JSON text. It has no runtime of its own: the
//! host spawns [`RelayCore::run`].
//!
//! The relay numbers every message it sends on the wire itself, so its
//! hello never collides with the ids the UI chose. It remembers which wire
//! id belongs to which UI id, and puts the UI's id back in `re` on the way
//! in. A frame whose `re` the relay did not send (such as the welcome that
//! answers the hello) reaches the UI without `re`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use futures::StreamExt;
use heem_core::ports::network::{Connection, Frame, Network};
use heem_protocol::ids::Credential;
use heem_protocol::session::{Capabilities, Hello, PROTOCOL_VERSION};
use heem_protocol::signin::Granted;
use heem_protocol::{Envelope, MessageId, MessageIds};

use crate::{Core, Ui};

#[derive(Default)]
struct State {
    /// The open connection, once the hello is sent and the queue is flushed.
    ready: Option<Arc<dyn Connection>>,
    /// Envelopes from the UI that wait for the connection.
    waiting: Vec<Envelope>,
    /// Counts the ids of messages on the wire.
    wire_ids: MessageIds,
    /// The UI's id for each wire id the relay sent.
    ui_ids: HashMap<MessageId, MessageId>,
    /// The credential of the last `signin.granted`, for a later hello.
    credential: Option<Credential>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The real device core: it relays the UI's messages to the server and back.
pub struct RelayCore {
    network: Arc<dyn Network>,
    address: String,
    state: Mutex<State>,
}

impl RelayCore {
    /// A relay that will connect to `address` over `network`.
    pub fn new(network: Arc<dyn Network>, address: impl Into<String>) -> Self {
        Self {
            network,
            address: address.into(),
            state: Mutex::default(),
        }
    }

    /// Connect, send the hello, send what the UI queued, then pass every
    /// server frame to `ui` until the connection closes. The host spawns it.
    pub async fn run(&self, ui: Ui) {
        let Ok(connection) = self.network.connect(&self.address).await else {
            return;
        };
        let connection: Arc<dyn Connection> = Arc::from(connection);
        let mut incoming = connection.incoming();

        let hello = {
            let mut state = lock(&self.state);
            let id = state.wire_ids.next();
            Envelope::new(
                id,
                &Hello {
                    version: PROTOCOL_VERSION,
                    app_version: env!("CARGO_PKG_VERSION").to_owned(),
                    credential: state.credential.clone(),
                    capabilities: Capabilities {
                        screen: true,
                        text_input: true,
                        ..Capabilities::default()
                    },
                },
            )
        };
        let Some(hello) = hello.ok().and_then(|e| e.to_json().ok()) else {
            return;
        };
        if connection.send(Frame::Text(hello)).await.is_err() {
            return;
        }

        // Flush what the UI queued. The connection becomes ready under the
        // same lock that finds the queue empty, so no envelope is stranded.
        loop {
            let next = {
                let mut state = lock(&self.state);
                if state.waiting.is_empty() {
                    state.ready = Some(Arc::clone(&connection));
                    break;
                }
                let envelope = state.waiting.remove(0);
                self.number(&mut state, envelope)
            };
            if let Some(text) = next
                && connection.send(Frame::Text(text)).await.is_err()
            {
                break;
            }
        }

        while let Some(frame) = incoming.next().await {
            let Frame::Text(text) = frame else { continue };
            let Ok(mut envelope) = Envelope::from_json(&text) else {
                continue;
            };
            if let Some(Ok(granted)) = envelope.decode::<Granted>() {
                lock(&self.state).credential = Some(granted.credential);
            }
            if let Some(wire) = envelope.re {
                envelope.re = lock(&self.state).ui_ids.remove(&wire);
            }
            let _ = ui.forward(&envelope);
        }
        lock(&self.state).ready = None;
    }

    /// Give a UI envelope its wire id and note the UI's id. Gives the JSON text.
    fn number(&self, state: &mut State, mut envelope: Envelope) -> Option<String> {
        let wire = state.wire_ids.next();
        state.ui_ids.insert(wire, envelope.id);
        envelope.id = wire;
        // A UI reply to a server message keeps its `re`: it is a server id.
        envelope.to_json().ok()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Core for RelayCore {
    async fn handle(&self, envelope: Envelope, _ui: &Ui) {
        let (connection, text) = {
            let mut state = lock(&self.state);
            match state.ready.clone() {
                Some(connection) => (connection, self.number(&mut state, envelope)),
                None => {
                    state.waiting.push(envelope);
                    return;
                }
            }
        };
        if let Some(text) = text {
            let _ = connection.send(Frame::Text(text)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use futures::join;
    use heem_core::fakes::FakeNetwork;
    use heem_protocol::Message;
    use heem_protocol::health::Pong;
    use heem_protocol::ids::DeviceId;

    use super::*;
    use crate::Bridge;

    fn text(frame: Option<Frame>) -> Envelope {
        match frame {
            Some(Frame::Text(text)) => Envelope::from_json(&text).unwrap(),
            other => panic!("expected a text frame, got {other:?}"),
        }
    }

    fn collect(bridge: &Bridge) -> Arc<Mutex<Vec<Envelope>>> {
        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&got);
        bridge.subscribe(move |t| sink.lock().unwrap().push(Envelope::from_json(t).unwrap()));
        got
    }

    #[test]
    fn hello_first_then_the_ui_and_replies_keep_the_ui_ids() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            // Queued before the connection exists. The UI picks id 1, as the hello does.
            let early = r#"{"type":"health.ping","id":1,"body":{}}"#;
            bridge.send(early).await.unwrap();

            let script = async {
                let mut server = network.take_server_end().unwrap();
                let hello = text(server.recv().await);
                assert_eq!(hello.kind, "session.hello");
                assert!(
                    hello
                        .decode::<Hello>()
                        .unwrap()
                        .unwrap()
                        .credential
                        .is_none()
                );

                let queued = text(server.recv().await);
                assert_eq!(queued.kind, "health.ping");
                assert_ne!(queued.id, hello.id);

                // A message sent once connected goes straight through.
                let live = r#"{"type":"health.ping","id":5,"body":{}}"#;
                bridge.send(live).await.unwrap();
                let live = text(server.recv().await);

                // Answers: the welcome (re = hello), then the two pongs.
                let reply = |id, re, kind: &str| {
                    Frame::Text(format!(
                        r#"{{"type":"{kind}","id":{id},"re":{re},"body":{{}}}}"#
                    ))
                };
                server
                    .send(reply(1, hello.id.0, "session.welcome"))
                    .unwrap();
                server.send(reply(2, queued.id.0, Pong::TYPE)).unwrap();
                server.send(reply(3, live.id.0, Pong::TYPE)).unwrap();
                network.cut();
            };
            join!(relay.run(bridge.ui()), script);
        });

        let got = got.lock().unwrap();
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].kind, "session.welcome");
        assert_eq!(got[0].re, None);
        assert!(got[1].is::<Pong>());
        assert_eq!(got[1].re, Some(MessageId(1)));
        assert!(got[2].is::<Pong>());
        assert_eq!(got[2].re, Some(MessageId(5)));
    }

    #[test]
    fn a_granted_credential_goes_into_the_next_hello() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let _got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                text(server.recv().await);
                let granted = Granted {
                    credential: Credential("secret".into()),
                    device: DeviceId("device-1".into()),
                    person: None,
                };
                let envelope = Envelope::new(MessageId(1), &granted).unwrap();
                server
                    .send(Frame::Text(envelope.to_json().unwrap()))
                    .unwrap();
                network.cut();
            };
            join!(relay.run(bridge.ui()), script);

            let script = async {
                let mut server = network.take_server_end().unwrap();
                let hello = text(server.recv().await)
                    .decode::<Hello>()
                    .unwrap()
                    .unwrap();
                assert_eq!(hello.credential, Some(Credential("secret".into())));
                network.cut();
            };
            join!(relay.run(bridge.ui()), script);
        });
    }
}
