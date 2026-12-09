use std::sync::Arc;

use futures::{FutureExt, StreamExt};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::ids::{AssistantId, ChangeId, Credential, LogId, PersonId, Seq, Timestamp};
use heem_protocol::reference::Step;
use heem_protocol::session::{Capabilities, CharacterView, Hello, PROTOCOL_VERSION, Welcome};
use heem_protocol::signin::{CodeSent, DeviceKind, Granted, Register, SignInCode, SignInEmail};
use heem_protocol::sync::{Change, Events, Follow, LogPosition, Push, PushResult, ReadTo};
use heem_protocol::voice::Typed;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use serde_json::json;

use super::{FakeClock, FakeNetwork, FakeServer, MemoryStorage};
use crate::ports::network::{Connection, Frame, Network};
use crate::ports::storage::Storage;
use crate::ports::{PortError, Stream};

/// The id of the one change in the conversation. A device makes a random UUID.
const CHANGE_ID: &str = "3f2b8c1e-7a4d-4e9b-9c55-0d1a6b7e2f10";

fn other(error: impl std::fmt::Display) -> PortError {
    PortError::other(error.to_string())
}

fn log_key(log: &LogId) -> String {
    match log {
        LogId::Household => "household".to_string(),
        LogId::Person(person) => format!("person/{}", person.0),
    }
}

fn position_key(log: &LogId) -> String {
    format!("sync/position/{}", log_key(log))
}

/// The device side of the conversation. It keeps its state in [`MemoryStorage`].
struct Device {
    network: Arc<FakeNetwork>,
    storage: Arc<MemoryStorage>,
    connection: Box<dyn Connection>,
    incoming: Stream<'static, Frame>,
    ids: MessageIds,
    steps: Vec<Step>,
}

impl Device {
    async fn connect(
        network: Arc<FakeNetwork>,
        storage: Arc<MemoryStorage>,
    ) -> Result<Self, PortError> {
        let connection = network.connect("heem.local").await?;
        let incoming = connection.incoming();
        Ok(Self {
            network,
            storage,
            connection,
            incoming,
            ids: MessageIds::new(),
            steps: Vec::new(),
        })
    }

    /// Send one message as JSON text, and write it down.
    async fn send<M: Message>(&mut self, message: &M) -> Result<MessageId, PortError> {
        let envelope = Envelope::new(self.ids.next(), message).map_err(other)?;
        let text = envelope.to_json().map_err(other)?;
        let id = envelope.id;
        self.steps.push(Step::Device { envelope });
        self.connection.send(Frame::Text(text)).await?;
        Ok(id)
    }

    /// Read everything the server has sent so far, write it down and keep what must be kept.
    async fn receive(&mut self) -> Result<Vec<Envelope>, PortError> {
        let mut received = Vec::new();
        while let Some(Some(frame)) = self.incoming.next().now_or_never() {
            let Frame::Text(text) = frame else { continue };
            let envelope = Envelope::from_json(&text).map_err(other)?;
            self.steps.push(Step::Server {
                envelope: envelope.clone(),
            });
            if let Some(events) = envelope.decode::<Events>() {
                let events = events.map_err(other)?;
                if let Some(last) = events.events.last().map(|event| event.seq) {
                    // The events and the new position are stored together.
                    let key = log_key(&events.log);
                    let mut writes = Vec::new();
                    for event in &events.events {
                        let bytes = serde_json::to_vec(event).map_err(other)?;
                        let name = format!("sync/events/{key}/{:020}", event.seq.0);
                        writes.push((name, Some(bytes)));
                    }
                    let bytes = serde_json::to_vec(&last).map_err(other)?;
                    writes.push((position_key(&events.log), Some(bytes)));
                    self.storage.put(writes).await?;
                    self.send(&ReadTo {
                        log: events.log,
                        seq: last,
                    })
                    .await?;
                }
            }
            if let Some(result) = envelope.decode::<PushResult>() {
                let result = result.map_err(other)?;
                let mut writes = Vec::new();
                for accepted in &result.accepted {
                    writes.push((format!("outbox/{}", accepted.change.0), None));
                }
                // A refused change leaves the outbox. It is kept with the refusal:
                // what the record is now, and its version.
                for refused in &result.refused {
                    let outbox_key = format!("outbox/{}", refused.change.0);
                    // A refusal that comes twice finds the outbox empty and
                    // must not overwrite what was kept the first time.
                    let Some(original) = self.get::<Change>(&outbox_key).await? else {
                        continue;
                    };
                    writes.push((outbox_key, None));
                    let bytes = serde_json::to_vec(&json!({
                        "change": original,
                        "refusal": refused,
                    }))
                    .map_err(other)?;
                    writes.push((format!("refused/{}", refused.change.0), Some(bytes)));
                }
                self.storage.put(writes).await?;
            }
            received.push(envelope);
        }
        Ok(received)
    }

