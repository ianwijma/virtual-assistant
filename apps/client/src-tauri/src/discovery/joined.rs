//! The path the desktop takes, against the real server in this process: the
//! discovery finds it over mDNS, the app's own relay core connects with the
//! messages the set-up page sends, pairs with an emailed code, and lists the
//! rooms.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_bridge::Bridge;
use heem_protocol::admin::DevicesListed;
use heem_protocol::devices::{ApproveDevice, DeviceDone, WaitingDevices};
use heem_protocol::rooms::RoomsListed;
use heem_protocol::session::Welcome;
use heem_protocol::setup::SetupSaved;
use heem_protocol::signin::{CodeSent, Granted, JoinApproved, SignInAccepted, WaitingForApproval};
use heem_protocol::{Envelope, Message};
use heem_server::{ServerConfig, start};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

// The discovery's own service type, so a drift from the server's fails here.
use super::desktop::{SERVICE_TYPE, ServerSearch};

const WAIT: Duration = Duration::from_secs(10);
const EMAIL: &str = "admin@example.org";

/// A page: JSON text through a `Bridge` over the app's real relay core.
pub(crate) struct Ui {
    bridge: Bridge,
    received: mpsc::UnboundedReceiver<Envelope>,
    next_id: u32,
}

impl Ui {
    /// A page over the app's own core, with a data folder of its own.
    fn start(data_dir: &std::path::Path) -> Self {
        let (relay, _store) = crate::relay_core(data_dir).expect("the app's core starts");
        Self::over(Arc::new(relay))
    }

    /// A page over this relay core, which it starts.
    pub(crate) fn over(relay: Arc<heem_bridge::relay::RelayCore>) -> Self {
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

    pub(crate) async fn send(&mut self, kind: &str, body: Value) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let text = json!({ "type": kind, "id": id, "body": body }).to_string();
        self.bridge.send(&text).await.expect("the bridge takes it");
        id
    }

    pub(crate) async fn expect<M: Message>(&mut self) -> (M, Envelope) {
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

    /// Wait for one of two messages: the answer, or the refusal.
    pub(crate) async fn expect_either<A: Message, B: Message>(
        &mut self,
        limit: Duration,
    ) -> Result<A, B> {
        loop {
            let envelope = tokio::time::timeout(limit, self.received.recv())
                .await
                .unwrap_or_else(|_| panic!("no {} or {} in time", A::TYPE, B::TYPE))
                .unwrap_or_else(|| panic!("the connection closed before {}", A::TYPE));
            if let Some(decoded) = envelope.decode::<A>() {
                return Ok(decoded.expect("the body fits"));
            }
            if let Some(decoded) = envelope.decode::<B>() {
                return Err(decoded.expect("the body fits"));
            }
        }
    }

    pub(crate) async fn ask<M: Message>(&mut self, kind: &str, body: Value) -> M {
        let id = self.send(kind, body).await;
        let (answer, envelope) = self.expect::<M>().await;
        assert_eq!(envelope.re.map(|re| re.0), Some(id), "{} answers", M::TYPE);
        answer
    }

    /// Connect like the set-up page does, and wait for the server's welcome.
    pub(crate) async fn connect(&mut self, address: &str, fingerprint: Option<&str>) {
        self.send(
            "session.connect",
            json!({ "address": address, "server_key_fingerprint": fingerprint }),
        )
        .await;
        self.expect::<Welcome>().await;
    }

    /// Set the mail account up and register as the first admin's own device, as
    /// the admin panel does.
    pub(crate) async fn become_first_admin(&mut self, sink: &SmtpSink) -> Granted {
        let _: SetupSaved = self
            .ask(
                "setup.mail_account",
                json!({
                    "host": "127.0.0.1",
                    "port": sink.port,
                    "security": "none",
                    "username": "",
                    "password": "",
                    "from_address": "heem@example.org",
                }),
            )
            .await;
        self.sign_in(sink).await;
        self.ask(
            "signin.register",
            json!({
                "kind": "personal",
                "form": "desktop",
                "name": "Admin desktop",
                "capabilities": { "screen": true, "text_input": true },
            }),
        )
        .await
    }

    /// Ask to join as a household desktop, have `admin`, a signed-in admin's page, approve
    /// it, and register with this name in the kitchen.
    pub(crate) async fn join_household(
        &mut self,
        admin: &mut Ui,
        name: &str,
        capabilities: Value,
    ) -> Granted {
        let asks = json!({ "form": "desktop", "capabilities": capabilities });
        let waiting: WaitingForApproval = self.ask("signin.ask_to_join", asks).await;
        let listed: WaitingDevices = admin.ask("devices.list_waiting", json!({})).await;
        let approve = ApproveDevice {
            device: listed.devices[0].device.clone(),
        };
        let _: DeviceDone = admin
            .ask("devices.approve", serde_json::to_value(approve).unwrap())
            .await;
        self.expect::<JoinApproved>().await;
        self.ask(
            "signin.register",
            json!({
                "kind": "household",
                "form": "desktop",
                "name": name,
                "room": "Kitchen",
                "capabilities": capabilities,
                "waiting_token": waiting.waiting_token,
            }),
        )
        .await
    }

    /// Ask for a sign-in code and confirm it with the mail that arrives.
    pub(crate) async fn sign_in(&mut self, sink: &SmtpSink) {
        self.sign_in_as(EMAIL, sink).await;
    }

    /// [`Self::sign_in`], as the person with this email address.
    pub(crate) async fn sign_in_as(&mut self, email: &str, sink: &SmtpSink) {
        let before = sink.mails();
        let _: CodeSent = self.ask("signin.email", json!({ "email": email })).await;
        let code = sink.code_after(before).await;
        let _: SignInAccepted = self
            .ask("signin.code", json!({ "email": email, "code": code }))
            .await;
    }
}

/// A mail server that accepts every mail and keeps what it received.
pub(crate) struct SmtpSink {
    pub(crate) port: u16,
    received: Arc<Mutex<Vec<String>>>,
}

impl SmtpSink {
    pub(crate) async fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let kept = received.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(talk(stream, kept.clone()));
            }
        });
        Self { port, received }
    }

    /// How many mails arrived so far.
    fn mails(&self) -> usize {
        self.received.lock().unwrap().len()
    }

    /// The sign-in code of the mail that arrives after `before` mails.
    async fn code_after(&self, before: usize) -> String {
        for _ in 0..100 {
            if self.mails() > before {
                let mail = self.received.lock().unwrap().last().cloned().unwrap();
                let (_, after) = mail
                    .split_once("sign-in code: ")
                    .expect("the subject has the code");
                return after.chars().take(6).collect();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no mail arrived");
    }
}

/// Speak just enough SMTP to take a mail.
async fn talk(stream: TcpStream, received: Arc<Mutex<Vec<String>>>) {
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read);
    let mut mail = String::new();
    let mut in_body = false;
    if write.write_all(b"220 sink ESMTP\r\n").await.is_err() {
        return;
    }
    let mut line = String::new();
    loop {
        line.clear();
        if lines.read_line(&mut line).await.unwrap_or(0) == 0 {
            return;
        }
        let answer: &[u8] = if in_body {
            if line == ".\r\n" {
                in_body = false;
                received.lock().unwrap().push(std::mem::take(&mut mail));
                b"250 queued\r\n"
            } else {
                mail.push_str(&line);
                continue;
            }
        } else {
            let command = line.trim().to_ascii_uppercase();
            if command.starts_with("EHLO") || command.starts_with("HELO") {
                b"250 sink\r\n"
            } else if command == "DATA" {
                in_body = true;
                b"354 go ahead\r\n"
            } else if command == "QUIT" {
                let _ = write.write_all(b"221 bye\r\n").await;
                return;
            } else {
                b"250 OK\r\n"
            }
        };
        if write.write_all(answer).await.is_err() {
            return;
        }
    }
}

