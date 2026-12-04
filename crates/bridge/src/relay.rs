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
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::future::{Either, select};
use heem_core::ports::network::{Connection, Frame, Network};
use heem_core::ports::{SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::ids::Credential;
use heem_protocol::session::{Capabilities, Connect, ConnectFailed, Hello, PROTOCOL_VERSION};
use heem_protocol::signin::{Granted, WaitingForApproval};
use heem_protocol::{Envelope, MessageId, MessageIds};

use crate::{Core, Ui};

/// Told which server the UI asked for, before the relay connects.
pub trait ConnectHook: Fn(&Connect) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(&Connect) + SendOutsideWasm + SyncOutsideWasm + 'static> ConnectHook for T {}

/// Told every credential the server grants.
pub trait CredentialHook: Fn(&Credential) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(&Credential) + SendOutsideWasm + SyncOutsideWasm + 'static> CredentialHook for T {}

#[derive(Default)]
struct State {
    /// The open connection, once the hello is sent and the queue is flushed.
    ready: Option<Arc<dyn Connection>>,
    /// Envelopes from the UI that wait for the connection. They are kept only
    /// while a connection is being made (`connecting`) and dropped when it fails.
    waiting: Vec<Envelope>,
    /// True from a connect request until the connection fails or drops.
    /// UI envelopes with no connection and no connect under way are dropped.
    connecting: bool,
    /// Counts the ids of messages on the wire.
    wire_ids: MessageIds,
    /// The UI's id for each wire id the relay sent.
    ui_ids: HashMap<MessageId, MessageId>,
    /// The credential of the last `signin.granted`, for a later hello.
    credential: Option<Credential>,
    on_connect: Option<Arc<dyn ConnectHook>>,
    on_credential: Option<Arc<dyn CredentialHook>>,
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The `wss` URL of a server address: a host, or host and port.
/// The port is 443 when there is none.
pub fn connection_url(address: &str) -> String {
    format!("wss://{}/connection", address.trim().trim_end_matches('/'))
}

/// The real device core: it relays the UI's messages to the server and back.
pub struct RelayCore {
    network: Arc<dyn Network>,
    /// The `wss` URL to connect to. None: wait for `session.connect`.
    address: Option<String>,
    state: Mutex<State>,
    connect_requests: UnboundedSender<(MessageId, Connect)>,
    connect_inbox: Mutex<Option<UnboundedReceiver<(MessageId, Connect)>>>,
}

/// A server to connect to: its `wss` URL, and the id of the UI's
/// `session.connect` that asked for it (none for a start address).
type Target = (String, Option<MessageId>);

impl RelayCore {
    /// A relay that will connect to `address` (a `wss` URL) over `network`.
    pub fn new(network: Arc<dyn Network>, address: impl Into<String>) -> Self {
        Self::build(network, Some(address.into()))
    }

    /// A relay that waits for the UI's `session.connect`, then connects.
    pub fn waiting(network: Arc<dyn Network>) -> Self {
        Self::build(network, None)
    }

    fn build(network: Arc<dyn Network>, address: Option<String>) -> Self {
        let (connect_requests, inbox) = unbounded();
        Self {
            network,
            address,
            state: Mutex::new(State {
                connecting: true,
                ..State::default()
            }),
            connect_requests,
            connect_inbox: Mutex::new(Some(inbox)),
        }
    }

    /// Start with a credential the host kept, so the first hello carries it.
    pub fn with_credential(self, credential: Credential) -> Self {
        lock(&self.state).credential = Some(credential);
        self
    }

    /// Call `hook` with the UI's `session.connect`, before the relay connects.
    /// The host sets the pin of its network from it.
    pub fn on_connect(&self, hook: impl ConnectHook) {
        lock(&self.state).on_connect = Some(Arc::new(hook));
    }

    /// Call `hook` with the credential of every `signin.granted`, so the host can keep it.
    pub fn on_credential(&self, hook: impl CredentialHook) {
        lock(&self.state).on_credential = Some(Arc::new(hook));
    }

    /// Tell the host about a `session.connect` and give the server to use.
    fn accept(&self, id: MessageId, connect: &Connect) -> Target {
        let hook = lock(&self.state).on_connect.clone();
        if let Some(hook) = hook {
            hook(connect);
        }
        (connection_url(&connect.address), Some(id))
    }

    /// Tell the UI that a connection could not be made or was lost. It answers
    /// the `session.connect` of `connect_id`. Nothing waits for it any more.
    fn connect_failed(&self, ui: &Ui, connect_id: Option<MessageId>, reason: String) {
        let id = {
            let mut state = lock(&self.state);
            state.ready = None;
            state.connecting = false;
            state.waiting.clear();
            state.ui_ids.clear();
            state.wire_ids.next()
        };
        if let Ok(mut envelope) = Envelope::new(id, &ConnectFailed { reason }) {
            envelope.re = connect_id;
            let _ = ui.forward(&envelope);
        }
    }

    /// Connect, send the hello, send what the UI queued, then pass every
    /// server frame to `ui`. The host spawns it.
    ///
    /// Every `session.connect` of the UI switches to that server: the old
    /// connection is closed. When a connection cannot be made, or drops, the
    /// UI gets `session.connect_failed` and the relay waits for the next
    /// `session.connect`. A relay made with [`new`](Self::new) first connects
    /// to its start address, and ends when that connection ends, unless the UI
    /// has already asked for another.
    pub async fn run(&self, ui: Ui) {
        let Some(mut inbox) = lock(&self.connect_inbox).take() else {
            return;
        };
        let mut next: Option<Target> = self.address.clone().map(|address| (address, None));
        loop {
            let (url, connect_id) = match next.take() {
                Some(target) => target,
                None => match inbox.next().await {
                    Some((id, connect)) => self.accept(id, &connect),
                    None => break,
                },
            };
            next = self.session(&url, connect_id, &ui, &mut inbox).await;
            if next.is_none() && connect_id.is_none() {
                // The start address is done. Go on only if the UI has asked for another.
                match inbox.try_recv() {
                    Ok((id, connect)) => next = Some(self.accept(id, &connect)),
                    Err(_) => break,
                }
            }
        }
        *lock(&self.connect_inbox) = Some(inbox);
    }

    /// One connection, from connect to close. Gives the next server when the
    /// UI asked to switch, none when the connection failed or dropped.
    async fn session(
        &self,
        url: &str,
        connect_id: Option<MessageId>,
        ui: &Ui,
        inbox: &mut UnboundedReceiver<(MessageId, Connect)>,
    ) -> Option<Target> {
        lock(&self.state).ui_ids.clear();
        let connection = match self.network.connect(url).await {
            Ok(connection) => connection,
            Err(error) => {
                self.connect_failed(ui, connect_id, error.to_string());
                return None;
            }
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
            connection.close().await;
            self.connect_failed(ui, connect_id, "could not make the hello".to_owned());
            return None;
        };
        if connection.send(Frame::Text(hello)).await.is_err() {
            connection.close().await;
            self.connect_failed(ui, connect_id, "could not send the hello".to_owned());
            return None;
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

        loop {
            let frame = match select(incoming.next(), inbox.next()).await {
                Either::Left((Some(frame), _)) => frame,
                Either::Left((None, _)) => break,
                Either::Right((Some((id, connect)), _)) => {
                    // The UI asked for another server: leave this one.
                    let target = self.accept(id, &connect);
                    {
                        let mut state = lock(&self.state);
                        state.ready = None;
                        state.ui_ids.clear();
                    }
                    connection.close().await;
                    return Some(target);
                }
                Either::Right((None, _)) => break,
            };
            let Frame::Text(text) = frame else { continue };
            let Ok(mut envelope) = Envelope::from_json(&text) else {
                continue;
            };
            if let Some(Ok(granted)) = envelope.decode::<Granted>() {
                let hook = {
                    let mut state = lock(&self.state);
                    state.credential = Some(granted.credential.clone());
                    state.on_credential.clone()
                };
                if let Some(hook) = hook {
                    hook(&granted.credential);
                }
            }
            if let Some(wire) = envelope.re {
                // `signin.waiting` is not the last answer to a `signin.register`:
                // the grant or refusal follows, so the mapping stays for it.
                let mut state = lock(&self.state);
                envelope.re = if envelope.is::<WaitingForApproval>() {
                    state.ui_ids.get(&wire).copied()
                } else {
                    state.ui_ids.remove(&wire)
                };
            }
            let _ = ui.forward(&envelope);
        }
        connection.close().await;
        self.connect_failed(ui, connect_id, "the connection was lost".to_owned());
        None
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
        // `session.connect` is for the relay itself and never goes to the server.
        if envelope.is::<Connect>() {
            if let Some(Ok(connect)) = envelope.decode::<Connect>() {
                {
                    // From now on UI messages wait for the new connection.
                    let mut state = lock(&self.state);
                    state.ready = None;
                    state.connecting = true;
                }
                let _ = self.connect_requests.unbounded_send((envelope.id, connect));
            }
            return;
        }
        let (connection, text) = {
            let mut state = lock(&self.state);
            match state.ready.clone() {
                Some(connection) => (connection, self.number(&mut state, envelope)),
                None => {
                    // With no connection and none under way, answer nothing and drop it.
                    if state.connecting {
                        state.waiting.push(envelope);
                    }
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

    /// Run the relay until the script is done. A relay that waits for the next
    /// `session.connect` never ends by itself.
    async fn run_until_done(relay: impl Future<Output = ()>, script: impl Future<Output = ()>) {
        let relay = std::pin::pin!(relay);
        let script = std::pin::pin!(script);
        select(relay, script).await;
    }

    /// Let the other futures run until `done` holds.
    async fn wait_until(done: impl Fn() -> bool) {
        while !done() {
            let mut yielded = false;
            futures::future::poll_fn(|cx| {
                if yielded {
                    return std::task::Poll::Ready(());
                }
                yielded = true;
                cx.waker().wake_by_ref();
                std::task::Poll::Pending
            })
            .await;
        }
    }

    /// A network where no connection can be made.
    struct DownNetwork;

    #[async_trait::async_trait]
    impl Network for DownNetwork {
        async fn connect(
            &self,
            _address: &str,
        ) -> Result<Box<dyn Connection>, heem_core::ports::PortError> {
            Err(heem_core::ports::PortError::unavailable("no route"))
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
        assert_eq!(got.len(), 4);
        assert_eq!(got[3].kind, ConnectFailed::TYPE);
        assert_eq!(got[3].re, None);
        assert_eq!(got[0].kind, "session.welcome");
        assert_eq!(got[0].re, None);
        assert!(got[1].is::<Pong>());
        assert_eq!(got[1].re, Some(MessageId(1)));
        assert!(got[2].is::<Pong>());
        assert_eq!(got[2].re, Some(MessageId(5)));
    }

    #[test]
    fn a_waiting_relay_connects_on_session_connect_and_tells_the_host() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(
            RelayCore::waiting(network.clone()).with_credential(Credential("kept".into())),
        );
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        relay.on_connect(move |c| sink.lock().unwrap().push(c.clone()));
        let kept = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&kept);
        relay.on_credential(move |c| sink.lock().unwrap().push(c.clone()));
        let bridge = Bridge::new(relay.clone());
        let _got = collect(&bridge);

        block_on(async {
            let connect = r#"{"type":"session.connect","id":1,"body":{"address":"heem.local:8443","server_key_fingerprint":"ab"}}"#;
            bridge.send(connect).await.unwrap();
            let script = async {
                let mut server = network.take_server_end().unwrap();
                let hello = text(server.recv().await);
                assert_eq!(hello.kind, "session.hello");
                let credential = hello.decode::<Hello>().unwrap().unwrap().credential;
                assert_eq!(credential, Some(Credential("kept".into())));
                let granted = Granted {
                    credential: Credential("new".into()),
                    device: DeviceId("device-1".into()),
                    person: None,
                };
                let envelope = Envelope::new(MessageId(1), &granted).unwrap();
                server
                    .send(Frame::Text(envelope.to_json().unwrap()))
                    .unwrap();
                wait_until(|| !kept.lock().unwrap().is_empty()).await;
                network.cut();
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].address, "heem.local:8443");
        assert_eq!(seen[0].server_key_fingerprint.as_deref(), Some("ab"));
        assert_eq!(*kept.lock().unwrap(), [Credential("new".into())]);
        assert_eq!(
            connection_url("heem.local:8443"),
            "wss://heem.local:8443/connection"
        );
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

    fn connect_json(id: u64, address: &str) -> String {
        format!(
            r#"{{"type":"session.connect","id":{id},"body":{{"address":"{address}","server_key_fingerprint":"ab"}}}}"#
        )
    }

    #[test]
    fn a_second_connect_switches_servers() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::waiting(network.clone()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        relay.on_connect(move |c| sink.lock().unwrap().push(c.address.clone()));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            bridge.send(&connect_json(1, "one:1")).await.unwrap();
            let script = async {
                let mut first = network.take_server_end().unwrap();
                assert_eq!(text(first.recv().await).kind, "session.hello");
                bridge.send(&connect_json(2, "two:2")).await.unwrap();
                // The old connection is closed.
                assert!(first.recv().await.is_none());
                let mut second = network.take_server_end().unwrap();
                assert_eq!(text(second.recv().await).kind, "session.hello");
                // A UI message now goes to the new server.
                bridge
                    .send(r#"{"type":"health.ping","id":9,"body":{}}"#)
                    .await
                    .unwrap();
                assert_eq!(text(second.recv().await).kind, "health.ping");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        assert_eq!(*seen.lock().unwrap(), ["one:1", "two:2"]);
        // Switching is not a failure.
        assert!(got.lock().unwrap().is_empty());
    }

    #[test]
    fn a_failed_connect_gets_connect_failed_and_the_next_connect_is_tried() {
        let relay = Arc::new(RelayCore::waiting(Arc::new(DownNetwork)));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            bridge.send(&connect_json(4, "one:1")).await.unwrap();
            let script = async {
                wait_until(|| got.lock().unwrap().len() == 1).await;
                // Messages with no connection are dropped, and a new connect is tried.
                bridge
                    .send(r#"{"type":"health.ping","id":5,"body":{}}"#)
                    .await
                    .unwrap();
                bridge.send(&connect_json(6, "two:2")).await.unwrap();
                wait_until(|| got.lock().unwrap().len() == 2).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let got = got.lock().unwrap();
        assert_eq!(got[0].kind, ConnectFailed::TYPE);
        assert_eq!(got[0].re, Some(MessageId(4)));
        assert_eq!(got[1].kind, ConnectFailed::TYPE);
        assert_eq!(got[1].re, Some(MessageId(6)));
        assert!(lock(&relay.state).waiting.is_empty());
    }

    #[test]
    fn the_grant_after_waiting_keeps_its_re() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                text(server.recv().await);
                bridge
                    .send(r#"{"type":"health.ping","id":7,"body":{}}"#)
                    .await
                    .unwrap();
                let request = text(server.recv().await);
                let mut waiting = Envelope::new(MessageId(1), &WaitingForApproval {}).unwrap();
                waiting.re = Some(request.id);
                let granted = Granted {
                    credential: Credential("new".into()),
                    device: DeviceId("device-1".into()),
                    person: None,
                };
                let mut granted = Envelope::new(MessageId(2), &granted).unwrap();
                granted.re = Some(request.id);
                server
                    .send(Frame::Text(waiting.to_json().unwrap()))
                    .unwrap();
                server
                    .send(Frame::Text(granted.to_json().unwrap()))
                    .unwrap();
                network.cut();
            };
            join!(relay.run(bridge.ui()), script);
        });

        let got = got.lock().unwrap();
        assert!(got[0].is::<WaitingForApproval>());
        assert_eq!(got[0].re, Some(MessageId(7)));
        assert!(got[1].is::<Granted>());
        assert_eq!(got[1].re, Some(MessageId(7)));
    }
}