    async fn put<T: serde::Serialize>(&self, key: String, value: &T) -> Result<(), PortError> {
        let bytes = serde_json::to_vec(value).map_err(other)?;
        self.storage.put(vec![(key, Some(bytes))]).await
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>, PortError> {
        match self.storage.get(key).await? {
            Some(bytes) => Ok(Some(serde_json::from_slice(&bytes).map_err(other)?)),
            None => Ok(None),
        }
    }

    /// Say where to start reading in each log, from the positions in storage.
    async fn follow(&mut self) -> Result<(), PortError> {
        let person: PersonId = self
            .get("session/person")
            .await?
            .ok_or_else(|| PortError::other("not signed in"))?;
        let mut from = Vec::new();
        for log in [LogId::Person(person), LogId::Household] {
            let after = self.get(&position_key(&log)).await?.unwrap_or(Seq(0));
            from.push(LogPosition { log, after });
        }
        self.send(&Follow { from }).await?;
        Ok(())
    }

    /// Cut the link. The device is offline from here.
    fn disconnect(&mut self) {
        self.steps.push(Step::Disconnected);
        self.network.cut();
    }

    /// Open a new link.
    async fn reconnect(&mut self) -> Result<(), PortError> {
        self.connection = self.network.connect("heem.local").await?;
        self.incoming = self.connection.incoming();
        self.ids = MessageIds::new();
        self.steps.push(Step::Reconnected);
        Ok(())
    }

    async fn hello(&mut self, credential: Option<Credential>) -> Result<(), PortError> {
        self.send(&Hello {
            version: PROTOCOL_VERSION,
            app_version: "0.1.0".to_string(),
            credential,
            capabilities: capabilities(),
        })
        .await?;
        Ok(())
    }
}

fn capabilities() -> Capabilities {
    Capabilities {
        screen: true,
        text_input: true,
        character: Some(CharacterView::Live),
        ..Capabilities::default()
    }
}

fn decode<M: Message>(received: &[Envelope]) -> Result<M, PortError> {
    let envelope = received
        .iter()
        .find(|envelope| envelope.is::<M>())
        .ok_or_else(|| PortError::other(format!("no {} received", M::TYPE)))?;
    serde_json::from_value(envelope.body.clone()).map_err(other)
}

/// What the reference conversation leaves behind.
pub struct ReferenceRun {
    /// Every envelope in order, with the disconnect and the reconnect.
    pub steps: Vec<Step>,
    /// The fake server, with the log, lists, tool, model and permission check it used.
    pub server: FakeServer,
    /// The device's storage: credential, log positions and outbox.
    pub storage: Arc<MemoryStorage>,
}

/// Run the reference conversation: sign in, sync, go offline, come back, push a
/// change, type a request that makes the assistant add to a list, then ping.
///
/// The device side talks to the fake server through [`FakeNetwork`]. Every envelope
/// crosses it as JSON text. The result is the same every time.
pub async fn reference_conversation() -> Result<ReferenceRun, PortError> {
    let clock = Arc::new(FakeClock::new(Timestamp(1_700_000_000_000)));
    let mut server = FakeServer::new(clock.clone()).await?;
    let network = Arc::new(FakeNetwork::new());
    let storage = Arc::new(MemoryStorage::new());

    let mut device = Device::connect(network.clone(), storage.clone()).await?;
    server.attach(
        network
            .take_server_end()
            .ok_or_else(|| other("no server end"))?,
    );

    // First start: no credential. Sign in by email and code.
    device.hello(None).await?;
    server.handle_pending().await?;
    device.receive().await?;

    device
        .send(&SignInEmail {
            email: "alex@example.com".to_string(),
        })
        .await?;
    server.handle_pending().await?;
    let received = device.receive().await?;
    decode::<CodeSent>(&received)?;

    device
        .send(&SignInCode {
            email: "alex@example.com".to_string(),
            code: "123456".to_string(),
        })
        .await?;
    device
        .send(&Register {
            kind: DeviceKind::Personal,
            name: "Desk".to_string(),
            room: None,
            capabilities: capabilities(),
            waiting_token: None,
        })
        .await?;
    server.handle_pending().await?;
    let received = device.receive().await?;
    let granted: Granted = decode(&received)?;
    device
        .put("credential".to_string(), &granted.credential)
        .await?;
    if let Some(person) = &granted.person {
        device.put("session/person".to_string(), person).await?;
    }
    clock.advance(1_000);

    // First sync.
    device.follow().await?;
    server.handle_pending().await?;
    // The device sends `sync.read_to` itself, after it has stored a batch.
    device.receive().await?;
    server.handle_pending().await?;

    // The connection drops. The device keeps working: its change waits in the outbox.
    device.disconnect();
    clock.advance(1_000);
    let change = Change {
        change: ChangeId(CHANGE_ID.to_string()),
        log: LogId::Household,
        record_key: None,
        based_on: None,
        kind: "list.item_added".to_string(),
        data: json!({ "list": "list-shopping", "item": "local-1", "text": "milk" }),
    };
    device.put(format!("outbox/{CHANGE_ID}"), &change).await?;

    // The connection comes back. Hello with the credential, follow, push the outbox.
    device.reconnect().await?;
    server.attach(
        network
            .take_server_end()
            .ok_or_else(|| other("no server end"))?,
    );
    let credential: Option<Credential> = device.get("credential").await?;
    device.hello(credential).await?;
    server.handle_pending().await?;
    let received = device.receive().await?;
    decode::<Welcome>(&received)?;

    device.follow().await?;
    server.handle_pending().await?;
    device.receive().await?;

    let mut changes = Vec::new();
    for (_, bytes) in device.storage.scan("outbox/").await? {
        changes.push(serde_json::from_slice::<Change>(&bytes).map_err(other)?);
    }
    device.send(&Push { changes }).await?;
    server.handle_pending().await?;
    device.receive().await?;
    clock.advance(1_000);

    // Type a request. The server runs the tool loop and answers.
    device
        .send(&Typed {
            assistant: AssistantId("assistant-1".to_string()),
            text: "Add eggs to the shopping list".to_string(),
        })
        .await?;
    server.handle_pending().await?;
    device.receive().await?;

    // One ping.
    device.send(&Ping {}).await?;
    server.handle_pending().await?;
    let received = device.receive().await?;
    decode::<Pong>(&received)?;

    Ok(ReferenceRun {
        steps: device.steps,
        server,
        storage,
    })
}