// Needs multicast on a network interface, like the server's own mDNS tests.
#[tokio::test(flavor = "multi_thread")]
async fn the_desktop_finds_the_server_pairs_and_gets_its_rooms() {
    let data = tempfile::tempdir().unwrap();
    let mut config = ServerConfig::new(data.path());
    config.https_port = 0;
    config.http_port = 0;
    config.announce_on_mdns = true;
    let server = start(config).await.expect("the server starts");
    let sink = SmtpSink::start().await;

    // The desktop finds the server on the network. Others may answer too.
    let fingerprint = server.server_key_fingerprint.clone();
    let found = tokio::task::spawn_blocking(move || {
        let (sender, lists) = std::sync::mpsc::channel();
        let search = ServerSearch::start(SERVICE_TYPE, move |list| {
            let _ = sender.send(list);
        })
        .expect("the search starts");
        let deadline = std::time::Instant::now() + WAIT;
        let found = loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let list = lists
                .recv_timeout(left)
                .expect("the announced server is found");
            if let Some(found) = list
                .into_iter()
                .find(|found| found.fingerprint == fingerprint)
            {
                break found;
            }
        };
        search.stop();
        found
    })
    .await
    .unwrap();
    let address = found.address.as_str();
    let fingerprint = Some(found.fingerprint.as_str());

    // The admin sets the mail account up and signs in, as the panel does.
    let admin_dir = tempfile::tempdir().unwrap();
    let mut admin = Ui::start(admin_dir.path());
    admin.connect(address, fingerprint).await;
    admin.become_first_admin(&sink).await;

    // A kitchen device waits for approval, and the admin approves it.
    let kitchen_dir = tempfile::tempdir().unwrap();
    let mut kitchen = Ui::start(kitchen_dir.path());
    kitchen.connect(address, fingerprint).await;
    kitchen
        .join_household(&mut admin, "Kitchen tablet", json!({}))
        .await;

    // The desktop under test: a fresh app folder, confirms its email, lists the
    // rooms and registers in the listed room.
    let desktop_dir = tempfile::tempdir().unwrap();
    let mut desktop = Ui::start(desktop_dir.path());
    desktop.connect(address, fingerprint).await;
    desktop.sign_in(&sink).await;
    let listed: RoomsListed = desktop.ask("rooms.list", json!({})).await;
    let kitchen_room = listed
        .rooms
        .iter()
        .find(|room| room.room_name == "Kitchen")
        .expect("the Kitchen room is listed");
    let granted: Granted = desktop
        .ask(
            "signin.register",
            json!({
                "kind": "personal",
                "form": "desktop",
                "name": "Study desk",
                "room": kitchen_room.room_name,
                "capabilities": { "screen": true, "text_input": true },
            }),
        )
        .await;

    // The admin sees the new desktop in the Kitchen room.
    let devices: DevicesListed = admin.ask("devices.list", json!({})).await;
    let stored = devices
        .devices
        .iter()
        .find(|device| device.device == granted.device)
        .expect("the granted desktop is listed");
    assert_eq!(stored.room_name.as_deref(), Some("Kitchen"));

    server.shutdown().await;
}
