use std::sync::Arc;

use futures::{FutureExt, StreamExt};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::ids::{AssistantId, ChangeId, Credential, LogId, PersonId, Seq, Timestamp};
use heem_protocol::reference::Step;
use heem_protocol::session::{Capabilities, CharacterView, Hello, PROTOCOL_VERSION, Welcome};
use heem_protocol::signin::{CodeSent, DeviceKind, Granted, Register, SignInCode, SignInEmail};
use heem_protocol::sync::RefusedChange;
use heem_protocol::sync::{Change, Events, Follow, LogPosition, Push, PushResult, ReadTo};
use heem_protocol::voice::Typed;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use serde_json::json;

use super::{FakeClock, FakeNetwork, FakeServer, memory_sync_stores};
use crate::ports::network::{Connection, Frame, Network};
use crate::ports::storage::SyncStores;
use crate::ports::{PortError, Stream};

/// The id of the one change in the conversation. A device makes a random UUID.
const CHANGE_ID: &str = "3f2b8c1e-7a4d-4e9b-9c55-0d1a6b7e2f10";

fn other(error: impl std::fmt::Display) -> PortError {
    PortError::other(error.to_string())
}

/// The device side of the conversation. It is a test harness: the outbox, the
/// read positions and the saved events are the memory stores, and the rest
/// (credential, person, refused changes) are plain fields.
struct Device {
    network: Arc<FakeNetwork>,
    stores: SyncStores,
    credential: Option<Credential>,
    person: Option<PersonId>,
    /// Refused changes, each kept with the refusal.
    refused: Vec<(Change, RefusedChange)>,
    connection: Box<dyn Connection>,
    incoming: Stream<'static, Frame>,
    ids: MessageIds,
    steps: Vec<Step>,
}

impl Device {
    async fn connect(network: Arc<FakeNetwork>, stores: SyncStores) -> Result<Self, PortError> {
        let connection = network.connect("heem.local").await?;
        let incoming = connection.incoming();
        Ok(Self {
            network,
            stores,
            credential: None,
            person: None,
            refused: Vec::new(),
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
                    self.stores
                        .saved_events
                        .save(&events.log, events.events.clone())
                        .await?;
                    self.stores.read_positions.set(&events.log, last).await?;
                    self.send(&ReadTo {
                        log: events.log,
                        seq: last,
                    })
                    .await?;
                }
            }
            if let Some(result) = envelope.decode::<PushResult>() {
                let result = result.map_err(other)?;
                let waiting = self.stores.outbox.waiting().await?;
                let mut gone: Vec<ChangeId> = result
                    .accepted
                    .iter()
                    .map(|accepted| accepted.change.clone())
                    .collect();
                // A refused change leaves the outbox. It is kept with the refusal:
                // what the record is now, and its version. A refusal that comes
                // twice finds the outbox empty and keeps nothing a second time.
                for refused in &result.refused {
                    if let Some(original) = waiting
                        .iter()
                        .find(|change| change.change == refused.change)
                    {
                        gone.push(refused.change.clone());
                        self.refused.push((original.clone(), refused.clone()));
                    }
                }
                self.stores.outbox.remove(gone).await?;
            }
            received.push(envelope);
        }
        Ok(received)
    }

    /// Say where to start reading in each log, from the stored positions.
    async fn follow(&mut self) -> Result<(), PortError> {
        let person = self
            .person
            .clone()
            .ok_or_else(|| PortError::other("not signed in"))?;
        let mut from = Vec::new();
        for log in [LogId::Person(person), LogId::Household] {
            let after = self
                .stores
                .read_positions
                .position(&log)
                .await?
                .unwrap_or(Seq(0));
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
    /// The device's outbox, read positions and saved events.
    pub stores: SyncStores,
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
    let stores = memory_sync_stores();

    let mut device = Device::connect(network.clone(), stores.clone()).await?;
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
    device.credential = Some(granted.credential.clone());
    device.person = granted.person.clone();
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
    device.stores.outbox.add(change).await?;

    // The connection comes back. Hello with the credential, follow, push the outbox.
    device.reconnect().await?;
    server.attach(
        network
            .take_server_end()
            .ok_or_else(|| other("no server end"))?,
    );
    let credential = device.credential.clone();
    device.hello(credential).await?;
    server.handle_pending().await?;
    let received = device.receive().await?;
    decode::<Welcome>(&received)?;

    device.follow().await?;
    server.handle_pending().await?;
    device.receive().await?;

    let changes = device.stores.outbox.waiting().await?;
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
        stores,
    })
}
