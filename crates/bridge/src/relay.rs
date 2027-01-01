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

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::channel::oneshot;
use futures::future::{Either, select};
use futures::{FutureExt, StreamExt};
use futures_timer::Delay;
use heem_core::ports::Stream;
use heem_core::ports::network::{Connection, Frame, Network};
use heem_core::ports::storage::{KeptSignIn, LastPageStore, SignInStore};
use heem_core::ports::{PortError, PortErrorKind, SendOutsideWasm, SyncOutsideWasm};
use heem_core::sync::SyncClient;
use heem_protocol::admin_confirmation::{
    AdminConfirmationAccepted, AdminConfirmationCheckCode, AdminConfirmationNeeded,
    AdminConfirmationRequestCode,
};
use heem_protocol::call::{EndCall, MuteCall, StartCall};
use heem_protocol::device_copy::{DeviceEnrolment, DeviceEnrolmentChanged, DeviceEnrolmentRead};
use heem_protocol::devices::{DeviceDone, RevokeDevice};
use heem_protocol::email::{EmailReplyOutcome, EmailReplyResult, EmailReplySend};
use heem_protocol::enrolment::EnrolmentState;
use heem_protocol::google_sign_in::{
    GoogleSignInCancel, GoogleSignInCheck, GoogleSignInStart, SignInMethodsRead,
};
use heem_protocol::ids::{ChangeId, Credential, DeviceId};
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationAnswerNotSent, NotificationsReceived,
};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::rooms::ListRooms;
use heem_protocol::session::{
    Capabilities, Connect, ConnectFailed, ConnectFailure, ForgetSignIn, Hello, KeepSignInAgain,
    PROTOCOL_VERSION, PageLocation, SessionRetry, Welcome,
};
use heem_protocol::signin::{
    Granted, Register, SignInCode, SignInEmail, SignInInvite, SignInNotSaved, WaitingForApproval,
};
use heem_protocol::sync::{Change, Events, Followed, Push, PushResult, RefusedChange};
use heem_protocol::voice::Closed;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};

use crate::{Core, Ui};

/// Told which server the UI asked for, before the relay connects.
pub trait ConnectHook: Fn(&Connect) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(&Connect) + SendOutsideWasm + SyncOutsideWasm + 'static> ConnectHook for T {}

/// Told every credential the server grants.
pub trait CredentialHook: Fn(&Credential) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(&Credential) + SendOutsideWasm + SyncOutsideWasm + 'static> CredentialHook for T {}

/// Told when a call of this app starts (true) and when it is over (false).
pub trait CallHook: Fn(bool) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(bool) + SendOutsideWasm + SyncOutsideWasm + 'static> CallHook for T {}

/// Told when the start of a call of this app went out.
pub trait CallStartHook: Fn() + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn() + SendOutsideWasm + SyncOutsideWasm + 'static> CallStartHook for T {}

/// Gives the verified key fingerprint of the connection the network made last.
pub trait KeyHook: Fn() -> Option<String> + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn() -> Option<String> + SendOutsideWasm + SyncOutsideWasm + 'static> KeyHook for T {}

/// Told the text of every message from the server.
pub trait ServerMessageHook: Fn(&str) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(&str) + SendOutsideWasm + SyncOutsideWasm + 'static> ServerMessageHook for T {}

/// Told every binary frame from the server.
pub trait BinaryHook: Fn(Vec<u8>) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(Vec<u8>) + SendOutsideWasm + SyncOutsideWasm + 'static> BinaryHook for T {}

/// Told what happens to a connection.
pub trait SessionHook: Fn(SessionEvent) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(SessionEvent) + SendOutsideWasm + SyncOutsideWasm + 'static> SessionHook for T {}

/// Asked about a sign-in grant: whether the host agrees with it.
pub trait GrantGate:
    Fn(&KeptSignIn, &Granted) -> bool + SendOutsideWasm + SyncOutsideWasm + 'static
{
}
impl<T: Fn(&KeptSignIn, &Granted) -> bool + SendOutsideWasm + SyncOutsideWasm + 'static> GrantGate
    for T
{
}

/// Told what the server answered to this device's own removal.
pub trait RemovalHook: Fn(OwnRemoval) + SendOutsideWasm + SyncOutsideWasm + 'static {}
impl<T: Fn(OwnRemoval) + SendOutsideWasm + SyncOutsideWasm + 'static> RemovalHook for T {}

/// Says whether this program may still connect. In a browser a tab may not once
/// a newer tab has the saved copy.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait ConnectCheck: SendOutsideWasm + SyncOutsideWasm {
    /// False: never again.
    async fn may_connect(&self) -> bool;
}

/// What the host answers to a `device_copy.*` message of the UI.
pub struct DeviceCopyReply {
    /// The type of the answer, such as `device_copy.settings`.
    pub kind: String,
    /// The fields of the answer.
    pub body: serde_json::Value,
}

impl DeviceCopyReply {
    /// An answer made of this message.
    pub fn of<M: Message>(message: &M) -> Option<Self> {
        Some(Self {
            kind: M::TYPE.to_owned(),
            body: serde_json::to_value(message).ok()?,
        })
    }
}

/// The host's part of the `device_copy.*` messages: it answers them from the
/// copy of the household's data the device keeps. They never go to the server,
/// and they are answered while offline.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait DeviceCopyHost: SendOutsideWasm + SyncOutsideWasm {
    /// Answer one `device_copy.*` message. None: nothing to answer.
    async fn answer(&self, message: &Envelope) -> Option<DeviceCopyReply>;

    /// The sign-in was forgotten and the stores are emptied: drop what the host
    /// keeps in memory for it.
    async fn sign_in_forgotten(&self) {}

    /// A connection signed in, and the sign-in is kept. Told before anything is
    /// sent on it, so also when the connection is lost right after.
    fn sign_in_kept(&self) {}

    /// A connection signed in and sync started on it. This is told also when
    /// the server then sends no events, so the host can reconcile what it keeps
    /// and retry work the previous connection left unfinished.
    async fn sign_in_connected(&self) {}

    /// The device's sync has handled one message of the server (`sync.events`
    /// or `sync.push_result`): its events are saved and its outbox is settled.
    /// Also `sync.followed`, when every page before it was saved.
    /// `refused` holds the changes a push result refused, as they were in the
    /// outbox before it removed them.
    async fn sync_handled(&self, _message: &Envelope, _refused: &[(Change, RefusedChange)]) {}

    /// Events of this connection could not be saved or read: the copy misses
    /// them, and does not follow home until the next connection.
    fn events_missed(&self) {}
}

#[derive(Default)]
struct SyncRun {
    /// Sync has started on this connection (it is signed in).
    started: bool,
    /// The sign-in was forgotten: sync handles nothing more on this connection.
    stopped: bool,
    /// A page of events could not be read or saved. No later one is saved on
    /// this connection, so the read position never passes the gap and the next
    /// connection fetches from it on. The outbox goes on.
    has_gap: bool,
    /// A page is being saved: set still when the connection ended in between.
    saving_events: bool,
    /// Outbox checks that have passed with the gap.
    gap_steps: u32,
    /// `sync.followed` has come.
    is_followed: bool,
    /// Outbox checks since the follow or the last page, while no
    /// `sync.followed` has come.
    quiet_steps: u32,
    /// The sign-in generation when the connection began. A later
    /// `ForgetSignIn` changes it, and sync then handles nothing more.
    generation: u64,
    /// The pushes sent on this connection that no answer has settled yet, by
    /// their wire id. A change is in flight while one of them holds it, and
    /// the periodic outbox check does not send it again.
    pushes: HashMap<MessageId, SentPush>,
    /// Outbox checks left before the outbox is sent again, after the server
    /// denied a whole push.
    retry_wait_steps: u32,
}

impl SyncRun {
    /// Whether a sent push that is not answered yet holds this change.
    fn in_flight(&self, change: &ChangeId) -> bool {
        self.pushes
            .values()
            .any(|push| push.change_ids.contains(change))
    }
}

/// A push sent on the connection that waits for its answer.
struct SentPush {
    /// The changes it carried that no push result has answered yet.
    change_ids: Vec<ChangeId>,
    /// Outbox checks that have passed since it was sent.
    waited_steps: u32,
}

/// How often the relay looks for new changes in the outbox while connected.
const OUTBOX_CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// The wait before the first try to reconnect to the signed-in server. It
/// doubles on each failed try, and starts again after a connection got ready.
const RECONNECT_FIRST_WAIT: Duration = Duration::from_secs(1);

/// The longest wait between tries to reconnect to the signed-in server.
const RECONNECT_LONGEST_WAIT: Duration = Duration::from_secs(30);

/// How many outbox checks (about 10 s) a push waits for its result. Then its
/// changes are sent again; their change ids make the resend idempotent on the
/// server. Steps are counted, not wall time, so it works the same on wasm.
const PUSH_ANSWER_WAIT_STEPS: u32 = 10;

/// How many outbox checks (about 10 s) the relay waits after the server
/// denied a whole push before it sends the outbox again.
const PUSH_RETRY_WAIT_STEPS: u32 = 10;

/// How many outbox checks (about a minute) a connection with a gap goes on
/// before the relay ends it, to follow again from the saved position. So a
/// storage that stays broken gives one new connection a minute at most.
const GAP_RECONNECT_WAIT_STEPS: u32 = 60;

#[derive(Default)]
struct State {
    /// Goes up on every `ForgetSignIn`, so a running sync can see it.
    sign_in_generation: u64,
    /// The open connection, once the hello is sent and the queue is flushed.
    ready: Option<Arc<dyn Connection>>,
    /// True once the server has signed this device in on the open connection
    /// (a welcome that names the device, or a grant). Binary frames go out
    /// only then. Cleared whenever the connection ends or is replaced.
    signed_in: bool,
    /// The connection waits for a sign-in that the host's gate has to agree
    /// to: only [`PAIRING_TYPES`] go out. Never without a gate.
    pairing: bool,
    /// The number of the open connection, set with `ready`.
    session: Option<SessionId>,
    /// The `wss` URL of the last connection the server signed in. After a
    /// lost connection `run` dials it again. An explicit `session.connect`
    /// and `ForgetSignIn` clear it, so a server never signed in is not retried.
    retry_url: Option<String>,
    /// Ends the wait before the next try. It is there only while `run` waits,
    /// so a `session.retry` at any other time does nothing and is not kept.
    retry_now: Option<oneshot::Sender<()>>,
    /// Has `run` drop the attempt it is busy with for a new one, once.
    drop_attempt: Option<oneshot::Sender<()>>,
    /// How many session numbers were issued: the next one is this plus one.
    sessions_issued: u64,
    /// The server signed this device in since `run` last looked: it resets
    /// the reconnect wait. A server that only accepts the hello does not. With
    /// `retries_start_address` a welcome is enough: the set-up runs before any
    /// sign-in.
    resets_wait: bool,
    /// Envelopes from the UI that wait for the connection of the newest
    /// attempt (`attempt`). They are kept only while a connection is being
    /// made (`connecting`) and dropped when it fails. Each `session.connect`
    /// starts a new attempt and empties this queue, so an older attempt that
    /// is still dialing never gets what was meant for a newer one.
    waiting: Vec<Envelope>,
    /// The number of the newest connection attempt. An attempt with an
    /// older number has been replaced and must not touch the queue.
    attempt: u64,
    /// True from a connect request until the connection fails or drops.
    /// UI envelopes with no connection and no connect under way are dropped.
    connecting: bool,
    /// The host refused a sign-in grant: `run` ends and never starts again.
    halted: bool,
    /// The host's check said that this program may not connect any more: `run`
    /// ends for good, and the UI is still answered from the device's copy.
    may_not_connect: bool,
    /// A sign-in the server granted and the store did not take, with a relay
    /// that [holds](RelayCore::holding_unkept_grants) those.
    unkept_grant: Option<UnkeptGrant>,
    /// The same grant once it was kept after all. The open connection takes it,
    /// and goes on as after any grant.
    grant_kept_late: Option<Envelope>,
    /// Counts the ids of messages on the wire.
    wire_ids: MessageIds,
    /// The UI's id for each wire id the relay sent.
    ui_ids: HashMap<MessageId, MessageId>,
    /// The credential of each server (by its `wss` URL) with the key
    /// fingerprint it was granted under, for a later hello to that same
    /// server. It is sent only when the connection's verified key is that one.
    credentials: HashMap<String, (Option<String>, Credential)>,
    /// The verified key of the connection just made. None: the host gives none.
    connection_key: Option<Arc<dyn KeyHook>>,
    on_connect: Option<Arc<dyn ConnectHook>>,
    on_credential: Option<Arc<dyn CredentialHook>>,
    /// The last `enrolment.state` the server sent. Kept in memory only; the
    /// server sends it again on connect. Forgotten with the sign-in.
    enrolment: Option<EnrolmentState>,
    /// The device the open connection is signed in as.
    own_device: Option<DeviceId>,
    /// The wire id of a `devices.revoke` for that device that waits for its
    /// answer. Both are forgotten when the connection ends.
    own_revoke: Option<MessageId>,
    /// The wire id of the newest `admin_confirmation.check_code` of this
    /// connection that waits for its answer. Forgotten with the connection.
    own_code_check: Option<MessageId>,
    /// The wire id of the `call.start` of the call that is on. None: no call.
    own_call: Option<MessageId>,
    /// The `call.start` has its number but may not have gone out yet.
    call_start_going_out: bool,
    /// The host ended the call meanwhile: its `call.end` follows the start.
    end_call_after_start: bool,
    on_call_start_sent: Option<Arc<dyn CallStartHook>>,
    on_call: Option<Arc<dyn CallHook>>,
}

/// A sign-in grant that is not in the store.
#[derive(Clone)]
struct UnkeptGrant {
    sign_in: KeptSignIn,
    /// The `signin.granted` of the server.
    grant: Envelope,
}

/// What came of a new try to keep a grant that is held.
enum KeptAgain {
    Kept(Envelope),
    NotStored,
    /// None is held, or a newer one took its place.
    NoneHeld,
}

/// What a device sends to be signed in (`pairing.md`, "The messages").
const PAIRING_TYPES: [&str; 12] = [
    SignInEmail::TYPE,
    SignInCode::TYPE,
    SignInInvite::TYPE,
    SignInMethodsRead::TYPE,
    GoogleSignInStart::TYPE,
    GoogleSignInCheck::TYPE,
    GoogleSignInCancel::TYPE,
    heem_protocol::signin::AskToJoin::TYPE,
    heem_protocol::signin::ListExistingDevices::TYPE,
    Register::TYPE,
    heem_protocol::signin::Withdraw::TYPE,
    ListRooms::TYPE,
];

/// The kept voice state is changed and read only under the `state` lock, and
/// what that decides is queued for the UI under it too: storing, clearing,
/// reading and their notices keep one order. The lock is short and never
/// held across an await or the listener; the caller calls `Ui::flush` after.
impl State {
    /// Whether a message of this type may go out on the open connection now.
    fn may_send(&self, kind: &str) -> bool {
        !self.pairing || PAIRING_TYPES.contains(&kind)
    }

    /// The connection ended or was replaced: its answers will not come.
    fn forget_own_device(&mut self) {
        self.own_device = None;
        self.own_revoke = None;
        self.own_code_check = None;
    }

    /// A `call.start` goes out with this wire id. The host is told under the
    /// lock, so a start and an end keep their order.
    fn call_started(&mut self, wire: MessageId) {
        self.call_start_going_out = true;
        self.end_call_after_start = false;
        let was_on = self.own_call.replace(wire).is_some();
        if !was_on && let Some(hook) = &self.on_call {
            hook(true);
        }
    }

    /// The call is over, whoever ended it. False when there was none.
    fn call_over(&mut self) -> bool {
        let was_on = self.own_call.take().is_some();
        if was_on && let Some(hook) = &self.on_call {
            hook(false);
        }
        was_on
    }

    /// Keep a newer voice state, queue its frame and the notice.
    fn keep_enrolment(&mut self, enrolment: EnrolmentState, frame: &Envelope, ui: &Ui) {
        self.enrolment = Some(enrolment);
        ui.enqueue(frame);
        self.queue_enrolment_changed(ui);
    }

    /// Forget the kept voice state, and queue a notice when there was one.
    fn clear_enrolment(&mut self, ui: &Ui) {
        if self.enrolment.take().is_some() {
            self.queue_enrolment_changed(ui);
        }
    }

    /// Queue the answer to a `device_copy.enrolment_read`.
    fn answer_enrolment(&mut self, re: MessageId, ui: &Ui) {
        let state = self.enrolment.clone();
        if let Ok(answer) = Envelope::reply(self.wire_ids.next(), re, &DeviceEnrolment { state }) {
            ui.enqueue(&answer);
        }
    }

    /// Tell the UI the kept voice state changed: it reads it again.
    fn queue_enrolment_changed(&mut self, ui: &Ui) {
        if let Ok(changed) = Envelope::new(self.wire_ids.next(), &DeviceEnrolmentChanged {}) {
            ui.enqueue(&changed);
        }
    }
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The device the server signed in: of a welcome that names it, or of the
/// sign-in grant. None for any other message.
fn signed_in_device(envelope: &Envelope) -> Option<DeviceId> {
    match envelope.decode::<Welcome>() {
        Some(Ok(welcome)) => welcome.device,
        _ => match envelope.decode::<Granted>() {
            Some(Ok(granted)) => Some(granted.device),
            _ => None,
        },
    }
}

/// Whether a welcome or sign-in grant names a person. A household device has none.
fn names_a_person(envelope: &Envelope) -> bool {
    match envelope.decode::<Welcome>() {
        Some(Ok(welcome)) => welcome.person.is_some(),
        _ => matches!(envelope.decode::<Granted>(), Some(Ok(granted)) if granted.person.is_some()),
    }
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
    /// Try `address` again also when it has not signed this device in.
    retries_start_address: bool,
    state: Arc<Mutex<State>>,
    /// Where the sign-in is kept, when the host gives a store.
    sign_in_store: Option<Arc<dyn SignInStore>>,
    /// Where the page location is kept, when the host gives a store.
    last_page_store: Option<Arc<dyn LastPageStore>>,
    /// The device's side of sync, when the host gives one.
    sync: Option<Arc<SyncClient>>,
    /// Answers the UI's `device_copy.*` messages, when the host gives one.
    device_copy: Option<Arc<dyn DeviceCopyHost>>,
    /// Taken around saving synced events and around a forget, so a late
    /// batch cannot be saved after the stores were wiped.
    sync_writes: futures::lock::Mutex<()>,
    /// Asked before anything of a sign-in grant is kept or told.
    grant_gate: Option<Arc<dyn GrantGate>>,
    /// Asked before each connection attempt, and before its hello.
    connect_check: Option<Arc<dyn ConnectCheck>>,
    /// See [`holding_unkept_grants`](Self::holding_unkept_grants).
    holds_unkept_grants: bool,
    /// Told the text of every message from the server, before it is forwarded.
    server_message_observer: Option<ServerMessageObserver>,
    /// Told every binary frame from the server, such as speech audio.
    binary_observer: Option<BinaryObserver>,
    /// Told when a connection that was opened has ended.
    session_observer: Option<SessionObserver>,
    /// Told what the server answered to this device's own removal.
    removal_observer: Option<RemovalObserver>,
    /// Told whether the device the server signed in has a person.
    sign_in_observer: Option<SignInObserver>,
    refused_sign_in_observer: Option<RefusedSignInObserver>,
    /// Told of this app's checks of an admin's code and of an accepted one.
    code_check_observer: Option<CodeCheckObserver>,
    /// Told each time a pause before the next try begins.
    pause_observer: Option<PauseObserver>,
    /// Held while a pause is set up and told, and by `retry_now`: a pause is
    /// told before it can be ended.
    pause_told: Mutex<()>,
    /// What the hello says this device can do.
    capabilities: Capabilities,
    /// Adjusts the capabilities each time a hello is sent, from the host's
    /// current state, such as who is signed in.
    capabilities_resolver: Option<CapabilitiesResolver>,
    /// How often the outbox is checked while connected.
    outbox_interval: Duration,
    connect_requests: UnboundedSender<Request>,
    connect_inbox: Mutex<Option<UnboundedReceiver<Request>>>,
}

/// Adjusts the capabilities of a hello from the host's current state.
type CapabilitiesResolver = Arc<dyn Fn(Capabilities) -> Capabilities + Send + Sync>;

/// What the host does with the text of a message from the server.
type ServerMessageObserver = Arc<dyn ServerMessageHook>;

/// What the host does with a binary frame from the server.
type BinaryObserver = Arc<dyn BinaryHook>;

/// What the host does when a connection ends.
type SessionObserver = Arc<dyn SessionHook>;

/// What the host does with what the server answered to this device's removal.
type RemovalObserver = Arc<dyn RemovalHook>;

/// What the host does with whether a signed-in device has a person.
type SignInObserver = Arc<dyn Fn(bool) + Send + Sync>;

/// What the host does when the server no longer knows this device's sign-in.
type RefusedSignInObserver = Arc<dyn Fn() + Send + Sync>;

/// What the host does with this app's checks of an admin's code.
type CodeCheckObserver = Arc<dyn Fn(OwnCodeCheck) + Send + Sync>;

/// What the host does when a pause before the next try begins.
type PauseObserver = Arc<dyn Fn() + Send + Sync>;

/// How the relay stands with the server this device is signed in to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Connected and signed in. `in_call`: a call of this app is on.
    SignedIn { in_call: bool },
    /// Not connected; it is trying, or waits before the next try.
    Trying,
    /// There is no server this device is signed in to, as in the set-up.
    NoSignIn,
}

/// What kept a connection from being made, from the kind of the network's error.
fn connect_failure(error: &PortError) -> ConnectFailure {
    match error.kind {
        PortErrorKind::Unavailable | PortErrorKind::TimedOut => ConnectFailure::Unreachable,
        PortErrorKind::NotFound => ConnectFailure::NotHeem,
        PortErrorKind::Refused => ConnectFailure::OtherServer,
        PortErrorKind::Older => ConnectFailure::OlderServer,
        PortErrorKind::Other => ConnectFailure::AddressInvalid,
    }
}

/// What happened with this app's own `admin_confirmation.check_code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnCodeCheck {
    /// A new check goes out: an earlier yes no longer counts.
    Sent,
    /// The server answered `admin_confirmation.accepted`, with a body that
    /// decodes, to the newest check, on the connection that sent it.
    Accepted,
}

/// What the server answered to this device's own `devices.revoke`. A reply is
/// an answer only when it is one of the types below and its body decodes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum OwnRemoval {
    /// No answer: the device signed in, a removal was just sent, or the reply
    /// to it was of another type or had a broken body.
    #[default]
    Unanswered,
    /// `devices.done`.
    Removed,
    /// `admin_confirmation.needed`: nothing was done.
    ConfirmationNeeded,
    /// `permission.denied`.
    Refused,
}

impl OwnRemoval {
    /// The answer a reply to the removal carries, if it is one.
    fn of_reply(reply: &Envelope) -> Option<Self> {
        if let Some(Ok(_)) = reply.decode::<DeviceDone>() {
            Some(Self::Removed)
        } else if let Some(Ok(_)) = reply.decode::<AdminConfirmationNeeded>() {
            Some(Self::ConfirmationNeeded)
        } else if let Some(Ok(_)) = reply.decode::<PermissionDenied>() {
            Some(Self::Refused)
        } else {
            None
        }
    }
}

/// The number the relay gives each connection it opens. It is new on every
/// connection, so a host can tell an old connection's items from a new one's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionId(pub u64);

/// What happened to a connection, for the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// A connection became ready. The handle is bound to that connection.
    Started(SessionSender),
    /// The server signed the device in on this connection.
    SignedIn(SessionId),
    /// A connection that had been opened ended: it dropped, was closed,
    /// failed after the hello, or was replaced by a connect to another server.
    Ended(SessionId),
}

/// Sends on one connection of the relay, as long as it is the ready one.
#[derive(Clone)]
pub struct SessionSender {
    state: Arc<Mutex<State>>,
    connection: Arc<dyn Connection>,
    session: SessionId,
}

impl std::fmt::Debug for SessionSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionSender")
            .field("session", &self.session)
            .finish()
    }
}

/// Two handles are equal when they are bound to the same connection number.
impl PartialEq for SessionSender {
    fn eq(&self, other: &Self) -> bool {
        self.session == other.session
    }
}

impl Eq for SessionSender {}

impl SessionSender {
    /// A handle on `connection`, ready and signed in, for tests of the host.
    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn for_test(connection: Arc<dyn Connection>) -> Self {
        let session = SessionId(1);
        let state = State {
            ready: Some(connection.clone()),
            session: Some(session),
            signed_in: true,
            ..State::default()
        };
        Self {
            state: Arc::new(Mutex::new(state)),
            connection,
            session,
        }
    }

    /// Whether the connection is still the relay's ready one.
    fn is_ready(&self, state: &State) -> bool {
        state.session == Some(self.session)
            && (state.ready.as_ref()).is_some_and(|ready| Arc::ptr_eq(ready, &self.connection))
    }

    /// Whether this is still the open connection of the relay.
    pub fn is_open(&self) -> bool {
        self.is_ready(&lock(&self.state))
    }

    /// Send a binary frame. False when the connection is no longer the ready
    /// one, the device is not signed in on it, or the send failed.
    pub async fn send_binary(&self, bytes: Vec<u8>) -> bool {
        {
            let state = lock(&self.state);
            if !state.signed_in || !self.is_ready(&state) {
                return false;
            }
        }
        self.connection.send(Frame::Binary(bytes)).await.is_ok()
    }

    /// End this session: close its connection when it is still the ready one.
    /// The relay then ends the session as for any lost connection, and
    /// retries the last signed-in server. Does nothing for an older session.
    /// Closing is bounded, so a stalled write cannot hold it.
    pub async fn end_session(&self) {
        if self.is_ready(&lock(&self.state)) {
            close_in_time(&*self.connection).await;
        }
    }

    /// Send a message with a new wire id. False when the connection is no
    /// longer the ready one, or the send failed.
    pub async fn send_message<M: Message>(&self, message: &M) -> bool {
        self.send_message_with_id(message).await.is_some()
    }

    /// The connection this handle is bound to, as [`SessionEvent::Ended`]
    /// names it.
    pub fn session(&self) -> SessionId {
        self.session
    }

    /// Send a message only when the device is signed in on this connection.
    /// `before_send` gets its wire id before it goes out, so no answer (its
    /// `re`) can come before the caller notes it. False when nothing was sent.
    pub async fn send_signed_in<M: Message>(
        &self,
        message: &M,
        before_send: impl FnOnce(MessageId),
    ) -> bool {
        let id = {
            let mut state = lock(&self.state);
            if !state.signed_in || !self.is_ready(&state) {
                return false;
            }
            state.wire_ids.next()
        };
        let Some(text) = Envelope::new(id, message)
            .ok()
            .and_then(|e| e.to_json().ok())
        else {
            return false;
        };
        before_send(id);
        self.connection.send(Frame::Text(text)).await.is_ok()
    }

    /// Like [`Self::send_message`], and the wire id the message went out with,
    /// so the answer (its `re`) can be matched to it. None when it was not sent.
    pub async fn send_message_with_id<M: Message>(&self, message: &M) -> Option<MessageId> {
        let id = {
            let mut state = lock(&self.state);
            if !self.is_ready(&state) || !state.may_send(M::TYPE) {
                return None;
            }
            state.wire_ids.next()
        };
        let text = Envelope::new(id, message)
            .ok()
            .and_then(|e| e.to_json().ok())?;
        self.connection.send(Frame::Text(text)).await.ok()?;
        Some(id)
    }
}

/// A `session.connect` of the UI: its id, the server, and its attempt number.
type Request = (MessageId, Connect, u64);

/// A server to connect to: its `wss` URL, the id of the UI's
/// `session.connect` that asked for it (none for a start address), and the
/// number of the attempt.
type Target = (String, Option<MessageId>, u64);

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
            retries_start_address: false,
            state: Arc::new(Mutex::new(State {
                connecting: true,
                ..State::default()
            })),
            sign_in_store: None,
            last_page_store: None,
            sync: None,
            device_copy: None,
            sync_writes: futures::lock::Mutex::new(()),
            grant_gate: None,
            connect_check: None,
            holds_unkept_grants: false,
            server_message_observer: None,
            binary_observer: None,
            session_observer: None,
            removal_observer: None,
            sign_in_observer: None,
            refused_sign_in_observer: None,
            code_check_observer: None,
            pause_observer: None,
            pause_told: Mutex::new(()),
            capabilities: Capabilities {
                screen: true,
                text_input: true,
                ..Capabilities::default()
            },
            capabilities_resolver: None,
            outbox_interval: OUTBOX_CHECK_INTERVAL,
            connect_requests,
            connect_inbox: Mutex::new(Some(inbox)),
        }
    }

    /// Keep the sign-in and the UI's page location in these stores. `run`
    /// loads them at its start, and sends the page location to the UI first.
    pub fn with_stores(
        mut self,
        sign_in: Arc<dyn SignInStore>,
        last_page: Arc<dyn LastPageStore>,
    ) -> Self {
        self.sign_in_store = Some(sign_in);
        self.last_page_store = Some(last_page);
        self
    }

    /// Run the device's side of sync on every connection: after the welcome
    /// send the follow and the push, save the server's events and answer them
    /// with a read-to, and settle the outbox on a push result. The sync
    /// messages still reach the UI. Without it the relay does no sync.
    pub fn with_sync(mut self, sync: SyncClient) -> Self {
        self.sync = Some(Arc::new(sync));
        self
    }

    /// Let `host` answer the UI's `device_copy.*` messages. Without a host the
    /// relay drops them; with or without, they never go to the server.
    pub fn with_device_copy(mut self, host: Arc<dyn DeviceCopyHost>) -> Self {
        self.device_copy = Some(host);
        self
    }

    /// Send the UI a message of the host's own (a notice such as
    /// `device_copy.timers_changed`), with a new wire id.
    pub fn tell_ui<M: Message>(&self, ui: &Ui, message: &M) {
        let id = lock(&self.state).wire_ids.next();
        if let Ok(envelope) = Envelope::new(id, message) {
            let _ = ui.forward(&envelope);
        }
    }

    /// Ask `gate` about every sign-in grant, with what would be kept of it,
    /// before the credential is kept and before any observer or the UI hears of
    /// it. True: go on. False: the connection is closed, the UI gets nothing
    /// more, and [`run`](Self::run) returns for good; the host restarts the
    /// app. With a gate only the messages of the pairing go out before a
    /// sign-in, and the UI hears nothing while the gate decides.
    pub fn with_grant_gate(mut self, gate: impl GrantGate) -> Self {
        self.grant_gate = Some(Arc::new(gate));
        self
    }

    /// Ask `check` before each connection attempt, and again before the hello
    /// goes out on it. After a no the relay never connects again, and
    /// [`run`](Self::run) returns for good. The UI hears that the connection
    /// failed, and is still answered from the device's own copy.
    pub fn with_connect_check(mut self, check: Arc<dyn ConnectCheck>) -> Self {
        self.connect_check = Some(check);
        self
    }

    /// Hold a sign-in grant that the store did not take. The UI then gets
    /// `signin.not_saved` in its place and nothing is synced, until it asks with
    /// `session.keep_sign_in_again`, or home names the device again, and the
    /// store takes it. For a UI that knows those messages. Without this the UI
    /// gets the grant all the same, and only the sync does not start.
    pub fn holding_unkept_grants(mut self) -> Self {
        self.holds_unkept_grants = true;
        self
    }

    /// Call `observer` with the text of every message from the server, before
    /// the relay forwards it. The host uses it to act on a message type the
    /// page does not handle. It must not block.
    pub fn with_server_message_observer(mut self, observer: impl ServerMessageHook) -> Self {
        self.server_message_observer = Some(Arc::new(observer));
        self
    }

    /// Call `observer` with every binary frame from the server, instead of
    /// dropping it. It must not block.
    pub fn with_binary_observer(mut self, observer: impl BinaryHook) -> Self {
        self.binary_observer = Some(Arc::new(observer));
        self
    }

    /// Call `observer` once each time a connection that had been opened
    /// ends. It must not block.
    pub fn with_session_observer(mut self, observer: impl SessionHook) -> Self {
        self.session_observer = Some(Arc::new(observer));
        self
    }

    /// Call `observer` with what the server answers to a `devices.revoke` of
    /// this very device, on the connection that sent it, and with
    /// [`OwnRemoval::Unanswered`] at each sign-in and as such a removal is
    /// sent. It must not block.
    pub fn with_removal_observer(mut self, observer: impl RemovalHook) -> Self {
        self.removal_observer = Some(Arc::new(observer));
        self
    }

    /// Call `observer` at each welcome or grant that signs this device in,
    /// before the UI hears it, with whether it names a person. It must not block.
    pub fn with_sign_in_observer(
        mut self,
        observer: impl Fn(bool) + Send + Sync + 'static,
    ) -> Self {
        self.sign_in_observer = Some(Arc::new(observer));
        self
    }

    /// Call `observer` when the server answers a hello that carried this
    /// device's credential with a welcome that names no device: it looked the
    /// credential up and does not know it, such as after an admin removed the
    /// device. A welcome to a hello without a credential says nothing. It must
    /// not block.
    pub fn with_refused_sign_in_observer(
        mut self,
        observer: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        self.refused_sign_in_observer = Some(Arc::new(observer));
        self
    }

    /// Call `observer` as this app sends a check of an admin's code, and when
    /// the server accepts it. It runs under the relay's lock, so the two keep
    /// their order: it must not block, nor call the relay.
    pub fn with_code_check_observer(
        mut self,
        observer: impl Fn(OwnCodeCheck) + Send + Sync + 'static,
    ) -> Self {
        self.code_check_observer = Some(Arc::new(observer));
        self
    }

    /// Call `observer` each time a pause before the next try begins: an
    /// attempt has failed or a connection was lost. [`retry_now`](Self::retry_now)
    /// can end that pause by then. It must not block, nor call `retry_now`.
    pub fn with_pause_observer(mut self, observer: impl Fn() + Send + Sync + 'static) -> Self {
        self.pause_observer = Some(Arc::new(observer));
        self
    }

    /// End the pause before the next try, so that a new attempt starts at
    /// once. True only when there was a pause to end.
    pub fn retry_now(&self) -> bool {
        let _told = lock(&self.pause_told);
        let retry_now = lock(&self.state).retry_now.take();
        retry_now.is_some_and(|retry_now| retry_now.send(()).is_ok())
    }

    /// Start a new attempt at once: end the pause, or drop the attempt that
    /// has not signed in yet, such as one that hangs. A connection that is
    /// signed in, also one that signs in just now, stays. True when a new
    /// attempt was asked for.
    pub fn start_afresh(&self) -> bool {
        if self.retry_now() {
            return true;
        }
        let drop_attempt = {
            let mut state = lock(&self.state);
            if state.signed_in {
                return false;
            }
            state.drop_attempt.take()
        };
        drop_attempt.is_some_and(|drop_attempt| drop_attempt.send(()).is_ok())
    }

    /// How the relay stands with the server this device is signed in to, for a
    /// host that looks for a better way there.
    pub fn standing(&self) -> Standing {
        let state = lock(&self.state);
        if state.signed_in {
            Standing::SignedIn {
                in_call: state.own_call.is_some(),
            }
        } else if state.retry_url.is_some() {
            Standing::Trying
        } else {
            Standing::NoSignIn
        }
    }

    /// Whether this attempt is still the newest and has not signed in.
    fn may_drop(&self, attempt: u64) -> bool {
        let state = lock(&self.state);
        state.attempt == attempt && !state.signed_in && !state.halted
    }

    /// One attempt as [`session`](Self::session), which `start_afresh` can end.
    /// Then it gives the same server again, for the new attempt.
    async fn session_or_afresh(
        &self,
        target: Target,
        ui: &Ui,
        inbox: &mut UnboundedReceiver<Request>,
    ) -> Option<Target> {
        let (url, connect_id, attempt) = target.clone();
        let (drop_attempt, mut drop_asked) = oneshot::channel();
        lock(&self.state).drop_attempt = Some(drop_attempt);
        let ended = {
            let session = std::pin::pin!(self.session(target, ui, inbox));
            match select(session, &mut drop_asked).await {
                Either::Left((next, _)) => Some(next),
                Either::Right((Ok(()), _)) if self.may_drop(attempt) => None,
                // It signed in just now, or was replaced: it goes on.
                Either::Right((_, session)) => Some(session.await),
            }
        };
        lock(&self.state).drop_attempt = None;
        match ended {
            // It failed by itself just as a new one was asked for.
            Some(None) if matches!(drop_asked.try_recv(), Ok(Some(()))) => {}
            Some(next) => return next,
            None => {
                let (session, connection) = {
                    let mut state = lock(&self.state);
                    (state.session.take(), state.ready.take())
                };
                if let Some(session) = session {
                    self.tell_host(SessionEvent::Ended(session));
                }
                if let Some(connection) = connection {
                    // The first poll sends the close; the new attempt does not
                    // wait for the rest.
                    let _ = connection.close().now_or_never();
                }
                let reason = "a new attempt was started".to_owned();
                self.connect_failed(ui, connect_id, attempt, reason);
            }
        }
        let mut state = lock(&self.state);
        if state.attempt != attempt || state.halted {
            return None;
        }
        state.connecting = true;
        Some((url, None, attempt))
    }

    fn tell_code_check(&self, check: OwnCodeCheck) {
        if let Some(observer) = &self.code_check_observer {
            observer(check);
        }
    }

    fn tell_removal(&self, removal: OwnRemoval) {
        if let Some(observer) = &self.removal_observer {
            observer(removal);
        }
    }

    /// Tell the host what happened to a connection. A call ends with its
    /// connection.
    fn tell_host(&self, event: SessionEvent) {
        if matches!(event, SessionEvent::Ended(_)) {
            lock(&self.state).call_over();
        }
        if let Some(observer) = &self.session_observer {
            observer(event);
        }
    }

    /// Tell the host that a connection is ready.
    fn session_started(&self, connection: &Arc<dyn Connection>, session: SessionId) {
        if let Some(observer) = &self.session_observer {
            observer(SessionEvent::Started(self.sender_for(connection, session)));
        }
    }

    fn sender_for(&self, connection: &Arc<dyn Connection>, session: SessionId) -> SessionSender {
        SessionSender {
            state: Arc::clone(&self.state),
            connection: Arc::clone(connection),
            session,
        }
    }

    /// A handle bound to the connection that is ready now, or none. Its sends
    /// fail once that connection is no longer the ready one, so nothing sent
    /// through it can reach a later connection.
    pub fn session_sender(&self) -> Option<SessionSender> {
        let (connection, session) = {
            let state = lock(&self.state);
            (state.ready.clone()?, state.session?)
        };
        Some(self.sender_for(&connection, session))
    }

    /// The capabilities the hello carries. The default is a screen and text input.
    pub fn with_capabilities(mut self, capabilities: Capabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Adjusts the capabilities at every hello, so a change since the process
    /// started, such as a new sign-in, is announced on the next connection.
    pub fn with_capabilities_resolver(
        mut self,
        resolver: impl Fn(Capabilities) -> Capabilities + Send + Sync + 'static,
    ) -> Self {
        self.capabilities_resolver = Some(Arc::new(resolver));
        self
    }

    /// The capabilities the hello carries, before the resolver adjusts them,
    /// for a registration that says the same.
    pub fn capabilities(&self) -> &Capabilities {
        &self.capabilities
    }

    /// The open connection, only when it is the one numbered `session` and
    /// the device is signed in on it. The check and the taking of the
    /// connection happen under one lock, so an item made for an older
    /// connection never reaches a newer server.
    fn signed_in_connection(&self, session: SessionId) -> Option<Arc<dyn Connection>> {
        let state = lock(&self.state);
        if state.signed_in && state.session == Some(session) {
            state.ready.clone()
        } else {
            None
        }
    }

    /// Send a binary frame on connection `session`. False when that is not
    /// the open connection, the device is not signed in on it, or the send
    /// failed.
    pub async fn send_binary(&self, session: SessionId, bytes: Vec<u8>) -> bool {
        match self.signed_in_connection(session) {
            Some(connection) => connection.send(Frame::Binary(bytes)).await.is_ok(),
            None => false,
        }
    }

    /// Send a message the host made, with a new wire id, on connection
    /// `session`. False when that is not the open connection, the device is
    /// not signed in on it, or the send failed.
    pub async fn send_message_in<M: Message>(&self, session: SessionId, message: &M) -> bool {
        match self.signed_in_connection(session) {
            Some(connection) => self.send_new(&*connection, message).await.is_some(),
            None => false,
        }
    }

    /// Try the start address again after a lost connection also when it has not
    /// signed this device in. For the web admin: its page has one server, and
    /// the first set-up and the sign-in run before any sign-in.
    pub fn retrying_start_address(mut self) -> Self {
        self.retries_start_address = true;
        self
    }

    /// The server to try again after a lost connection, if any.
    fn url_to_retry(&self, state: &State) -> Option<String> {
        let start = || self.address.clone().filter(|_| self.retries_start_address);
        state.retry_url.clone().or_else(start)
    }

    /// Load the kept sign-in into the credentials, and give the kept page location.
    async fn load_kept(&self) -> Option<String> {
        if let Some(store) = &self.sign_in_store
            && let Ok(Some(kept)) = store.kept().await
        {
            lock(&self.state)
                .credentials
                .insert(kept.address, (kept.server_key_fingerprint, kept.credential));
        }
        self.last_page_store.as_ref()?.kept().await.ok()?
    }

    /// Start with a credential the host kept for the server at `address` (a
    /// `wss` URL) under the key fingerprint `pin`, so a hello to that server
    /// carries it when its verified key is `pin`. A hello to any other server,
    /// or to that address with another key, does not.
    pub fn with_credential(
        self,
        address: impl Into<String>,
        pin: Option<String>,
        credential: Credential,
    ) -> Self {
        lock(&self.state)
            .credentials
            .insert(address.into(), (pin, credential));
        self
    }

    /// Give the relay the verified key fingerprint of the connection the
    /// network made last (for the pinned network: its `pinned()`). Without it
    /// the key is taken as none.
    pub fn with_connection_key(self, key: impl KeyHook) -> Self {
        lock(&self.state).connection_key = Some(Arc::new(key));
        self
    }

    /// The verified key of the connection just made.
    fn verified_key(&self) -> Option<String> {
        let hook = lock(&self.state).connection_key.clone();
        hook.and_then(|hook| hook())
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

    /// Call `hook` with true when a call the UI starts goes out, and with
    /// false when it is over: ended here, closed or refused by the server, or
    /// lost with its connection. It runs under the relay's lock: it must not
    /// block, nor call the relay.
    pub fn on_call(&self, hook: impl CallHook) {
        lock(&self.state).on_call = Some(Arc::new(hook));
    }

    /// End the call that is on, for a host whose page went away or that was
    /// locked. Nothing is sent without one. The hook hears of the end before
    /// the server does, and the server's `voice.closed` tells the UI.
    pub async fn end_call(&self) {
        self.end(None).await;
    }

    /// End whatever conversation is open on the connection `session`: the call,
    /// or one of the wake word or the push-to-talk key, which only the server
    /// knows of. The server does nothing when none is open. False when that is
    /// not the connection that is open.
    pub async fn end_conversation(&self, session: SessionId) -> bool {
        if lock(&self.state).session != Some(session) {
            return false;
        }
        self.end(Some(session)).await;
        true
    }

    /// Ends the call that is on, or on `anything_in` whatever is open there.
    async fn end(&self, anything_in: Option<SessionId>) {
        let session = {
            let mut state = lock(&self.state);
            if !state.call_over() && anything_in.is_none() {
                return;
            }
            if state.call_start_going_out {
                state.end_call_after_start = true;
                return;
            }
            state.session
        };
        if let Some(session) = session {
            self.send_message_in(session, &EndCall {}).await;
        }
    }

    /// Tell the server that the host's microphone is muted, or is not, so that
    /// the open conversation is muted with it. The server ignores it when there
    /// is none. One task of the host sends all of them, so they keep their
    /// order; [`Self::on_call_start_sent`] says when to send it again.
    pub async fn send_microphone_muted(&self, muted: bool) {
        let session = lock(&self.state).session;
        if let Some(session) = session {
            self.send_message_in(session, &MuteCall { muted }).await;
        }
    }

    /// Call `hook` when the `call.start` of the UI went out: a mute sent from
    /// now on is of that call. It must not block.
    pub fn on_call_start_sent(&self, hook: impl CallStartHook) {
        lock(&self.state).on_call_start_sent = Some(Arc::new(hook));
    }

    /// The `call.start` went out on `connection`: the host hears of it, and an
    /// end that waited for it follows.
    async fn call_start_sent(&self, connection: &dyn Connection) {
        let (hook, end) = {
            let mut state = lock(&self.state);
            state.call_start_going_out = false;
            (
                state.on_call_start_sent.clone(),
                std::mem::take(&mut state.end_call_after_start),
            )
        };
        if let Some(hook) = hook {
            hook();
        }
        if end {
            self.send_new(connection, &EndCall {}).await;
        }
    }

    /// Tell the host about a `session.connect` and give the server to use.
    fn accept(&self, (id, connect, attempt): Request) -> Target {
        let hook = lock(&self.state).on_connect.clone();
        if let Some(hook) = hook {
            hook(&connect);
        }
        (connection_url(&connect.address), Some(id), attempt)
    }

    /// Tell the UI that a connection could not be made or was lost. It answers
    /// the `session.connect` of `connect_id`. Nothing waits for it any more.
    /// An attempt that a newer `session.connect` replaced says nothing and
    /// leaves the newer attempt's state alone.
    fn connect_failed(&self, ui: &Ui, connect_id: Option<MessageId>, attempt: u64, reason: String) {
        self.tell_connect_failed(ui, connect_id, attempt, reason, None);
    }

    /// Like [`connect_failed`](Self::connect_failed), with what kept the
    /// connection from being made.
    fn tell_connect_failed(
        &self,
        ui: &Ui,
        connect_id: Option<MessageId>,
        attempt: u64,
        reason: String,
        failure: Option<ConnectFailure>,
    ) {
        let id = {
            let mut state = lock(&self.state);
            if state.attempt != attempt {
                return;
            }
            state.ready = None;
            state.session = None;
            state.signed_in = false;
            state.forget_own_device();
            // Also for an attempt that was dropped before it had a session.
            state.call_over();
            state.connecting = false;
            state.waiting.clear();
            state.ui_ids.clear();
            state.wire_ids.next()
        };
        if let Ok(mut envelope) = Envelope::new(id, &ConnectFailed { reason, failure }) {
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
    /// to its start address. After a connection that the server signed in is
    /// lost, the relay tries that server again after a wait (1 s, doubling to
    /// 30 s, again from 1 s after the server signed the device in). A new
    /// `session.connect` replaces that server and ends the wait, and a
    /// `session.retry` ends it and tries the same server at once. A server
    /// that never signed in is not tried again, except the start address after
    /// [`retrying_start_address`](Self::retrying_start_address).
    pub async fn run(&self, ui: Ui) {
        let Some(mut inbox) = lock(&self.connect_inbox).take() else {
            return;
        };
        if let Some(location) = self.load_kept().await {
            let id = lock(&self.state).wire_ids.next();
            if let Ok(envelope) = Envelope::new(id, &PageLocation { location }) {
                let _ = ui.forward(&envelope);
            }
        }
        // A device already signed in to its start server is retried even when
        // the very first dial fails (the phone boots before Wi-Fi).
        if let Some(address) = &self.address {
            let mut state = lock(&self.state);
            if state.credentials.contains_key(address) {
                state.retry_url = Some(address.clone());
            }
        }
        let mut next: Option<Target> = self
            .address
            .clone()
            .map(|address| (address, None, lock(&self.state).attempt));
        let mut wait = RECONNECT_FIRST_WAIT;
        loop {
            let target = match next.take() {
                Some(target) => target,
                None => match inbox.next().await {
                    Some(request) => self.accept(request),
                    None => break,
                },
            };
            next = self.session_or_afresh(target, &ui, &mut inbox).await;
            {
                let state = lock(&self.state);
                if state.halted || state.may_not_connect {
                    // For good: the inbox is not put back.
                    return;
                }
            }
            if next.is_none() {
                // The connection ended. Go to the server the UI has asked
                // for, else try the last signed-in server again after a wait.
                if std::mem::take(&mut lock(&self.state).resets_wait) {
                    wait = RECONNECT_FIRST_WAIT;
                }
                if let Ok(request) = inbox.try_recv() {
                    next = Some(self.accept(request));
                    continue;
                }
                if self.url_to_retry(&lock(&self.state)).is_none() {
                    continue;
                }
                let (retry_now, retry_asked) = oneshot::channel();
                {
                    let _telling = lock(&self.pause_told);
                    lock(&self.state).retry_now = Some(retry_now);
                    if let Some(observer) = &self.pause_observer {
                        observer();
                    }
                }
                let waited = select(Delay::new(wait), retry_asked);
                let woken = select(waited, inbox.next()).await;
                lock(&self.state).retry_now = None;
                match woken {
                    Either::Left((waited, _)) => {
                        // A try the user asked for does not lengthen the wait.
                        if matches!(waited, Either::Left(_)) {
                            wait = (wait * 2).min(RECONNECT_LONGEST_WAIT);
                        }
                        let mut state = lock(&self.state);
                        // A `session.connect` may have cleared it meanwhile.
                        if let Some(url) = self.url_to_retry(&state) {
                            state.connecting = true;
                            next = Some((url, None, state.attempt));
                        }
                    }
                    Either::Right((Some(request), _)) => next = Some(self.accept(request)),
                    Either::Right((None, _)) => break,
                }
            }
        }
        *lock(&self.connect_inbox) = Some(inbox);
    }

    /// One connection, from connect to close. Gives the next server when the
    /// UI asked to switch, none when the connection failed or dropped.
    async fn session(
        &self,
        (url, connect_id, attempt): Target,
        ui: &Ui,
        inbox: &mut UnboundedReceiver<Request>,
    ) -> Option<Target> {
        let url = url.as_str();
        {
            let mut state = lock(&self.state);
            if state.attempt != attempt {
                return None;
            }
            state.ui_ids.clear();
        }
        if !self.may_connect().await {
            self.never_connect_again(ui, connect_id, attempt);
            return None;
        }
        // A dial that stalls must not block the next `session.connect`: race
        // it, and drop it when the UI asks for another server. The network
        // itself limits how long a dial takes.
        let dialed = {
            let dial = std::pin::pin!(self.network.connect(url));
            match select(dial, inbox.next()).await {
                Either::Left((dialed, _)) => dialed,
                Either::Right((Some(request), _)) => return Some(self.accept(request)),
                Either::Right((None, _)) => return None,
            }
        };
        let connection = match dialed {
            Ok(connection) => connection,
            Err(error) => {
                let failure = Some(connect_failure(&error));
                self.tell_connect_failed(ui, connect_id, attempt, error.to_string(), failure);
                return None;
            }
        };
        let connection: Arc<dyn Connection> = Arc::from(connection);
        // The dial may have taken long, also since the program stood still.
        if !self.may_connect().await {
            self.never_connect_again(ui, connect_id, attempt);
            close_in_time(&*connection).await;
            return None;
        }
        let mut incoming = connection.incoming();
        let key = self.verified_key();

        let capabilities = match &self.capabilities_resolver {
            Some(resolve) => resolve(self.capabilities.clone()),
            None => self.capabilities.clone(),
        };
        let mut hello_generation = 0;
        let mut hello_had_credential = false;
        let hello = {
            let mut state = lock(&self.state);
            if state.attempt == attempt {
                let id = state.wire_ids.next();
                // The generation of the credential the hello carries.
                hello_generation = state.sign_in_generation;
                // Only the credential of this very server and key.
                let credential = state
                    .credentials
                    .get(url)
                    .filter(|(pin, _)| *pin == key)
                    .map(|(_, credential)| credential.clone());
                hello_had_credential = credential.is_some();
                state.pairing = self.grant_gate.is_some() && !hello_had_credential;
                Some(Envelope::new(
                    id,
                    &Hello {
                        version: PROTOCOL_VERSION,
                        app_version: crate::APP_VERSION.to_owned(),
                        credential,
                        capabilities,
                        // Read at every hello: the device may have travelled.
                        time_zone: iana_time_zone::get_timezone().ok(),
                    },
                ))
            } else {
                None
            }
        };
        let Some(hello) = hello else {
            // A newer `session.connect` replaced this attempt while it dialed.
            connection.close().await;
            return None;
        };
        let Some(hello) = hello.ok().and_then(|e| e.to_json().ok()) else {
            connection.close().await;
            self.connect_failed(
                ui,
                connect_id,
                attempt,
                "could not make the hello".to_owned(),
            );
            return None;
        };
        if connection.send(Frame::Text(hello)).await.is_err() {
            connection.close().await;
            self.connect_failed(
                ui,
                connect_id,
                attempt,
                "could not send the hello".to_owned(),
            );
            return None;
        }

        let session_id = {
            let mut state = lock(&self.state);
            state.sessions_issued += 1;
            SessionId(state.sessions_issued)
        };
        // Flush what the UI queued. The connection becomes ready under the
        // same lock that finds the queue empty, so no envelope is stranded.
        // A replaced attempt leaves the queue to the newer one.
        let mut became_ready = false;
        loop {
            let next = {
                let mut state = lock(&self.state);
                if state.attempt != attempt {
                    None
                } else if state.waiting.is_empty() {
                    state.ready = Some(Arc::clone(&connection));
                    state.session = Some(session_id);
                    became_ready = true;
                    break;
                } else {
                    let envelope = state.waiting.remove(0);
                    if !state.may_send(&envelope.kind) {
                        refuse_while_pairing(&mut state, &envelope, ui);
                        continue;
                    }
                    Some(self.number(&mut state, envelope))
                }
            };
            let Some((next, own_removal)) = next else {
                self.tell_host(SessionEvent::Ended(session_id));
                connection.close().await;
                return None;
            };
            if own_removal {
                self.tell_removal(OwnRemoval::Unanswered);
            }
            if let Some(text) = next
                && connection.send(Frame::Text(text)).await.is_err()
            {
                break;
            }
            self.call_start_sent(&*connection).await;
        }

        ui.flush();
        if became_ready {
            self.session_started(&connection, session_id);
        }
        let mut sync_run = SyncRun {
            generation: hello_generation,
            ..SyncRun::default()
        };
        let mut outbox_check = Delay::new(self.outbox_interval);
        // Frames that arrived while the work on an earlier one was pending.
        let mut arrived: VecDeque<Frame> = VecDeque::new();
        // Home has said on this connection who this device is.
        let heard_home = AtomicBool::new(false);
        let interrupt = loop {
            let frame = match arrived.pop_front() {
                Some(frame) => frame,
                None => {
                    let next =
                        select(select(incoming.next(), inbox.next()), &mut outbox_check).await;
                    match next {
                        Either::Right(_) => {
                            outbox_check.reset(self.outbox_interval);
                            // As a lost connection: the next one gets what is
                            // missing.
                            if self.should_fill_gap(&mut sync_run) {
                                break Interrupt::Ended;
                            }
                            let work = async {
                                // Before that, one that is there can be of the
                                // connection before.
                                let kept_late = match heard_home.load(Ordering::SeqCst) {
                                    true => lock(&self.state).grant_kept_late.take(),
                                    false => None,
                                };
                                if let Some(grant) = kept_late {
                                    self.note_signed_in(
                                        &grant,
                                        url,
                                        attempt,
                                        &connection,
                                        session_id,
                                    );
                                    self.sync_step(&*connection, &grant, &mut sync_run).await;
                                }
                                self.send_waiting(&*connection, &mut sync_run).await;
                            };
                            if let Err(interrupt) =
                                race(work, &mut incoming, inbox, &mut arrived).await
                            {
                                break interrupt;
                            }
                            continue;
                        }
                        Either::Left((Either::Left((Some(frame), _)), _)) => frame,
                        Either::Left((Either::Left((None, _)), _)) => break Interrupt::Ended,
                        Either::Left((Either::Right((Some(request), _)), _)) => {
                            break Interrupt::Switch(request);
                        }
                        Either::Left((Either::Right((None, _)), _)) => break Interrupt::Ended,
                    }
                }
            };
            self.follow_pairing(&frame, attempt);
            match self.check_grant(&frame, url, attempt, ui) {
                GrantCheck::GoOn => {}
                GrantCheck::Replaced => continue,
                GrantCheck::Halted => break Interrupt::Halted,
            }
            let work = async {
                let text = match frame {
                    Frame::Text(text) => text,
                    Frame::Binary(bytes) => {
                        if let Some(observer) = &self.binary_observer {
                            observer(bytes);
                        }
                        return;
                    }
                };
                if let Some(observer) = &self.server_message_observer {
                    observer(&text);
                }
                let Ok(mut envelope) = Envelope::from_json(&text) else {
                    // It may have been events. None come before the follow.
                    if sync_run.started {
                        self.miss_events(&mut sync_run);
                    }
                    return;
                };
                let welcome_or_grant = matches!(envelope.decode::<Welcome>(), Some(Ok(_)))
                    || matches!(envelope.decode::<Granted>(), Some(Ok(_)));
                if welcome_or_grant {
                    // Every welcome or grant, also one without `device` while
                    // pairing, may be for another server or person: the kept
                    // voice state goes, and the server sends it again.
                    {
                        let mut state = lock(&self.state);
                        let open = state.attempt == attempt
                            && state
                                .ready
                                .as_ref()
                                .is_some_and(|ready| Arc::ptr_eq(ready, &connection));
                        if open {
                            state.clear_enrolment(ui);
                            state.resets_wait |= self.retries_start_address;
                        }
                    }
                    ui.flush();
                }
                if hello_had_credential
                    && matches!(envelope.decode::<Welcome>(), Some(Ok(welcome)) if welcome.device.is_none())
                    && lock(&self.state).attempt == attempt
                    && let Some(observer) = &self.refused_sign_in_observer
                {
                    observer();
                }
                self.settle_unkept_grant(&mut envelope, hello_had_credential)
                    .await;
                if welcome_or_grant {
                    heard_home.store(true, Ordering::SeqCst);
                }
                self.note_signed_in(&envelope, url, attempt, &connection, session_id);
                let mut kept = true;
                if let Some(Ok(granted)) = envelope.decode::<Granted>() {
                    let key = self.verified_key();
                    let sign_in = KeptSignIn {
                        address: url.to_owned(),
                        server_key_fingerprint: key.clone(),
                        credential: granted.credential.clone(),
                    };
                    let hook = {
                        let mut state = lock(&self.state);
                        // Only the newest sign-in is kept, so an older server
                        // gets no credential on a later connect.
                        state.credentials.clear();
                        state
                            .credentials
                            .insert(url.to_owned(), (key, granted.credential.clone()));
                        state.grant_kept_late = None;
                        // Held from before the store is asked: the connection
                        // can end while it is.
                        state.unkept_grant = self.holds_unkept_grants.then(|| UnkeptGrant {
                            sign_in: sign_in.clone(),
                            grant: envelope.clone(),
                        });
                        state.on_credential.clone()
                    };
                    if let Some(hook) = hook {
                        hook(&granted.credential);
                    }
                    if let Some(store) = &self.sign_in_store {
                        kept = store.keep(sign_in).await.is_ok();
                    }
                    if kept {
                        lock(&self.state).unkept_grant = None;
                    }
                }
                // Sync needs the server's `re` (the wire id of the relay's own push).
                let wire_re = envelope.re;
                if let Some(wire) = wire_re {
                    let answer = {
                        // `signin.waiting` is not the last answer to a `signin.ask_to_join`:
                        // a refusal may follow, so the mapping stays for it.
                        let mut state = lock(&self.state);
                        envelope.re = if envelope.is::<WaitingForApproval>() {
                            state.ui_ids.get(&wire).copied()
                        } else {
                            state.ui_ids.remove(&wire)
                        };
                        let own = state.attempt == attempt
                            && state
                                .ready
                                .as_ref()
                                .is_some_and(|ready| Arc::ptr_eq(ready, &connection))
                            && state.own_revoke == Some(wire);
                        if own {
                            state.own_revoke = None;
                        }
                        let own_check = state.attempt == attempt
                            && state
                                .ready
                                .as_ref()
                                .is_some_and(|ready| Arc::ptr_eq(ready, &connection))
                            && state.own_code_check == Some(wire);
                        if own_check {
                            state.own_code_check = None;
                            // Before the UI hears the answer and acts on it.
                            if let Some(Ok(_)) = envelope.decode::<AdminConfirmationAccepted>() {
                                self.tell_code_check(OwnCodeCheck::Accepted);
                            }
                        }
                        own.then(|| OwnRemoval::of_reply(&envelope)).flatten()
                    };
                    // Before the UI hears the answer and acts on it.
                    if let Some(answer) = answer {
                        self.tell_removal(answer);
                    }
                }
                if wire_re.is_some()
                    && (envelope.is::<PermissionDenied>() || envelope.is::<Closed>())
                {
                    // The server refused the call that is on, or closed it. Any
                    // other `voice.closed` is of a typed conversation or of an
                    // earlier call.
                    let mut state = lock(&self.state);
                    if state.attempt == attempt && wire_re == state.own_call {
                        state.call_over();
                    }
                }
                if let Some(Ok(enrolment)) = envelope.decode::<EnrolmentState>() {
                    // Checked, kept and queued under the lock a sign-out and a
                    // server switch clear under, so the frame and its notice
                    // reach the UI before their clear. A frame of a connection
                    // that is no longer the open one, or from before a
                    // sign-out, is dropped.
                    {
                        let mut guard = lock(&self.state);
                        let current = guard.attempt == attempt
                            && guard.sign_in_generation == sync_run.generation
                            && guard
                                .ready
                                .as_ref()
                                .is_some_and(|ready| Arc::ptr_eq(ready, &connection));
                        if !current {
                            return;
                        }
                        guard.keep_enrolment(enrolment, &envelope, ui);
                    }
                    ui.flush();
                    return;
                }
                if !kept && self.holds_unkept_grants {
                    if let Ok(mut not_saved) = Envelope::new(envelope.id, &SignInNotSaved {}) {
                        not_saved.re = envelope.re;
                        let _ = ui.forward(&not_saved);
                    }
                    return;
                }
                let _ = ui.forward(&envelope);
                // A grant that could not be kept starts no sync.
                if kept {
                    envelope.re = wire_re;
                    self.sync_step(&*connection, &envelope, &mut sync_run).await;
                }
            };
            // While the work is pending (a stalled send), a switch request or
            // the end of the connection still gets through.
            if let Err(interrupt) = race(work, &mut incoming, inbox, &mut arrived).await {
                break interrupt;
            }
        };
        // Before the host hears of the end, which may keep the time of the
        // copy: a page that was cut off, or still waits, goes with the
        // connection.
        let may_be_events = |frame: &Frame| match frame {
            Frame::Text(text) => match Envelope::from_json(text) {
                Ok(envelope) => envelope.is::<Events>(),
                Err(_) => true,
            },
            Frame::Binary(_) => false,
        };
        if sync_run.saving_events || (sync_run.started && arrived.iter().any(may_be_events)) {
            self.tell_events_missed();
        }
        if matches!(interrupt, Interrupt::Halted) {
            // The UI hears nothing: the app restarts.
            self.tell_host(SessionEvent::Ended(session_id));
            close_in_time(&*connection).await;
            return None;
        }
        if let Interrupt::Switch(request) = interrupt {
            // The UI asked for another server: leave this one.
            let target = self.accept(request);
            {
                let mut state = lock(&self.state);
                state.ready = None;
                state.session = None;
                state.signed_in = false;
                state.forget_own_device();
                state.ui_ids.clear();
            }
            // The host hears of the end first: closing may take long.
            self.tell_host(SessionEvent::Ended(session_id));
            close_in_time(&*connection).await;
            return Some(target);
        }
        // The frames that arrived during unfinished work go with the connection,
        // but not the answer to this device's own removal: the server closes the
        // connection right after it.
        let own_revoke = {
            let state = lock(&self.state);
            state.own_revoke.filter(|_| state.attempt == attempt)
        };
        let answer = arrived.iter().find_map(|frame| match frame {
            Frame::Text(text) => Envelope::from_json(text)
                .ok()
                .filter(|reply| own_revoke.is_some() && reply.re == own_revoke)
                .and_then(|reply| OwnRemoval::of_reply(&reply)),
            Frame::Binary(_) => None,
        });
        if let Some(answer) = answer {
            self.tell_removal(answer);
        }
        {
            // A replaced attempt may not touch the newer connection's state.
            let mut state = lock(&self.state);
            if state.attempt == attempt {
                state.signed_in = false;
                state.forget_own_device();
                if state
                    .ready
                    .as_ref()
                    .is_some_and(|ready| Arc::ptr_eq(ready, &connection))
                {
                    state.ready = None;
                    state.session = None;
                }
            }
        }
        // The host hears of the end first: closing may take long.
        self.tell_host(SessionEvent::Ended(session_id));
        close_in_time(&*connection).await;
        self.connect_failed(
            ui,
            connect_id,
            attempt,
            "the connection was lost".to_owned(),
        );
        None
    }

    async fn may_connect(&self) -> bool {
        match &self.connect_check {
            Some(check) => check.may_connect().await,
            None => true,
        }
    }

    /// The host's check said no: `run` ends after this attempt.
    fn never_connect_again(&self, ui: &Ui, connect_id: Option<MessageId>, attempt: u64) {
        lock(&self.state).may_not_connect = true;
        let reason = "this program may not connect any more".to_owned();
        self.connect_failed(ui, connect_id, attempt, reason);
    }

    /// A welcome or a grant that names the device: `connection` is signed in,
    /// and the host hears of it. Any other message changes nothing.
    fn note_signed_in(
        &self,
        envelope: &Envelope,
        url: &str,
        attempt: u64,
        connection: &Arc<dyn Connection>,
        session: SessionId,
    ) {
        let Some(device) = signed_in_device(envelope) else {
            return;
        };
        let (open, first) = {
            let mut state = lock(&self.state);
            // Only while this connection is the open one.
            let open = state.attempt == attempt
                && state
                    .ready
                    .as_ref()
                    .is_some_and(|ready| Arc::ptr_eq(ready, connection));
            let first = open && !state.signed_in;
            if open {
                state.signed_in = true;
                state.retry_url = Some(url.to_owned());
                state.resets_wait = true;
                state.own_device = Some(device);
                state.own_revoke = None;
                state.own_code_check = None;
            }
            (open, first)
        };
        if open {
            self.tell_removal(OwnRemoval::Unanswered);
            if let Some(observer) = &self.sign_in_observer {
                observer(names_a_person(envelope));
            }
        }
        if first {
            self.tell_host(SessionEvent::SignedIn(session));
        }
    }

    /// A welcome on a new connection while a grant is held. When it names the
    /// device, the store is asked once more. If it refuses again, the welcome
    /// goes on as one of a device that is not signed in: nothing says otherwise
    /// to the UI, and no sync starts. A welcome that does not name the device
    /// says that home does not know that sign-in any more: it goes.
    async fn settle_unkept_grant(&self, envelope: &mut Envelope, hello_had_credential: bool) {
        let Some(Ok(welcome)) = envelope.decode::<Welcome>() else {
            return;
        };
        {
            let mut state = lock(&self.state);
            // It was for the connection before. This welcome tells for itself.
            state.grant_kept_late = None;
            if state.unkept_grant.is_none() {
                return;
            }
        }
        if welcome.device.is_none() {
            if hello_had_credential {
                lock(&self.state).unkept_grant = None;
            }
            return;
        }
        if !matches!(self.keep_held_grant().await, KeptAgain::NotStored) {
            return;
        }
        if let Some(fields) = envelope.body.as_object_mut() {
            for field in ["device", "person", "role"] {
                fields.remove(field);
            }
        }
    }

    /// Ask the store once more to keep the grant that is held.
    async fn keep_held_grant(&self) -> KeptAgain {
        // No forget comes in between.
        let _gate = self.sync_writes.lock().await;
        let held = lock(&self.state).unkept_grant.clone();
        let (Some(held), Some(store)) = (held, &self.sign_in_store) else {
            return KeptAgain::NoneHeld;
        };
        let kept = store.keep(held.sign_in.clone()).await.is_ok();
        let mut state = lock(&self.state);
        let is_newest =
            (state.unkept_grant.as_ref()).is_some_and(|newest| newest.sign_in == held.sign_in);
        if !is_newest {
            return KeptAgain::NoneHeld;
        }
        if !kept {
            return KeptAgain::NotStored;
        }
        state.unkept_grant = None;
        KeptAgain::Kept(held.grant)
    }

    /// Answer a `session.keep_sign_in_again` of the UI.
    async fn keep_sign_in_again(&self, asked: MessageId, ui: &Ui) -> Result<(), PortError> {
        let (id, answer) = match self.keep_held_grant().await {
            KeptAgain::Kept(grant) => {
                let mut state = lock(&self.state);
                // The connection takes it at its next step.
                state.grant_kept_late = Some(grant.clone());
                (state.wire_ids.next(), Ok(grant))
            }
            KeptAgain::NotStored => {
                let id = lock(&self.state).wire_ids.next();
                (id, Envelope::new(id, &SignInNotSaved {}))
            }
            KeptAgain::NoneHeld => return Err(PortError::other("no sign-in waits to be kept")),
        };
        if let Ok(answer) = answer {
            let _ = ui.forward(&Envelope {
                id,
                re: Some(asked),
                ..answer
            });
        }
        Ok(())
    }

    /// Whether this connection waits for a sign-in, as its newest frame tells.
    /// Home counts it as signed in before this side has seen the grant, so
    /// only the messages of the pairing go out on it until the gate agrees.
    fn follow_pairing(&self, frame: &Frame, attempt: u64) {
        let (Some(_), Frame::Text(text)) = (&self.grant_gate, frame) else {
            return;
        };
        if !text.contains(Welcome::TYPE) {
            return;
        }
        let welcome = Envelope::from_json(text)
            .ok()
            .and_then(|envelope| envelope.decode::<Welcome>());
        if let Some(Ok(welcome)) = welcome {
            let mut state = lock(&self.state);
            if state.attempt == attempt {
                state.pairing = welcome.device.is_none();
            }
        }
    }

    /// Ask the host's gate about a sign-in grant, before anything of it is kept
    /// or told. The gate may write to the disk, so it runs outside the lock:
    /// meanwhile nothing goes out but messages of the pairing, and the UI gets
    /// nothing. After a no it never does again.
    fn check_grant(&self, frame: &Frame, url: &str, attempt: u64, ui: &Ui) -> GrantCheck {
        let (Some(gate), Frame::Text(text)) = (&self.grant_gate, frame) else {
            return GrantCheck::GoOn;
        };
        if !text.contains(Granted::TYPE) {
            return GrantCheck::GoOn;
        }
        let Some(Ok(granted)) = Envelope::from_json(text)
            .ok()
            .and_then(|envelope| envelope.decode::<Granted>())
        else {
            return GrantCheck::GoOn;
        };
        let sign_in = KeptSignIn {
            address: url.to_owned(),
            server_key_fingerprint: self.verified_key(),
            credential: granted.credential.clone(),
        };
        {
            let mut state = lock(&self.state);
            if state.attempt != attempt {
                // The UI went to another server: this sign-in is not wanted,
                // and could be another person's.
                return GrantCheck::Replaced;
            }
            state.pairing = true;
            ui.hold();
        }
        if gate(&sign_in, &granted) {
            let wanted = {
                let mut state = lock(&self.state);
                let wanted = state.attempt == attempt;
                if wanted {
                    state.pairing = false;
                }
                wanted
            };
            ui.release();
            return if wanted {
                GrantCheck::GoOn
            } else {
                GrantCheck::Replaced
            };
        }
        ui.close();
        let mut state = lock(&self.state);
        state.halted = true;
        state.ready = None;
        state.session = None;
        state.signed_in = false;
        state.connecting = false;
        state.credentials.clear();
        state.unkept_grant = None;
        state.grant_kept_late = None;
        state.retry_url = None;
        state.waiting.clear();
        state.ui_ids.clear();
        state.forget_own_device();
        GrantCheck::Halted
    }

    fn tell_events_missed(&self) {
        if let Some(host) = &self.device_copy {
            host.events_missed();
        }
    }

    /// Events that came on this connection are not saved.
    fn miss_events(&self, run: &mut SyncRun) {
        run.has_gap = true;
        self.tell_events_missed();
    }

    /// At each outbox check: whether this connection ends now, to fill its
    /// gap. Not while a push waits for its answer, which would send it twice.
    fn should_fill_gap(&self, run: &mut SyncRun) -> bool {
        if run.has_gap {
            run.gap_steps = run.gap_steps.saturating_add(1);
        }
        if run.started && !run.is_followed {
            run.quiet_steps = run.quiet_steps.saturating_add(1);
        }
        self.is_gap_due(run) && run.pushes.is_empty()
    }

    /// Whether the connection has gone on long enough with a gap, or with a
    /// follow that home does not finish, and may be ended: not during a call
    /// of this app or while a voice is recorded.
    fn is_gap_due(&self, run: &SyncRun) -> bool {
        let waited_steps = if run.has_gap {
            run.gap_steps
        } else if run.started && !run.is_followed {
            run.quiet_steps
        } else {
            return false;
        };
        // The first check may come right after the count began.
        waited_steps > GAP_RECONNECT_WAIT_STEPS
            && !run.stopped
            && lock(&self.state).own_call.is_none()
            && !crate::enrolment_run::is_recording_a_voice()
    }

    /// Tell the device copy that sync handled `message`.
    async fn tell_sync_handled(&self, message: &Envelope, refused: &[(Change, RefusedChange)]) {
        if let Some(host) = &self.device_copy {
            host.sync_handled(message, refused).await;
        }
    }

    /// The device's side of sync, for one envelope from the server. It starts
    /// once the connection is signed in: on a welcome that names the device,
    /// or on the sign-in grant. Then it sends the follow and the push, saves
    /// new events and answers with the read-to, and settles the outbox on a
    /// push result. If a page of events cannot be read or saved, no later one
    /// is saved on this connection, so none moves the position past it.
    /// Errors are otherwise ignored. Does nothing without a sync client.
    async fn sync_step(&self, connection: &dyn Connection, envelope: &Envelope, run: &mut SyncRun) {
        let Some(sync) = &self.sync else { return };
        if run.stopped {
            return;
        }
        if lock(&self.state).sign_in_generation != run.generation {
            // The sign-in was forgotten: sync handles nothing more here.
            run.stopped = true;
            return;
        }
        if envelope.is::<Events>() {
            // A long backlog that keeps coming in is no fault.
            run.quiet_steps = 0;
        }
        if signed_in_device(envelope).is_some() {
            if run.started {
                return;
            }
            run.started = true;
            if let Some(host) = &self.device_copy {
                host.sign_in_kept();
            }
            if let Ok((follow, push)) = sync.on_connected().await {
                self.send_new(connection, &follow).await;
                if let Some(push) = push {
                    self.send_push(connection, push, run).await;
                }
            }
            if let Some(host) = &self.device_copy {
                host.sign_in_connected().await;
            }
        } else if !run.started {
            // Not signed in: nothing of sync is sent or handled.
        } else if let Some(Ok(events)) = envelope.decode::<Events>() {
            if run.has_gap {
                return;
            }
            // The check and the write are one step against a forget: the
            // forget takes the same gate before it bumps the generation.
            run.saving_events = true;
            let saved = {
                let _gate = self.sync_writes.lock().await;
                if lock(&self.state).sign_in_generation != run.generation {
                    run.stopped = true;
                    return;
                }
                sync.on_events(events).await
            };
            run.saving_events = false;
            match saved {
                Ok(Some(read_to)) => {
                    self.send_new(connection, &read_to).await;
                    self.tell_sync_handled(envelope, &[]).await;
                }
                Ok(None) => self.tell_sync_handled(envelope, &[]).await,
                Err(_) => self.miss_events(run),
            }
        } else if envelope.is::<Events>() {
            self.miss_events(run);
        } else if envelope.is::<Followed>() {
            run.is_followed = true;
            if !run.has_gap {
                self.tell_sync_handled(envelope, &[]).await;
            }
        } else if let Some(Ok(result)) = envelope.decode::<PushResult>() {
            if let Some(re) = envelope.re {
                run.pushes.remove(&re);
            }
            for answered in result
                .accepted
                .iter()
                .map(|accepted| &accepted.change)
                .chain(result.refused.iter().map(|refused| &refused.change))
            {
                for push in run.pushes.values_mut() {
                    push.change_ids.retain(|change| change != answered);
                }
            }
            run.pushes.retain(|_, push| !push.change_ids.is_empty());
            // The host hears of it only when the outbox settled: after a
            // failed removal the change is still queued.
            if let Ok(refused) = sync.on_push_result(result).await {
                self.tell_sync_handled(envelope, &refused).await;
            }
        } else if envelope.is::<PermissionDenied>()
            && let Some(re) = envelope.re
            && run.pushes.remove(&re).is_some()
        {
            // The whole push was denied: its changes stay in the outbox and
            // are sent again after a wait.
            run.retry_wait_steps = PUSH_RETRY_WAIT_STEPS;
        }
    }

    /// Send the changes that wait in the outbox and are not in flight on this
    /// connection, as one push. Runs about once a second while connected, so a
    /// change added after the first push does not wait for a reconnect.
    ///
    /// Each run is one step: a push with no answer after
    /// [`PUSH_ANSWER_WAIT_STEPS`] is given up and its changes go again, and
    /// after a denied push nothing is sent for [`PUSH_RETRY_WAIT_STEPS`].
    async fn send_waiting(&self, connection: &dyn Connection, run: &mut SyncRun) {
        let Some(sync) = &self.sync else { return };
        if !run.started || run.stopped {
            return;
        }
        if lock(&self.state).sign_in_generation != run.generation {
            run.stopped = true;
            return;
        }
        for push in run.pushes.values_mut() {
            push.waited_steps += 1;
        }
        run.pushes
            .retain(|_, push| push.waited_steps < PUSH_ANSWER_WAIT_STEPS);
        // The connection ends once what is out is answered or given up: a new
        // push would hold that up again.
        if self.is_gap_due(run) {
            return;
        }
        if run.retry_wait_steps > 0 {
            run.retry_wait_steps -= 1;
            return;
        }
        let Ok(waiting) = sync.waiting().await else {
            return;
        };
        let changes: Vec<_> = waiting
            .into_iter()
            .filter(|change| !run.in_flight(&change.change))
            .collect();
        if changes.is_empty() {
            return;
        }
        self.send_push(connection, Push { changes }, run).await;
    }

    /// Send a push and track it until it is answered. A push that could not
    /// be sent is not tracked, so its changes go again on the next step.
    async fn send_push(&self, connection: &dyn Connection, push: Push, run: &mut SyncRun) {
        if let Some(id) = self.send_new(connection, &push).await {
            run.pushes.insert(
                id,
                SentPush {
                    change_ids: push.changes.into_iter().map(|c| c.change).collect(),
                    waited_steps: 0,
                },
            );
        }
    }

    /// Send a message the relay made itself, with a new wire id. Gives that
    /// id, or none when the message could not be made or sent.
    async fn send_new<M: Message>(
        &self,
        connection: &dyn Connection,
        message: &M,
    ) -> Option<MessageId> {
        let id = lock(&self.state).wire_ids.next();
        let text = Envelope::new(id, message).ok()?.to_json().ok()?;
        connection.send(Frame::Text(text)).await.ok()?;
        Some(id)
    }

    /// Forget the sign-in: first in the stores, and in memory only once it is
    /// gone there, so that the two agree and a failed forget can be tried again.
    async fn forget_sign_in(&self, ui: &Ui) -> Result<(), PortError> {
        // Held until the stores are wiped: no sync write lands between.
        let _gate = self.sync_writes.lock().await;
        let mut result = Ok(());
        if let Some(store) = &self.sign_in_store {
            result = store.forget().await;
            // It can fail on what lies next to the sign-in, which is gone then.
            if result.is_err() && !matches!(store.kept().await, Ok(None)) {
                return result;
            }
        }
        {
            let mut state = lock(&self.state);
            state.credentials.clear();
            state.unkept_grant = None;
            state.grant_kept_late = None;
            state.retry_url = None;
            state.call_over();
            state.sign_in_generation += 1;
            // Queued now, handed over by the caller.
            state.clear_enrolment(ui);
        }
        if let Some(store) = &self.last_page_store {
            result = result.and(store.forget().await);
        }
        if let Some(host) = &self.device_copy {
            host.sign_in_forgotten().await;
        }
        result
    }

    /// Give a UI envelope its wire id and note the UI's id. Gives the JSON
    /// text, and whether it removes this very device.
    fn number(&self, state: &mut State, mut envelope: Envelope) -> (Option<String>, bool) {
        let mut own_removal = false;
        let wire = state.wire_ids.next();
        // A receipt gets no reply: no id to map back, so the map does not grow.
        if envelope.kind != NotificationsReceived::TYPE {
            state.ui_ids.insert(wire, envelope.id);
        }
        if let Some(Ok(revoke)) = envelope.decode::<RevokeDevice>()
            && state.own_device.as_ref() == Some(&revoke.device)
        {
            state.own_revoke = Some(wire);
            own_removal = true;
        }
        if envelope.is::<AdminConfirmationCheckCode>() {
            state.own_code_check = Some(wire);
            self.tell_code_check(OwnCodeCheck::Sent);
        }
        if envelope.is::<StartCall>() {
            state.call_started(wire);
        } else if envelope.is::<EndCall>() {
            state.call_over();
        }
        envelope.id = wire;
        // A UI reply to a server message keeps its `re`: it is a server id.
        (envelope.to_json().ok(), own_removal)
    }
}

/// Answer a message that may not go out while the device pairs, as home answers
/// one before the sign-in. The caller calls [`Ui::flush`] after the lock.
fn refuse_while_pairing(state: &mut State, envelope: &Envelope, ui: &Ui) {
    // A receipt gets no reply.
    if envelope.kind == NotificationsReceived::TYPE {
        return;
    }
    let denied = PermissionDenied {
        reason: "this device is not signed in".to_owned(),
    };
    if let Ok(answer) = Envelope::reply(state.wire_ids.next(), envelope.id, &denied) {
        ui.enqueue(&answer);
    }
}

/// How long closing a connection may take, whatever the `Connection` does (the
/// native one bounds it by its write deadline too); after this the connection is
/// just dropped.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(3);

/// Close a connection, but not for longer than `CLOSE_TIMEOUT`.
async fn close_in_time(connection: &dyn Connection) {
    let close = std::pin::pin!(connection.close());
    let _ = select(close, Delay::new(CLOSE_TIMEOUT)).await;
}

/// What cut the work of a connection short.
enum Interrupt {
    /// The UI asked for another server.
    Switch(Request),
    /// The connection ended.
    Ended,
    /// The host refused the sign-in: the relay does nothing more.
    Halted,
}

/// What comes of a frame that may be a sign-in grant.
enum GrantCheck {
    /// Handle it: the host agrees, or it is something else.
    GoOn,
    /// A grant on a connection that a newer attempt replaced: drop it.
    Replaced,
    /// The host refused it.
    Halted,
}

/// Run `work` while still watching the connection. A switch request or the
/// end of the connection cancels the work. A frame that comes in meanwhile is
/// kept in `arrived`, in order, to be handled next.
async fn race<T>(
    work: impl Future<Output = T>,
    incoming: &mut Stream<'static, Frame>,
    inbox: &mut UnboundedReceiver<Request>,
    arrived: &mut VecDeque<Frame>,
) -> Result<T, Interrupt> {
    let mut work = std::pin::pin!(work);
    loop {
        match select(work.as_mut(), select(incoming.next(), inbox.next())).await {
            Either::Left((done, _)) => return Ok(done),
            Either::Right((Either::Left((Some(frame), _)), _)) => arrived.push_back(frame),
            Either::Right((Either::Right((Some(request), _)), _)) => {
                return Err(Interrupt::Switch(request));
            }
            Either::Right(_) => return Err(Interrupt::Ended),
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Core for RelayCore {
    async fn handle(&self, envelope: Envelope, ui: &Ui) -> Result<(), PortError> {
        // The app restarts for another person: nobody is answered any more.
        if lock(&self.state).halted {
            return Ok(());
        }
        // `session.page_location`, `session.retry`, `session.forget_sign_in` and
        // `session.keep_sign_in_again` are between the UI and its own core and
        // never go to the server.
        if envelope.is::<SessionRetry>() {
            self.retry_now();
            return Ok(());
        }
        if let Some(Ok(page)) = envelope.decode::<PageLocation>() {
            if let Some(store) = &self.last_page_store {
                let _ = store.keep(page.location).await;
            }
            return Ok(());
        }
        // The voice's state is kept by the relay itself.
        if envelope.is::<DeviceEnrolmentRead>() {
            // Read and queued under one lock: a clear cannot slip in between.
            lock(&self.state).answer_enrolment(envelope.id, ui);
            ui.flush();
            return Ok(());
        }
        // `device_copy.*` and `clipboard.device_*` are answered by the host from the
        // device's own copy.
        if envelope.kind.starts_with("device_copy.")
            || envelope.kind.starts_with("clipboard.device_")
        {
            if let Some(host) = &self.device_copy
                && let Some(reply) = host.answer(&envelope).await
            {
                let id = lock(&self.state).wire_ids.next();
                let _ = ui.forward(&Envelope {
                    kind: reply.kind,
                    id,
                    re: Some(envelope.id),
                    body: reply.body,
                });
            }
            return Ok(());
        }
        if envelope.is::<KeepSignInAgain>() {
            return self.keep_sign_in_again(envelope.id, ui).await;
        }
        if envelope.is::<ForgetSignIn>() {
            let forgotten = self.forget_sign_in(ui).await;
            // What it queued goes out before the answer. The listener never
            // runs under its gate.
            ui.flush();
            // An error rejects the UI's request.
            forgotten?;
            // The UI waits for this answer: the storage is cleared by now.
            let id = lock(&self.state).wire_ids.next();
            if let Ok(answer) = Envelope::reply(id, envelope.id, &ForgetSignIn {}) {
                let _ = ui.forward(&answer);
            }
            return Ok(());
        }
        // `session.connect` is for the relay itself and never goes to the server.
        if envelope.is::<Connect>() {
            if let Some(Ok(connect)) = envelope.decode::<Connect>() {
                {
                    // A new attempt with its own empty queue: from now on UI
                    // messages wait for the new connection, and the old
                    // attempt is abandoned.
                    let mut state = lock(&self.state);
                    state.ready = None;
                    state.session = None;
                    state.signed_in = false;
                    state.forget_own_device();
                    state.call_over();
                    state.retry_url = None;
                    state.connecting = true;
                    state.attempt += 1;
                    state.waiting.clear();
                    // The previous person's voice state is not for the new
                    // server. Under the same lock, so no frame of the old
                    // attempt is kept after it.
                    state.clear_enrolment(ui);
                    // Submitted under the lock, so requests reach the inbox in
                    // attempt order, and before the listener runs: a connect it
                    // starts comes after this one.
                    let _ =
                        self.connect_requests
                            .unbounded_send((envelope.id, connect, state.attempt));
                }
                ui.flush();
            }
            return Ok(());
        }
        // An answer to an approval goes out now or not at all: one that waited
        // for a connection could win over a later, different answer.
        let approval_answer = envelope
            .decode::<NotificationActed>()
            .and_then(Result::ok)
            .is_some_and(|acted| {
                matches!(
                    acted.action,
                    NotificationAction::Approve | NotificationAction::Refuse
                )
            });
        // A request for an admin's code, and the code, go out on the signed-in
        // connection now or not at all: one that waited could leave after its
        // sheet was closed.
        let admin_code = envelope.is::<AdminConfirmationRequestCode>()
            || envelope.is::<AdminConfirmationCheckCode>();
        // A person's reply to an email goes out now or not at all too: one that
        // waited could leave long after they gave up on it.
        let email_reply = envelope.decode::<EmailReplySend>().and_then(Result::ok);
        let only_signed_in = admin_code || email_reply.is_some();
        let asked = envelope.id;
        let starts_call = envelope.is::<StartCall>();
        let outgoing = {
            let mut state = lock(&self.state);
            match state.ready.clone() {
                Some(_) if !state.may_send(&envelope.kind) => {
                    // The two below have an answer of their own.
                    if !approval_answer && email_reply.is_none() {
                        refuse_while_pairing(&mut state, &envelope, ui);
                    }
                    None
                }
                Some(connection) if !only_signed_in || state.signed_in => {
                    Some((connection, self.number(&mut state, envelope)))
                }
                Some(_) => None,
                None => {
                    // With no connection and none under way, answer nothing and drop it.
                    if state.connecting && !approval_answer && !only_signed_in {
                        state.waiting.push(envelope);
                    }
                    None
                }
            }
        };
        ui.flush();
        let nothing_left = match outgoing {
            // A write can fail after the frame reached the server, so what
            // came of it is unknown: nothing is said.
            Some((connection, (Some(text), own_removal))) => {
                // Before the send, so before the answer.
                if own_removal {
                    self.tell_removal(OwnRemoval::Unanswered);
                }
                let _ = connection.send(Frame::Text(text)).await;
                if starts_call {
                    self.call_start_sent(&*connection).await;
                }
                false
            }
            _ => true,
        };
        if approval_answer && nothing_left {
            let id = lock(&self.state).wire_ids.next();
            if let Ok(refusal) = Envelope::reply(id, asked, &NotificationAnswerNotSent {}) {
                let _ = ui.forward(&refusal);
            }
        }
        if let Some(reply) = email_reply
            && nothing_left
        {
            let id = lock(&self.state).wire_ids.next();
            let result = EmailReplyResult {
                notification_id: reply.notification_id,
                attempt_key: reply.attempt_key,
                outcome: EmailReplyOutcome::NoConnection,
            };
            if let Ok(result) = Envelope::reply(id, asked, &result) {
                let _ = ui.forward(&result);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_core::fakes::{FakeNetwork, ServerEnd};
    use heem_protocol::Message;
    use heem_protocol::health::{Ping, Pong};

    use super::*;
    use crate::Bridge;

    mod set_up_in_browser;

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
                wait_until(|| got.lock().unwrap().len() == 4).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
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
    fn the_enrolment_state_is_kept_and_read_back() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                // Before any state arrived the answer has none.
                bridge
                    .send(r#"{"type":"device_copy.enrolment_read","id":7,"body":{}}"#)
                    .await
                    .unwrap();
                wait_until(|| got.lock().unwrap().len() == 1).await;
                server
                    .send(Frame::Text(
                        r#"{"type":"enrolment.state","id":1,"body":{"parts":[]}}"#.to_owned(),
                    ))
                    .unwrap();
                wait_until(|| got.lock().unwrap().len() == 3).await;
                bridge
                    .send(r#"{"type":"device_copy.enrolment_read","id":8,"body":{}}"#)
                    .await
                    .unwrap();
                wait_until(|| got.lock().unwrap().len() == 4).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let got = got.lock().unwrap();
        let first = got[0].decode::<DeviceEnrolment>().unwrap().unwrap();
        assert_eq!(got[0].re, Some(MessageId(7)));
        assert!(first.state.is_none());
        assert!(got[1].is::<EnrolmentState>());
        assert!(got[2].is::<DeviceEnrolmentChanged>());
        let last = got[3].decode::<DeviceEnrolment>().unwrap().unwrap();
        assert_eq!(got[3].re, Some(MessageId(8)));
        assert_eq!(last.state.unwrap().parts.len(), 0);
    }

    #[test]
    fn a_late_enrolment_state_after_sign_out_is_dropped() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                bridge
                    .send(r#"{"type":"session.forget_sign_in","id":3,"body":{}}"#)
                    .await
                    .unwrap();
                wait_until(|| got.lock().unwrap().len() == 1).await;
                for frame in [
                    r#"{"type":"enrolment.state","id":1,"body":{"parts":[]}}"#,
                    r#"{"type":"health.pong","id":2,"body":{}}"#,
                ] {
                    server.send(Frame::Text(frame.to_owned())).unwrap();
                }
                // The pong comes after the state, so the state was handled.
                wait_until(|| got.lock().unwrap().len() == 2).await;
                bridge
                    .send(r#"{"type":"device_copy.enrolment_read","id":8,"body":{}}"#)
                    .await
                    .unwrap();
                wait_until(|| got.lock().unwrap().len() == 3).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let got = got.lock().unwrap();
        assert!(got[1].is::<Pong>());
        let read = got[2].decode::<DeviceEnrolment>().unwrap().unwrap();
        assert!(read.state.is_none());
    }

    #[test]
    fn a_welcome_without_a_replacement_state_clears_the_kept_one() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);
        let welcome = r#"{"type":"session.welcome","id":1,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d1"}}"#;

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                server.send(Frame::Text(welcome.to_owned())).unwrap();
                server
                    .send(Frame::Text(
                        r#"{"type":"enrolment.state","id":2,"body":{"parts":[]}}"#.to_owned(),
                    ))
                    .unwrap();
                // Welcome, state, changed.
                wait_until(|| got.lock().unwrap().len() == 3).await;
                // Another welcome, as a household device gets: no state follows.
                server.send(Frame::Text(welcome.to_owned())).unwrap();
                // The clear is announced, then the welcome follows.
                wait_until(|| got.lock().unwrap().len() == 5).await;
                bridge
                    .send(r#"{"type":"device_copy.enrolment_read","id":8,"body":{}}"#)
                    .await
                    .unwrap();
                wait_until(|| got.lock().unwrap().len() == 6).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let got = got.lock().unwrap();
        assert!(got[3].is::<DeviceEnrolmentChanged>());
        let read = got[5].decode::<DeviceEnrolment>().unwrap().unwrap();
        assert!(read.state.is_none());
    }

    fn count_of(got: &Arc<Mutex<Vec<Envelope>>>, kind: &str) -> usize {
        got.lock()
            .unwrap()
            .iter()
            .filter(|e| e.kind == kind)
            .count()
    }

    #[test]
    fn a_welcome_without_a_device_clears_the_kept_state() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);
        // What a reconnect gets after the credentials were revoked: no `device`.
        let welcome = r#"{"type":"session.welcome","id":2,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h"}}"#;

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                server
                    .send(Frame::Text(
                        r#"{"type":"enrolment.state","id":1,"body":{"parts":[]}}"#.to_owned(),
                    ))
                    .unwrap();
                wait_until(|| count_of(&got, DeviceEnrolmentChanged::TYPE) == 1).await;
                server.send(Frame::Text(welcome.to_owned())).unwrap();
                wait_until(|| count_of(&got, DeviceEnrolmentChanged::TYPE) == 2).await;
                bridge
                    .send(r#"{"type":"device_copy.enrolment_read","id":8,"body":{}}"#)
                    .await
                    .unwrap();
                wait_until(|| count_of(&got, DeviceEnrolment::TYPE) == 1).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let got = got.lock().unwrap();
        let read = got.iter().find(|e| e.is::<DeviceEnrolment>()).unwrap();
        let read = read.decode::<DeviceEnrolment>().unwrap().unwrap();
        assert!(read.state.is_none());
    }

    #[test]
    fn only_a_welcome_to_a_credential_can_refuse_the_sign_in() {
        let unknown = r#"{"type":"session.welcome","id":1,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h"}}"#;
        let known = r#"{"type":"session.welcome","id":1,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d"}}"#;
        for (with_credential, welcome, refused) in [
            (true, unknown, 1),
            (true, known, 0),
            // Not signed in yet: the set-up gets this welcome too.
            (false, unknown, 0),
        ] {
            let address = "wss://example/connection";
            let network = Arc::new(FakeNetwork::new());
            let count = Arc::new(Mutex::new(0));
            let counted = count.clone();
            let mut relay = RelayCore::new(network.clone(), address)
                .with_refused_sign_in_observer(move || *counted.lock().unwrap() += 1);
            if with_credential {
                relay = relay.with_credential(address, None, Credential("kept".into()));
            }
            let relay = Arc::new(relay);
            let bridge = Bridge::new(relay.clone());
            let got = collect(&bridge);
            block_on(async {
                let script = async {
                    let mut server = network.take_server_end().unwrap();
                    server.recv().await.expect("a hello");
                    server.send(Frame::Text(welcome.to_owned())).unwrap();
                    wait_until(|| count_of(&got, Welcome::TYPE) == 1).await;
                };
                run_until_done(relay.run(bridge.ui()), script).await;
            });
            assert_eq!(
                *count.lock().unwrap(),
                refused,
                "{with_credential} {welcome}"
            );
        }
    }

    #[test]
    fn a_listener_that_waits_for_its_own_sign_out_does_not_deadlock() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&got);
        let signer = bridge.clone();
        let asked = std::sync::atomic::AtomicBool::new(false);
        // On the state's notice the screen signs out on another thread and
        // waits for that to finish, inside the listener.
        bridge.subscribe(move |t| {
            let envelope = Envelope::from_json(t).unwrap();
            let changed = envelope.is::<DeviceEnrolmentChanged>();
            sink.lock().unwrap().push(envelope);
            if changed && !asked.swap(true, std::sync::atomic::Ordering::SeqCst) {
                let signer = signer.clone();
                std::thread::spawn(move || {
                    block_on(signer.send(r#"{"type":"session.forget_sign_in","id":3,"body":{}}"#))
                        .unwrap();
                })
                .join()
                .unwrap();
            }
        });

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                server
                    .send(Frame::Text(
                        r#"{"type":"enrolment.state","id":1,"body":{"parts":[]}}"#.to_owned(),
                    ))
                    .unwrap();
                wait_until(|| count_of(&got, ForgetSignIn::TYPE) == 1).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let got = got.lock().unwrap();
        let position = |kind: &str| got.iter().position(|e| e.kind == kind).unwrap();
        assert!(position(EnrolmentState::TYPE) < position(ForgetSignIn::TYPE));
        // The state, its notice, the clear's notice, then the reply.
        assert_eq!(count_of_in(&got, DeviceEnrolmentChanged::TYPE), 2);
    }

    fn count_of_in(got: &[Envelope], kind: &str) -> usize {
        got.iter().filter(|e| e.kind == kind).count()
    }

    #[test]
    fn switching_server_clears_the_kept_state_and_tells_the_ui() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                server
                    .send(Frame::Text(
                        r#"{"type":"enrolment.state","id":1,"body":{"parts":[]}}"#.to_owned(),
                    ))
                    .unwrap();
                wait_until(|| count_of(&got, DeviceEnrolmentChanged::TYPE) == 1).await;
                bridge
                    .send(r#"{"type":"session.connect","id":4,"body":{"address":"other.example"}}"#)
                    .await
                    .unwrap();
                wait_until(|| count_of(&got, DeviceEnrolmentChanged::TYPE) == 2).await;
                bridge
                    .send(r#"{"type":"device_copy.enrolment_read","id":9,"body":{}}"#)
                    .await
                    .unwrap();
                wait_until(|| count_of(&got, DeviceEnrolment::TYPE) == 1).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let got = got.lock().unwrap();
        let read = got.iter().find(|e| e.is::<DeviceEnrolment>()).unwrap();
        assert!(
            read.decode::<DeviceEnrolment>()
                .unwrap()
                .unwrap()
                .state
                .is_none()
        );
    }

    #[test]
    fn a_state_frame_never_reaches_the_ui_after_the_sign_out_reply() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                for frame in [
                    r#"{"type":"enrolment.state","id":1,"body":{"parts":[]}}"#,
                    r#"{"type":"health.pong","id":2,"body":{}}"#,
                ] {
                    server.send(Frame::Text(frame.to_owned())).unwrap();
                }
                bridge
                    .send(r#"{"type":"session.forget_sign_in","id":3,"body":{}}"#)
                    .await
                    .unwrap();
                wait_until(|| {
                    count_of(&got, ForgetSignIn::TYPE) == 1 && count_of(&got, Pong::TYPE) == 1
                })
                .await;
                bridge
                    .send(r#"{"type":"device_copy.enrolment_read","id":9,"body":{}}"#)
                    .await
                    .unwrap();
                wait_until(|| count_of(&got, DeviceEnrolment::TYPE) == 1).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let got = got.lock().unwrap();
        let position = |kind: &str| got.iter().position(|e| e.kind == kind);
        if let Some(state) = position(EnrolmentState::TYPE) {
            assert!(state < position(ForgetSignIn::TYPE).unwrap());
            // A kept state that the sign-out cleared is announced.
            assert!(position(DeviceEnrolmentChanged::TYPE).is_some());
        }
        let read = got.iter().find(|e| e.is::<DeviceEnrolment>()).unwrap();
        assert!(
            read.decode::<DeviceEnrolment>()
                .unwrap()
                .unwrap()
                .state
                .is_none()
        );
    }

    #[test]
    fn binary_frames_reach_the_observer_and_the_host_can_send_its_own() {
        let network = Arc::new(FakeNetwork::new());
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&heard);
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_binary_observer(move |bytes| sink.lock().unwrap().push(bytes)),
        );
        let bridge = Bridge::new(relay.clone());

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                // After the hello alone the device is not signed in: no audio.
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                let session = SessionId(1);
                assert!(!relay.send_binary(session, vec![9, 8]).await);
                server
                    .send(Frame::Text(
                        r#"{"type":"session.welcome","id":1,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d1"}}"#
                            .to_owned(),
                    ))
                    .unwrap();
                while !relay.send_binary(session, vec![9, 8]).await {
                    wait_until(|| lock(&relay.state).signed_in).await;
                }
                match server.recv().await {
                    Some(Frame::Binary(bytes)) => assert_eq!(bytes, vec![9, 8]),
                    other => panic!("expected a binary frame, got {other:?}"),
                }
                assert!(relay.send_message_in(session, &Ping {}).await);
                // Another connection's number is refused.
                assert!(!relay.send_binary(SessionId(2), vec![1]).await);
                assert_eq!(text(server.recv().await).kind, Ping::TYPE);

                server.send(Frame::Binary(vec![1, 2, 3])).unwrap();
                wait_until(|| !heard.lock().unwrap().is_empty()).await;
                network.cut();
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        assert_eq!(*heard.lock().unwrap(), vec![vec![1, 2, 3]]);
    }

    #[test]
    fn the_session_observer_hears_that_a_connection_ended() {
        let network = Arc::new(FakeNetwork::new());
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection").with_session_observer(
                move |event| {
                    if !matches!(event, SessionEvent::Started(_)) {
                        sink.lock().unwrap().push(event);
                    }
                },
            ),
        );
        let bridge = Bridge::new(relay.clone());

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                assert!(events.lock().unwrap().is_empty());
                network.cut();
                wait_until(|| events.lock().unwrap().len() == 1).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        assert_eq!(
            *events.lock().unwrap(),
            vec![SessionEvent::Ended(SessionId(1))]
        );
    }

    /// Every send after the hello waits for ever.
    struct StuckSendNetwork {
        inner: FakeNetwork,
    }

    struct StuckSendConnection(Box<dyn Connection>);

    #[async_trait::async_trait]
    impl Network for StuckSendNetwork {
        async fn connect(
            &self,
            address: &str,
        ) -> Result<Box<dyn Connection>, heem_core::ports::PortError> {
            Ok(Box::new(StuckSendConnection(
                self.inner.connect(address).await?,
            )))
        }
    }

    #[async_trait::async_trait]
    impl Connection for StuckSendConnection {
        async fn send(&self, frame: Frame) -> Result<(), heem_core::ports::PortError> {
            if matches!(&frame, Frame::Text(t) if t.contains("session.hello")) {
                return self.0.send(frame).await;
            }
            futures::future::pending().await
        }

        fn incoming(&self) -> heem_core::ports::Stream<'static, Frame> {
            self.0.incoming()
        }

        async fn close(&self) {
            self.0.close().await;
        }
    }

    #[test]
    fn a_stalled_send_does_not_hold_up_a_switch_to_another_server() {
        let network = Arc::new(StuckSendNetwork {
            inner: FakeNetwork::new(),
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let relay = Arc::new(
            RelayCore::waiting(network.clone())
                .with_sync(SyncClient::new(heem_core::fakes::memory_sync_stores()))
                .with_session_observer(move |event| {
                    if !matches!(event, SessionEvent::Started(_)) {
                        sink.lock().unwrap().push(event);
                    }
                }),
        );
        let bridge = Bridge::new(relay.clone());
        let _got = collect(&bridge);

        block_on(async {
            bridge.send(&connect_json(1, "one:1")).await.unwrap();
            let script = async {
                let mut first = loop {
                    if let Some(server) = network.inner.take_server_end() {
                        break server;
                    }
                    let polled = std::cell::Cell::new(false);
                    wait_until(|| polled.replace(true)).await;
                };
                assert_eq!(text(first.recv().await).kind, "session.hello");
                // The welcome starts sync, whose first send never completes.
                first
                    .send(Frame::Text(
                        r#"{"type":"session.welcome","id":1,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d1"}}"#
                            .to_owned(),
                    ))
                    .unwrap();
                wait_until(|| events.lock().unwrap().len() == 1).await;
                bridge.send(&connect_json(2, "two:2")).await.unwrap();
                let mut second = loop {
                    if let Some(server) = network.inner.take_server_end() {
                        break server;
                    }
                    let polled = std::cell::Cell::new(false);
                    wait_until(|| polled.replace(true)).await;
                };
                assert_eq!(text(second.recv().await).kind, "session.hello");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        assert_eq!(
            *events.lock().unwrap(),
            vec![
                SessionEvent::SignedIn(SessionId(1)),
                SessionEvent::Ended(SessionId(1))
            ]
        );
    }

    #[test]
    fn an_answer_to_the_own_removal_counts_when_the_connection_ends_during_a_sync() {
        let network = Arc::new(StuckSendNetwork {
            inner: FakeNetwork::new(),
        });
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&heard);
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_sync(SyncClient::new(heem_core::fakes::memory_sync_stores()))
                .with_removal_observer(move |answer| sink.lock().unwrap().push(answer)),
        );
        let bridge = Bridge::new(relay.clone());
        let _got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.inner.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                // The grant starts sync, whose first send never completes.
                server.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| lock(&relay.state).signed_in).await;
                let revoke = RevokeDevice {
                    device: DeviceId("device-1".into()),
                    keeps_device: false,
                };
                let revoke = Envelope::new(MessageId(7), &revoke).unwrap();
                let revoke = revoke.to_json().unwrap();
                // This send never completes either, but the removal is noted.
                let sent = std::pin::pin!(bridge.send(&revoke));
                let noted = std::pin::pin!(wait_until(|| lock(&relay.state).own_revoke.is_some()));
                select(sent, noted).await;
                let wire = lock(&relay.state).own_revoke.unwrap();
                let done = Envelope::reply(MessageId(2), wire, &DeviceDone {}).unwrap();
                server.send(Frame::Text(done.to_json().unwrap())).unwrap();
                network.inner.cut();
                wait_until(|| lock(&relay.state).ready.is_none()).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        assert_eq!(heard.lock().unwrap().last(), Some(&OwnRemoval::Removed));
    }

    #[test]
    fn a_send_through_a_dead_session_handle_fails() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                let handle = relay.session_sender().unwrap();
                assert!(handle.send_message(&Ping {}).await);
                assert_eq!(text(server.recv().await).kind, Ping::TYPE);
                // The connection ends: the handle is dead.
                network.cut();
                wait_until(|| lock(&relay.state).ready.is_none()).await;
                assert!(!handle.send_message(&Ping {}).await);
                assert!(!handle.send_binary(vec![1]).await);
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn ending_a_session_through_its_handle_ends_it_and_the_relay_dials_again() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                server.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| lock(&relay.state).retry_url.is_some()).await;
                let handle = relay.session_sender().unwrap();
                handle.end_session().await;
                wait_until(|| lock(&relay.state).ready.is_none()).await;
                assert!(!handle.send_message(&Ping {}).await);
                let mut again = loop {
                    if let Some(server) = network.take_server_end() {
                        break server;
                    }
                    turns(1).await;
                };
                assert_eq!(text(again.recv().await).kind, "session.hello");
                // A handle of the ended session ends nothing of the new one.
                handle.end_session().await;
                turns(5).await;
                assert!(lock(&relay.state).session.is_some());
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    /// The text of a `signin.granted`, as the server sends it.
    fn granted_json() -> String {
        let granted = Granted {
            credential: Credential("secret".into()),
            device: DeviceId("device-1".into()),
            person: None,
            role: None,
        };
        Envelope::new(MessageId(1), &granted)
            .unwrap()
            .to_json()
            .unwrap()
    }

    /// Let the other futures run a few turns.
    async fn turns(count: u32) {
        let seen = std::cell::Cell::new(0);
        wait_until(|| {
            seen.set(seen.get() + 1);
            seen.get() > count
        })
        .await;
    }

    #[test]
    fn the_removal_observer_hears_the_answers_to_the_own_devices_revoke_only() {
        let network = Arc::new(FakeNetwork::new());
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&heard);
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_removal_observer(move |removed| sink.lock().unwrap().push(removed)),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                text(server.recv().await);
                server.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| !heard.lock().unwrap().is_empty()).await;
                let revoke = async |server: &mut ServerEnd, device: &str| {
                    let revoke = RevokeDevice {
                        device: DeviceId(device.into()),
                        keeps_device: false,
                    };
                    let asked = Envelope::new(MessageId(7), &revoke).unwrap();
                    bridge.send(&asked.to_json().unwrap()).await.unwrap();
                    text(server.recv().await).id
                };
                let answer = async |server: &mut ServerEnd, answer: Envelope| {
                    let seen = count_of(&got, &answer.kind);
                    server.send(Frame::Text(answer.to_json().unwrap())).unwrap();
                    wait_until(|| count_of(&got, &answer.kind) > seen).await;
                };
                let done = |wire| Envelope::reply(MessageId(2), wire, &DeviceDone {}).unwrap();

                let other = revoke(&mut server, "device-2").await;
                answer(&mut server, done(other)).await;
                let wire = revoke(&mut server, "device-1").await;
                let needed =
                    Envelope::reply(MessageId(2), wire, &AdminConfirmationNeeded {}).unwrap();
                answer(&mut server, needed).await;
                let wire = revoke(&mut server, "device-1").await;
                let denied = PermissionDenied {
                    reason: "no".to_owned(),
                };
                let denied = Envelope::reply(MessageId(2), wire, &denied).unwrap();
                answer(&mut server, denied).await;
                // A broken body and an unexpected type are no answer.
                let wire = revoke(&mut server, "device-1").await;
                let mut broken = done(wire);
                broken.body = "broken".into();
                answer(&mut server, broken).await;
                let wire = revoke(&mut server, "device-1").await;
                let unexpected = DeviceEnrolmentChanged {};
                let unexpected = Envelope::reply(MessageId(2), wire, &unexpected).unwrap();
                answer(&mut server, unexpected).await;
                let wire = revoke(&mut server, "device-1").await;
                answer(&mut server, done(wire)).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        // The sign-in, then each own removal and its answer.
        use OwnRemoval::{ConfirmationNeeded, Refused, Removed, Unanswered};
        assert_eq!(
            *heard.lock().unwrap(),
            [
                Unanswered,
                Unanswered,
                ConfirmationNeeded,
                Unanswered,
                Refused,
                Unanswered,
                Unanswered,
                Unanswered,
                Removed
            ]
        );
    }

    #[test]
    fn the_code_check_observer_hears_an_accept_of_its_own_check_on_that_connection_only() {
        let network = Arc::new(FakeNetwork::new());
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&heard);
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_code_check_observer(move |check| sink.lock().unwrap().push(check)),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                text(server.recv().await);
                server.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| lock(&relay.state).signed_in).await;
                let check = async |server: &mut ServerEnd| {
                    let check = AdminConfirmationCheckCode {
                        code: "123456".to_owned(),
                    };
                    let asked = Envelope::new(MessageId(7), &check).unwrap();
                    bridge.send(&asked.to_json().unwrap()).await.unwrap();
                    text(server.recv().await).id
                };
                let accept = async |server: &mut ServerEnd, wire| {
                    let accepted = AdminConfirmationAccepted {
                        valid_for_seconds: 300,
                    };
                    let answer = Envelope::reply(MessageId(2), wire, &accepted).unwrap();
                    let seen = count_of(&got, &answer.kind);
                    server.send(Frame::Text(answer.to_json().unwrap())).unwrap();
                    wait_until(|| count_of(&got, &answer.kind) > seen).await;
                };

                let older = check(&mut server).await;
                let newer = check(&mut server).await;
                // Not the newest check, and nothing this app asked: no yes.
                accept(&mut server, older).await;
                accept(&mut server, MessageId(9999)).await;
                accept(&mut server, newer).await;
                // A check of a connection that ended is not answered later.
                let lost = check(&mut server).await;
                network.cut();
                wait_until(|| lock(&relay.state).ready.is_none()).await;
                let mut again = loop {
                    if let Some(server) = network.take_server_end() {
                        break server;
                    }
                    turns(1).await;
                };
                text(again.recv().await);
                again.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| lock(&relay.state).signed_in).await;
                accept(&mut again, lost).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        use OwnCodeCheck::{Accepted, Sent};
        assert_eq!(*heard.lock().unwrap(), [Sent, Sent, Accepted, Sent]);
    }

    #[test]
    fn the_call_hook_hears_a_start_and_every_way_a_call_ends() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&heard);
        relay.on_call(move |on| sink.lock().unwrap().push(on));
        let bridge = Bridge::new(relay.clone());
        let heard_so_far = || std::mem::take(&mut *heard.lock().unwrap());

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                text(server.recv().await);
                server.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| lock(&relay.state).signed_in).await;
                let start = async |server: &mut ServerEnd| {
                    let start = r#"{"type":"call.start","id":7,"body":{"assistant":"a"}}"#;
                    bridge.send(start).await.unwrap();
                    text(server.recv().await).id
                };
                let end = r#"{"type":"call.end","id":8,"body":{}}"#;
                let denied = |wire| {
                    let denied = PermissionDenied {
                        reason: "no".to_owned(),
                    };
                    let denied = Envelope::reply(MessageId(2), wire, &denied).unwrap();
                    Frame::Text(denied.to_json().unwrap())
                };

                // The person ends it. An end without a call is no news.
                let earlier = start(&mut server).await;
                bridge.send(end).await.unwrap();
                bridge.send(end).await.unwrap();
                assert_eq!(heard_so_far(), [true, false], "End");
                text(server.recv().await);
                text(server.recv().await);

                // The server closes it. The late close of the earlier call and
                // the close of a typed conversation leave it on.
                let wire = start(&mut server).await;
                let closed = |re| {
                    let mut closed = Envelope::new(MessageId(3), &Closed {}).unwrap();
                    closed.re = re;
                    Frame::Text(closed.to_json().unwrap())
                };
                server.send(closed(Some(earlier))).unwrap();
                server.send(closed(None)).unwrap();
                turns(20).await;
                assert_eq!(heard_so_far(), [true], "another close");
                server.send(closed(Some(wire))).unwrap();
                wait_until(|| !heard.lock().unwrap().is_empty()).await;
                assert_eq!(heard_so_far(), [false], "voice.closed");

                // The server refuses it. A refusal of something else is not one.
                let wire = start(&mut server).await;
                server.send(denied(MessageId(9999))).unwrap();
                turns(20).await;
                assert_eq!(heard_so_far(), [true], "another refusal");
                server.send(denied(wire)).unwrap();
                wait_until(|| !heard.lock().unwrap().is_empty()).await;
                assert_eq!(heard_so_far(), [false], "refused");

                // The page went away: the server is told too.
                start(&mut server).await;
                relay.end_call().await;
                assert_eq!(heard_so_far(), [true, false], "page gone");
                assert_eq!(text(server.recv().await).kind, "call.end");

                // A conversation of the wake word is no call: only the server
                // knows of it, so it is told anyway.
                relay.end_call().await;
                let session = lock(&relay.state).session.unwrap();
                assert!(relay.end_conversation(session).await);
                assert!(!relay.end_conversation(SessionId(9999)).await, "another");
                assert_eq!(text(server.recv().await).kind, "call.end");
                assert!(heard_so_far().is_empty(), "no call was on");

                // The connection is lost.
                start(&mut server).await;
                network.cut();
                wait_until(|| heard.lock().unwrap().len() == 2).await;
                assert_eq!(heard_so_far(), [true, false], "connection lost");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn a_lost_signed_in_connection_is_tried_again() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                server.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| lock(&relay.state).retry_url.is_some()).await;
                network.cut();
                // The relay waits one second, then connects again.
                wait_until(|| lock(&relay.state).ready.is_none()).await;
                let mut again = loop {
                    if let Some(server) = network.take_server_end() {
                        break server;
                    }
                    turns(1).await;
                };
                assert_eq!(text(again.recv().await).kind, "session.hello");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn a_retry_ends_the_wait_and_does_nothing_while_connected() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());
        let retry = r#"{"type":"session.retry","id":7,"body":{}}"#;

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                server.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| lock(&relay.state).retry_url.is_some()).await;
                // Connected: nothing happens, and nothing is kept for later.
                bridge.send(retry).await.unwrap();
                network.cut();
                wait_until(|| lock(&relay.state).retry_now.is_some()).await;
                turns(100).await;
                assert!(network.take_server_end().is_none());

                let asked = std::time::Instant::now();
                bridge.send(retry).await.unwrap();
                let mut again = loop {
                    if let Some(server) = network.take_server_end() {
                        break server;
                    }
                    turns(1).await;
                };
                assert!(asked.elapsed() < RECONNECT_FIRST_WAIT / 2);
                assert_eq!(text(again.recv().await).kind, "session.hello");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    /// The first dial fails, later ones reach the fake network.
    struct FailFirstNetwork {
        inner: FakeNetwork,
        dials: Mutex<u32>,
    }

    #[async_trait::async_trait]
    impl Network for FailFirstNetwork {
        async fn connect(
            &self,
            address: &str,
        ) -> Result<Box<dyn Connection>, heem_core::ports::PortError> {
            {
                let mut dials = self.dials.lock().unwrap();
                *dials += 1;
                if *dials == 1 {
                    return Err(heem_core::ports::PortError::unavailable("no route"));
                }
            }
            self.inner.connect(address).await
        }
    }

    #[test]
    fn a_kept_sign_in_is_retried_after_a_failed_first_dial() {
        let network = Arc::new(FailFirstNetwork {
            inner: FakeNetwork::new(),
            dials: Mutex::new(0),
        });
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection").with_credential(
                "wss://example/connection",
                None,
                Credential("kept".into()),
            ),
        );
        let bridge = Bridge::new(relay.clone());

        block_on(async {
            let script = async {
                let mut server = loop {
                    if let Some(server) = network.inner.take_server_end() {
                        break server;
                    }
                    turns(1).await;
                };
                assert_eq!(text(server.recv().await).kind, "session.hello");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn a_server_that_never_signed_in_is_not_tried_again() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                network.cut();
                wait_until(|| lock(&relay.state).ready.is_none()).await;
                // Longer than the first wait to reconnect.
                Delay::new(RECONNECT_FIRST_WAIT * 3 / 2).await;
                assert!(network.take_server_end().is_none());
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn the_web_admins_server_is_tried_again_before_a_sign_in() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection").retrying_start_address(),
        );
        let bridge = Bridge::new(relay.clone());

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                text(server.recv().await);
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                // The page asks for a new connection: the old one is replaced.
                bridge.send(&connect_json(1, "example")).await.unwrap();
                let mut second = loop {
                    if let Some(server) = network.take_server_end() {
                        break server;
                    }
                    turns(1).await;
                };
                text(second.recv().await);
                // A welcome, without a sign-in, is enough to start the wait anew.
                assert!(!lock(&relay.state).resets_wait);
                let welcome = r#"{"type":"session.welcome","id":2,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h"}}"#;
                second.send(Frame::Text(welcome.to_owned())).unwrap();
                wait_until(|| lock(&relay.state).resets_wait).await;
                // That one is lost: it is tried again by itself.
                network.cut();
                let mut third = loop {
                    if let Some(server) = network.take_server_end() {
                        break server;
                    }
                    turns(1).await;
                };
                assert_eq!(text(third.recv().await).kind, "session.hello");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn a_server_chosen_by_the_ui_is_tried_again_and_a_new_choice_preempts_the_wait() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::waiting(network.clone()));
        let bridge = Bridge::new(relay.clone());
        let _got = collect(&bridge);

        block_on(async {
            bridge.send(&connect_json(1, "one:1")).await.unwrap();
            let script = async {
                let mut server = network.take_server_end().unwrap();
                text(server.recv().await);
                server.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| lock(&relay.state).retry_url.is_some()).await;
                network.cut();
                wait_until(|| lock(&relay.state).ready.is_none()).await;
                // A new choice goes at once, and the old server is forgotten.
                bridge.send(&connect_json(2, "two:2")).await.unwrap();
                let mut second = loop {
                    if let Some(server) = network.take_server_end() {
                        break server;
                    }
                    turns(1).await;
                };
                assert_eq!(text(second.recv().await).kind, "session.hello");
                assert_eq!(
                    lock(&relay.state).retry_url,
                    None,
                    "a server not yet signed in is not the one to retry"
                );
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn a_waiting_relay_connects_on_session_connect_and_tells_the_host() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::waiting(network.clone()).with_credential(
            connection_url("heem.local:8443"),
            None,
            Credential("kept".into()),
        ));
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
                    role: None,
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
                server.send(Frame::Text(granted_json())).unwrap();
                wait_until(|| lock(&relay.state).retry_url.is_some()).await;
                network.cut();
                // The same relay run connects again, with the saved credential.
                let mut again = loop {
                    if let Some(server) = network.take_server_end() {
                        break server;
                    }
                    turns(1).await;
                };
                let hello = text(again.recv().await).decode::<Hello>().unwrap().unwrap();
                assert_eq!(hello.credential, Some(Credential("secret".into())));
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn a_new_grant_drops_the_credentials_of_other_servers() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::waiting(network.clone()));
        let bridge = Bridge::new(relay.clone());
        let _got = collect(&bridge);

        block_on(async {
            let script = async {
                for (id, address) in [(1, "one:1"), (2, "two:2")] {
                    bridge.send(&connect_json(id, address)).await.unwrap();
                    let mut server = loop {
                        if let Some(server) = network.take_server_end() {
                            break server;
                        }
                        let polled = std::cell::Cell::new(false);
                        wait_until(|| polled.replace(true)).await;
                    };
                    text(server.recv().await);
                    let granted = Granted {
                        credential: Credential(address.into()),
                        device: DeviceId("device-1".into()),
                        person: None,
                        role: None,
                    };
                    let envelope = Envelope::new(MessageId(1), &granted).unwrap();
                    server
                        .send(Frame::Text(envelope.to_json().unwrap()))
                        .unwrap();
                    let url = connection_url(address);
                    wait_until(|| lock(&relay.state).credentials.contains_key(&url)).await;
                }
                let state = lock(&relay.state);
                assert_eq!(state.credentials.len(), 1);
                assert!(state.credentials.contains_key(&connection_url("two:2")));
            };
            run_until_done(relay.run(bridge.ui()), script).await;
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
    fn a_credential_is_sent_only_to_its_own_server() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::waiting(network.clone()).with_credential(
            connection_url("one:1"),
            None,
            Credential("ka".into()),
        ));
        let bridge = Bridge::new(relay.clone());
        let _got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut credentials = Vec::new();
                for (id, address) in [(1, "one:1"), (2, "two:2"), (3, "one:1")] {
                    bridge.send(&connect_json(id, address)).await.unwrap();
                    // FakeNetwork connects at once; give the relay time to dial.
                    let mut server = loop {
                        if let Some(server) = network.take_server_end() {
                            break server;
                        }
                        let polled = std::cell::Cell::new(false);
                        wait_until(|| polled.replace(true)).await;
                    };
                    let hello = text(server.recv().await);
                    credentials.push(hello.decode::<Hello>().unwrap().unwrap().credential);
                }
                assert_eq!(
                    credentials,
                    [
                        Some(Credential("ka".into())),
                        None,
                        Some(Credential("ka".into()))
                    ]
                );
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    /// The first dial waits until the test opens the gate. Later dials go through.
    struct GatedNetwork {
        inner: FakeNetwork,
        dials: std::sync::atomic::AtomicUsize,
        open: std::sync::atomic::AtomicBool,
    }

    #[async_trait::async_trait]
    impl Network for GatedNetwork {
        async fn connect(
            &self,
            address: &str,
        ) -> Result<Box<dyn Connection>, heem_core::ports::PortError> {
            use std::sync::atomic::Ordering;
            if self.dials.fetch_add(1, Ordering::SeqCst) == 0 {
                wait_until(|| self.open.load(Ordering::SeqCst)).await;
            }
            self.inner.connect(address).await
        }
    }

    #[test]
    fn a_message_after_a_newer_connect_goes_to_the_newer_server() {
        use std::sync::atomic::Ordering;
        let network = Arc::new(GatedNetwork {
            inner: FakeNetwork::new(),
            dials: 0.into(),
            open: false.into(),
        });
        let relay = Arc::new(RelayCore::waiting(network.clone()));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            bridge.send(&connect_json(1, "one:1")).await.unwrap();
            let script = async {
                // The first server is still being dialed.
                wait_until(|| network.dials.load(Ordering::SeqCst) == 1).await;
                bridge.send(&connect_json(2, "two:2")).await.unwrap();
                bridge
                    .send(r#"{"type":"health.ping","id":9,"body":{}}"#)
                    .await
                    .unwrap();
                network.open.store(true, Ordering::SeqCst);
                wait_until(|| network.dials.load(Ordering::SeqCst) == 2).await;
                // The first attempt was abandoned; the second one has the message.
                let mut server = network.inner.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                assert_eq!(text(server.recv().await).kind, "health.ping");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
        assert!(got.lock().unwrap().is_empty());
    }

    #[test]
    fn a_credential_is_not_sent_when_the_key_differs_from_its_pin() {
        let network = Arc::new(FakeNetwork::new());
        let key = Arc::new(Mutex::new(Some("key-a".to_owned())));
        let sink = Arc::clone(&key);
        let relay = Arc::new(
            RelayCore::waiting(network.clone())
                .with_credential(
                    connection_url("one:1"),
                    Some("key-a".into()),
                    Credential("ka".into()),
                )
                .with_connection_key(move || sink.lock().unwrap().clone()),
        );
        let bridge = Bridge::new(relay.clone());
        let _got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut credentials = Vec::new();
                for (id, current) in [(1, "key-a"), (2, "key-b")] {
                    *key.lock().unwrap() = Some(current.to_owned());
                    bridge.send(&connect_json(id, "one:1")).await.unwrap();
                    let mut server = loop {
                        if let Some(server) = network.take_server_end() {
                            break server;
                        }
                        let polled = std::cell::Cell::new(false);
                        wait_until(|| polled.replace(true)).await;
                    };
                    let hello = text(server.recv().await);
                    credentials.push(hello.decode::<Hello>().unwrap().unwrap().credential);
                }
                assert_eq!(credentials, [Some(Credential("ka".into())), None]);
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    /// Every dial waits for ever.
    struct StalledNetwork {
        inner: FakeNetwork,
        dials: std::sync::atomic::AtomicUsize,
    }

    #[async_trait::async_trait]
    impl Network for StalledNetwork {
        async fn connect(
            &self,
            address: &str,
        ) -> Result<Box<dyn Connection>, heem_core::ports::PortError> {
            use std::sync::atomic::Ordering;
            if self.dials.fetch_add(1, Ordering::SeqCst) == 0 {
                futures::future::pending::<()>().await;
            }
            self.inner.connect(address).await
        }
    }

    #[test]
    fn a_stalled_dial_is_dropped_when_a_newer_connect_arrives() {
        use std::sync::atomic::Ordering;
        let network = Arc::new(StalledNetwork {
            inner: FakeNetwork::new(),
            dials: 0.into(),
        });
        let relay = Arc::new(RelayCore::waiting(network.clone()));
        let bridge = Bridge::new(relay.clone());
        let _got = collect(&bridge);

        block_on(async {
            bridge.send(&connect_json(1, "one:1")).await.unwrap();
            let script = async {
                wait_until(|| network.dials.load(Ordering::SeqCst) == 1).await;
                bridge.send(&connect_json(2, "two:2")).await.unwrap();
                wait_until(|| network.dials.load(Ordering::SeqCst) == 2).await;
                let mut server = loop {
                    if let Some(server) = network.inner.take_server_end() {
                        break server;
                    }
                    let polled = std::cell::Cell::new(false);
                    wait_until(|| polled.replace(true)).await;
                };
                assert_eq!(text(server.recv().await).kind, "session.hello");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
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
    fn an_approval_answer_is_refused_at_once_without_a_connection() {
        let relay = Arc::new(RelayCore::waiting(Arc::new(DownNetwork)));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            // While a connection is being made, other messages wait for it.
            bridge.send(&connect_json(4, "one:1")).await.unwrap();
            bridge
                .send(r#"{"type":"notifications.acted","id":5,"body":{"notification_id":"n","action":{"type":"approve"}}}"#)
                .await
                .unwrap();
        });

        let got = got.lock().unwrap();
        assert_eq!(got[0].kind, NotificationAnswerNotSent::TYPE);
        assert_eq!(got[0].re, Some(MessageId(5)));
        assert!(lock(&relay.state).waiting.is_empty());
    }

    #[test]
    fn an_email_reply_never_waits_for_a_connection() {
        let relay = Arc::new(RelayCore::waiting(Arc::new(DownNetwork)));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            bridge.send(&connect_json(4, "one:1")).await.unwrap();
            bridge
                .send(r#"{"type":"email.reply_send","id":5,"body":{"notification_id":"n","attempt_key":"k","reply_address":"a@example.org","reply_text":"Yes"}}"#)
                .await
                .unwrap();
        });

        let got = got.lock().unwrap();
        assert_eq!(got[0].kind, EmailReplyResult::TYPE);
        assert_eq!(got[0].re, Some(MessageId(5)));
        assert_eq!(got[0].body["outcome"], "no_connection");
        assert_eq!(got[0].body["attempt_key"], "k");
        assert!(lock(&relay.state).waiting.is_empty());
    }

    #[test]
    fn an_admins_code_never_waits_for_a_connection() {
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(RelayCore::new(network.clone(), "wss://example/connection"));
        let bridge = Bridge::new(relay.clone());

        block_on(async {
            for message in [
                r#"{"type":"admin_confirmation.request_code","id":1,"body":{}}"#,
                r#"{"type":"admin_confirmation.check_code","id":2,"body":{"code":"123456"}}"#,
                r#"{"type":"health.ping","id":3,"body":{}}"#,
            ] {
                bridge.send(message).await.unwrap();
            }
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                // The queue keeps its order: the two before it did not wait.
                assert_eq!(text(server.recv().await).kind, "health.ping");
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    /// A connection whose every write fails, maybe after the frame left.
    struct BrokenConnection;

    #[async_trait::async_trait]
    impl Connection for BrokenConnection {
        async fn send(&self, _frame: Frame) -> Result<(), heem_core::ports::PortError> {
            Err(heem_core::ports::PortError::unavailable("flush failed"))
        }

        fn incoming(&self) -> heem_core::ports::Stream<'static, Frame> {
            futures::stream::empty().boxed()
        }

        async fn close(&self) {}
    }

    #[test]
    fn a_failed_write_does_not_say_that_an_approval_answer_was_not_sent() {
        let relay = Arc::new(RelayCore::waiting(Arc::new(DownNetwork)));
        lock(&relay.state).ready = Some(Arc::new(BrokenConnection));
        let bridge = Bridge::new(relay);
        let got = collect(&bridge);

        block_on(async {
            bridge
                .send(r#"{"type":"notifications.acted","id":5,"body":{"notification_id":"n","action":{"type":"approve"}}}"#)
                .await
                .unwrap();
        });

        assert!(got.lock().unwrap().is_empty());
    }

    #[test]
    fn a_later_answer_after_waiting_keeps_its_re() {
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
                let mut waiting = Envelope::new(
                    MessageId(1),
                    &WaitingForApproval {
                        waiting_token: "token".into(),
                        match_number: 42,
                    },
                )
                .unwrap();
                waiting.re = Some(request.id);
                let granted = Granted {
                    credential: Credential("new".into()),
                    device: DeviceId("device-1".into()),
                    person: None,
                    role: None,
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
                wait_until(|| got.lock().unwrap().len() >= 2).await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        let got = got.lock().unwrap();
        assert!(got[0].is::<WaitingForApproval>());
        assert_eq!(got[0].re, Some(MessageId(7)));
        assert!(got[1].is::<Granted>());
        assert_eq!(got[1].re, Some(MessageId(7)));
    }

    fn page_location_json(id: u64, location: &str) -> String {
        format!(
            r#"{{"type":"session.page_location","id":{id},"body":{{"location":"{location}"}}}}"#
        )
    }

    #[test]
    fn a_reload_keeps_the_sign_in_and_the_page_location() {
        use heem_core::fakes::{MemoryLastPage, MemorySignIn};
        let sign_in = Arc::new(MemorySignIn::new());
        let last_page = Arc::new(MemoryLastPage::new());
        let network = Arc::new(FakeNetwork::new());

        block_on(async {
            let relay = Arc::new(
                RelayCore::new(network.clone(), "wss://example/connection")
                    .with_stores(sign_in.clone(), last_page.clone()),
            );
            let bridge = Bridge::new(relay.clone());
            // The page location is kept and never goes to the server.
            bridge
                .send(&page_location_json(1, "setup/ai"))
                .await
                .unwrap();
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                let granted = Granted {
                    credential: Credential("secret".into()),
                    device: DeviceId("device-1".into()),
                    person: None,
                    role: None,
                };
                let envelope = Envelope::new(MessageId(1), &granted).unwrap();
                server
                    .send(Frame::Text(envelope.to_json().unwrap()))
                    .unwrap();
                network.cut();
                wait_until(|| {
                    let state = lock(&relay.state);
                    !state.credentials.is_empty() && state.ready.is_none()
                })
                .await;
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });

        // A reload: a new relay with the same stores, no new sign-in.
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_stores(sign_in.clone(), last_page.clone()),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);
        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                let hello = text(server.recv().await)
                    .decode::<Hello>()
                    .unwrap()
                    .unwrap();
                assert_eq!(hello.credential, Some(Credential("secret".into())));
                network.cut();
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
        let got = got.lock().unwrap();
        // The kept page location reaches the UI first, without `re`.
        assert_eq!(got[0].kind, PageLocation::TYPE);
        assert_eq!(got[0].re, None);
        assert_eq!(
            got[0].decode::<PageLocation>().unwrap().unwrap().location,
            "setup/ai"
        );
    }

    #[test]
    fn the_sync_client_follows_pushes_reads_and_settles_the_outbox() {
        use heem_core::fakes::memory_sync_stores;
        use heem_protocol::ids::{ChangeId, LogId, Seq, Timestamp};
        use heem_protocol::sync::{
            Accepted, Change, Events, Follow, LogEvent, Push, PushResult, ReadTo,
        };

        let stores = memory_sync_stores();
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_sync(SyncClient::new(stores.clone())),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);
        let change = Change {
            change: ChangeId("c1".to_owned()),
            log: LogId::Household,
            record_key: None,
            based_on: None,
            creates_record: false,
            kind: "list.item_added".to_owned(),
            data: serde_json::json!({}),
        };

        block_on(async {
            stores.outbox.add(change.clone()).await.unwrap();
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                let send = |id: u64, kind: &str, body: String| {
                    Frame::Text(format!(r#"{{"type":"{kind}","id":{id},"body":{body}}}"#))
                };
                server
                    .send(send(
                        1,
                        "session.welcome",
                        r#"{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d1"}"#
                            .to_owned(),
                    ))
                    .unwrap();
                let follow = text(server.recv().await);
                assert!(follow.is::<Follow>());
                let push = text(server.recv().await);
                assert_eq!(
                    push.decode::<Push>().unwrap().unwrap().changes,
                    std::slice::from_ref(&change)
                );

                let events = Events {
                    log: LogId::Household,
                    events: vec![LogEvent {
                        seq: Seq(1),
                        kind: "list.item_added".to_owned(),
                        record_key: None,
                        by: None,
                        at: Timestamp(1),
                        data: serde_json::json!({}),
                    }],
                };
                let body = serde_json::to_string(&events).unwrap();
                server.send(send(2, "sync.events", body)).unwrap();
                let read_to = text(server.recv().await)
                    .decode::<ReadTo>()
                    .unwrap()
                    .unwrap();
                assert_eq!(read_to.seq, Seq(1));

                let result = PushResult {
                    accepted: vec![Accepted {
                        change: change.change.clone(),
                        seq: Seq(2),
                    }],
                    refused: Vec::new(),
                };
                let body = serde_json::to_string(&result).unwrap();
                server.send(send(3, "sync.push_result", body)).unwrap();
                // Frames are handled in order: once the pong after it reaches
                // the UI, the push result has been settled.
                server.send(send(4, Pong::TYPE, "{}".to_owned())).unwrap();
                wait_until(|| got.lock().unwrap().iter().any(|e| e.is::<Pong>())).await;
                assert!(stores.outbox.waiting().await.unwrap().is_empty());
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn a_change_added_while_connected_is_pushed_once_until_it_is_answered() {
        use heem_core::fakes::memory_sync_stores;
        use heem_protocol::ids::{ChangeId, LogId, Seq};
        use heem_protocol::sync::{Accepted, Change, Follow, Push, PushResult};

        let stores = memory_sync_stores();
        let network = Arc::new(FakeNetwork::new());
        let mut relay = RelayCore::new(network.clone(), "wss://example/connection")
            .with_sync(SyncClient::new(stores.clone()));
        relay.outbox_interval = Duration::from_millis(20);
        let relay = Arc::new(relay);
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);
        let change = |id: &str| Change {
            change: ChangeId(id.to_owned()),
            log: LogId::Household,
            record_key: None,
            based_on: None,
            creates_record: false,
            kind: "timer.rang_on_device".to_owned(),
            data: serde_json::json!({}),
        };

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                server
                    .send(Frame::Text(
                        r#"{"type":"session.welcome","id":1,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d1"}}"#
                            .to_owned(),
                    ))
                    .unwrap();
                assert!(text(server.recv().await).is::<Follow>());

                // Added after the connect: the next check pushes it.
                stores.outbox.add(change("c1")).await.unwrap();
                let push = text(server.recv().await).decode::<Push>().unwrap().unwrap();
                assert_eq!(push.changes, vec![change("c1")]);

                // Several checks pass before the answer: nothing is sent again.
                Delay::new(Duration::from_millis(100)).await;
                let result = PushResult {
                    accepted: vec![Accepted {
                        change: ChangeId("c1".to_owned()),
                        seq: Seq(1),
                    }],
                    refused: Vec::new(),
                };
                let body = serde_json::to_string(&result).unwrap();
                server
                    .send(Frame::Text(format!(
                        r#"{{"type":"sync.push_result","id":2,"body":{body}}}"#
                    )))
                    .unwrap();
                server
                    .send(Frame::Text(format!(
                        r#"{{"type":"{}","id":3,"body":{{}}}}"#,
                        Pong::TYPE
                    )))
                    .unwrap();
                wait_until(|| got.lock().unwrap().iter().any(|e| e.is::<Pong>())).await;
                assert!(stores.outbox.waiting().await.unwrap().is_empty());

                // The next frame is the push of the next change alone: the
                // first was not sent a second time in between.
                stores.outbox.add(change("c2")).await.unwrap();
                let push = text(server.recv().await).decode::<Push>().unwrap().unwrap();
                assert_eq!(push.changes, vec![change("c2")]);
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    /// A connection that keeps what the relay sends. It fails the next
    /// `failed_pushes` sends of a push.
    #[derive(Default)]
    struct StepConnection {
        sent: Mutex<Vec<Envelope>>,
        failed_pushes: Mutex<u32>,
    }

    #[async_trait::async_trait]
    impl Connection for StepConnection {
        async fn send(&self, frame: Frame) -> Result<(), heem_core::ports::PortError> {
            let envelope = text(Some(frame));
            let mut failed = self.failed_pushes.lock().unwrap();
            if *failed > 0 && envelope.is::<Push>() {
                *failed -= 1;
                return Err(heem_core::ports::PortError::unavailable("send failed"));
            }
            self.sent.lock().unwrap().push(envelope);
            Ok(())
        }

        fn incoming(&self) -> heem_core::ports::Stream<'static, Frame> {
            futures::stream::empty().boxed()
        }

        async fn close(&self) {}
    }

    impl StepConnection {
        /// The wire id and the change ids of every push sent so far.
        fn pushes(&self) -> Vec<(MessageId, Vec<ChangeId>)> {
            self.sent
                .lock()
                .unwrap()
                .iter()
                .filter_map(|envelope| {
                    let push = envelope.decode::<Push>()?.ok()?;
                    let changes = push.changes.into_iter().map(|c| c.change).collect();
                    Some((envelope.id, changes))
                })
                .collect()
        }
    }

    /// A relay with sync whose outbox holds the change `c1`, signed in on
    /// `connection`: it has sent the follow and tried the first push.
    async fn signed_in_with_one_change(connection: &StepConnection) -> (RelayCore, SyncRun) {
        use heem_core::fakes::memory_sync_stores;
        use heem_protocol::ids::LogId;
        use heem_protocol::sync::Change;

        let stores = memory_sync_stores();
        stores
            .outbox
            .add(Change {
                change: ChangeId("c1".to_owned()),
                log: LogId::Household,
                record_key: None,
                based_on: None,
                creates_record: false,
                kind: "timer.rang_on_device".to_owned(),
                data: serde_json::json!({}),
            })
            .await
            .unwrap();
        let relay = RelayCore::new(Arc::new(FakeNetwork::new()), "wss://example/connection")
            .with_sync(SyncClient::new(stores));
        let welcome = Envelope::from_json(
            r#"{"type":"session.welcome","id":1,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d1"}}"#,
        )
        .unwrap();
        let mut run = SyncRun::default();
        relay.sync_step(connection, &welcome, &mut run).await;
        (relay, run)
    }

    #[test]
    fn the_host_hears_of_missed_events_and_of_no_follow_after_them() {
        use heem_core::fakes::memory_sync_stores;
        use heem_core::ports::PortError;
        use heem_core::ports::storage::SavedEventStore;
        use heem_protocol::ids::{LogId, Seq};
        use heem_protocol::sync::{Change, LogEvent};

        /// A store that saves no event: it says so, or never answers.
        #[derive(Default)]
        struct Full {
            never_answers: bool,
            was_asked: AtomicBool,
        }
        #[async_trait::async_trait]
        impl SavedEventStore for Full {
            async fn save(&self, _: &LogId, _: Vec<LogEvent>) -> Result<(), PortError> {
                self.was_asked.store(true, Ordering::SeqCst);
                if self.never_answers {
                    std::future::pending::<()>().await;
                }
                Err(PortError::other("full"))
            }
            async fn after(&self, _: &LogId, _: Seq) -> Result<Vec<LogEvent>, PortError> {
                Ok(Vec::new())
            }
            async fn drop_record(&self, _: &LogId, _: &str) -> Result<(), PortError> {
                Ok(())
            }
        }
        #[derive(Default)]
        struct Hearing(Mutex<Vec<String>>);
        #[async_trait::async_trait]
        impl DeviceCopyHost for Hearing {
            async fn answer(&self, _: &Envelope) -> Option<DeviceCopyReply> {
                None
            }
            async fn sync_handled(&self, message: &Envelope, _: &[(Change, RefusedChange)]) {
                self.0.lock().unwrap().push(message.kind.clone());
            }
            fn events_missed(&self) {
                self.0.lock().unwrap().push("missed".to_owned());
            }
        }
        let server_text = |kind: &str, body: &str| {
            let text = format!(r#"{{"type":"{kind}","id":2,"body":{body}}}"#);
            Envelope::from_json(&text).unwrap()
        };
        let welcome = server_text(
            "session.welcome",
            r#"{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d1"}"#,
        );
        let followed = server_text("sync.followed", "{}");
        let page = server_text(
            "sync.events",
            r#"{"log":"household","events":[{"seq":1,"kind":"note.added","at":0,"data":{}}]}"#,
        );
        let unreadable = server_text("sync.events", "{}");
        let change = Change {
            change: ChangeId("c1".to_owned()),
            log: LogId::Household,
            record_key: None,
            based_on: None,
            creates_record: false,
            kind: "timer.rang_on_device".to_owned(),
            data: serde_json::json!({}),
        };
        let accepted = server_text(
            "sync.push_result",
            r#"{"accepted":[{"change":"c1","seq":2}],"refused":[]}"#,
        );

        // A page that is not saved or not read: the outbox still goes on.
        for bad_page in [&page, &unreadable] {
            let connection = StepConnection::default();
            let host = Arc::new(Hearing::default());
            let mut stores = memory_sync_stores();
            stores.saved_events = Arc::new(Full::default());
            block_on(stores.outbox.add(change.clone())).unwrap();
            let relay = RelayCore::new(Arc::new(FakeNetwork::new()), "wss://example/connection")
                .with_sync(SyncClient::new(stores.clone()))
                .with_device_copy(host.clone());
            let mut run = SyncRun::default();
            // The last page is not saved, so the full store is not asked.
            for message in [&welcome, &followed, bad_page, &page, &followed, &accepted] {
                block_on(relay.sync_step(&connection, message, &mut run));
            }
            assert_eq!(
                *host.0.lock().unwrap(),
                ["sync.followed", "missed", "sync.push_result"]
            );
            assert!(block_on(stores.outbox.waiting()).unwrap().is_empty());
        }

        // A connection that ends while a page is being saved: the host hears
        // of that before it hears of the end.
        let store = Arc::new(Full {
            never_answers: true,
            ..Full::default()
        });
        let host = Arc::new(Hearing::default());
        let mut stores = memory_sync_stores();
        stores.saved_events = store.clone();
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_sync(SyncClient::new(stores))
                .with_device_copy(host.clone())
                .with_session_observer({
                    let host = host.clone();
                    move |event| {
                        if matches!(event, SessionEvent::Ended(_)) {
                            host.0.lock().unwrap().push("ended".to_owned());
                        }
                    }
                }),
        );
        let bridge = Bridge::new(relay.clone());
        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                for message in [&welcome, &page] {
                    let message = message.to_json().unwrap();
                    server.send(Frame::Text(message)).unwrap();
                }
                wait_until(|| store.was_asked.load(Ordering::SeqCst)).await;
                network.cut();
                wait_until(|| host.0.lock().unwrap().len() == 2).await;
                assert_eq!(*host.0.lock().unwrap(), ["missed", "ended"]);
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn a_connection_with_a_gap_is_renewed_and_gets_what_is_missing() {
        use heem_core::fakes::memory_sync_stores;
        use heem_core::ports::PortError;
        use heem_core::ports::storage::SavedEventStore;
        use heem_protocol::ids::{LogId, Seq};
        use heem_protocol::sync::{Change, Follow, LogEvent, Push};

        /// Saves no event the first time, and then works again.
        struct FullOnce {
            was_full: AtomicBool,
            events: Arc<dyn SavedEventStore>,
        }
        #[async_trait::async_trait]
        impl SavedEventStore for FullOnce {
            async fn save(&self, log: &LogId, events: Vec<LogEvent>) -> Result<(), PortError> {
                if !self.was_full.swap(true, Ordering::SeqCst) {
                    return Err(PortError::other("full"));
                }
                self.events.save(log, events).await
            }
            async fn after(&self, log: &LogId, after: Seq) -> Result<Vec<LogEvent>, PortError> {
                self.events.after(log, after).await
            }
            async fn drop_record(&self, log: &LogId, key: &str) -> Result<(), PortError> {
                self.events.drop_record(log, key).await
            }
        }
        #[derive(Default)]
        struct Hearing(Mutex<Vec<String>>);
        #[async_trait::async_trait]
        impl DeviceCopyHost for Hearing {
            async fn answer(&self, _: &Envelope) -> Option<DeviceCopyReply> {
                None
            }
            async fn sync_handled(&self, message: &Envelope, _: &[(Change, RefusedChange)]) {
                self.0.lock().unwrap().push(message.kind.clone());
            }
            fn events_missed(&self) {
                self.0.lock().unwrap().push("missed".to_owned());
            }
        }

        let mut stores = memory_sync_stores();
        let saved = stores.saved_events.clone();
        stores.saved_events = Arc::new(FullOnce {
            was_full: AtomicBool::new(false),
            events: saved.clone(),
        });
        let change = Change {
            change: ChangeId("c1".to_owned()),
            log: LogId::Household,
            record_key: None,
            based_on: None,
            creates_record: false,
            kind: "timer.rang_on_device".to_owned(),
            data: serde_json::json!({}),
        };
        let host = Arc::new(Hearing::default());
        let network = Arc::new(FakeNetwork::new());
        let mut relay = RelayCore::new(network.clone(), "wss://example/connection")
            .with_sync(SyncClient::new(stores.clone()))
            .with_device_copy(host.clone());
        relay.outbox_interval = Duration::from_millis(5);
        let relay = Arc::new(relay);
        let bridge = Bridge::new(relay.clone());
        let server_text = |kind: &str, body: &str| {
            Frame::Text(format!(r#"{{"type":"{kind}","id":2,"body":{body}}}"#))
        };
        let welcome = r#"{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d1"}"#;
        let page =
            r#"{"log":"household","events":[{"seq":1,"kind":"note.added","at":0,"data":{}}]}"#;

        block_on(async {
            stores.outbox.add(change).await.unwrap();
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                server
                    .send(server_text("session.welcome", welcome))
                    .unwrap();
                assert!(text(server.recv().await).is::<Follow>());
                assert!(text(server.recv().await).is::<Push>());
                // The push is never answered.
                server.send(server_text("sync.events", page)).unwrap();
                server.send(server_text("sync.followed", "{}")).unwrap();

                // The relay ends that connection by itself and makes another.
                let next_connection = async || {
                    let mut next = loop {
                        if let Some(next) = network.take_server_end() {
                            break next;
                        }
                        Delay::new(Duration::from_millis(10)).await;
                    };
                    assert_eq!(text(next.recv().await).kind, "session.hello");
                    next.send(server_text("session.welcome", welcome)).unwrap();
                    // Nothing of the gap was stored: it follows from the start.
                    let follow = text(next.recv().await).decode::<Follow>();
                    let from = follow.unwrap().unwrap().from;
                    assert!(from.iter().all(|at| at.after == Seq(0)));
                    assert!(text(next.recv().await).is::<Push>());
                    next
                };
                // Here home never finishes the follow, so that one ends too.
                let _unfinished = next_connection().await;
                let mut third = next_connection().await;
                for message in [
                    server_text(
                        "sync.push_result",
                        r#"{"accepted":[{"change":"c1","seq":1}],"refused":[]}"#,
                    ),
                    server_text("sync.events", page),
                    server_text("sync.followed", "{}"),
                ] {
                    third.send(message).unwrap();
                }
                wait_until(|| host.0.lock().unwrap().contains(&"sync.followed".to_owned())).await;
                let events = saved.after(&LogId::Household, Seq(0)).await.unwrap();
                assert_eq!(events.len(), 1);
                assert_eq!(text(third.recv().await).kind, "sync.read_to");
                assert!(stores.outbox.waiting().await.unwrap().is_empty());
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn the_host_hears_of_a_kept_sign_in_before_anything_is_sent() {
        use heem_core::fakes::memory_sync_stores;

        /// How much was sent when the host heard of it.
        struct Hearing(Arc<StepConnection>, Mutex<Vec<usize>>);
        #[async_trait::async_trait]
        impl DeviceCopyHost for Hearing {
            async fn answer(&self, _: &Envelope) -> Option<DeviceCopyReply> {
                None
            }
            fn sign_in_kept(&self) {
                let sent = self.0.sent.lock().unwrap().len();
                self.1.lock().unwrap().push(sent);
            }
        }

        let connection = Arc::new(StepConnection::default());
        let host = Arc::new(Hearing(connection.clone(), Mutex::default()));
        let relay = RelayCore::new(Arc::new(FakeNetwork::new()), "wss://example/connection")
            .with_sync(SyncClient::new(memory_sync_stores()))
            .with_device_copy(host.clone());
        let granted = Granted {
            credential: Credential("new".into()),
            device: DeviceId("device-1".into()),
            person: None,
            role: None,
        };
        let granted = Envelope::new(MessageId(1), &granted).unwrap();
        block_on(relay.sync_step(&*connection, &granted, &mut SyncRun::default()));
        assert_eq!(*host.1.lock().unwrap(), [0]);
        assert_eq!(connection.sent.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_push_without_an_answer_is_sent_again_after_the_wait() {
        block_on(async {
            let connection = StepConnection::default();
            let (relay, mut run) = signed_in_with_one_change(&connection).await;
            assert_eq!(connection.pushes().len(), 1);
            for _ in 1..PUSH_ANSWER_WAIT_STEPS {
                relay.send_waiting(&connection, &mut run).await;
            }
            assert_eq!(connection.pushes().len(), 1);
            relay.send_waiting(&connection, &mut run).await;
            let pushes = connection.pushes();
            assert_eq!(pushes.len(), 2);
            assert_eq!(pushes[1].1, vec![ChangeId("c1".to_owned())]);
        });
    }

    #[test]
    fn a_failed_send_is_retried_on_the_next_step() {
        block_on(async {
            let connection = StepConnection {
                failed_pushes: Mutex::new(1),
                ..StepConnection::default()
            };
            let (relay, mut run) = signed_in_with_one_change(&connection).await;
            assert!(connection.pushes().is_empty());
            relay.send_waiting(&connection, &mut run).await;
            let pushes = connection.pushes();
            assert_eq!(pushes.len(), 1);
            assert_eq!(pushes[0].1, vec![ChangeId("c1".to_owned())]);
        });
    }

    #[test]
    fn a_denied_push_is_retried_after_the_wait() {
        use heem_protocol::permission::PermissionDenied;

        block_on(async {
            let connection = StepConnection::default();
            let (relay, mut run) = signed_in_with_one_change(&connection).await;
            let (push_id, _) = connection.pushes()[0].clone();
            let mut denied = Envelope::new(
                MessageId(2),
                &PermissionDenied {
                    reason: "not allowed".to_owned(),
                },
            )
            .unwrap();
            denied.re = Some(push_id);
            relay.sync_step(&connection, &denied, &mut run).await;
            for _ in 0..PUSH_RETRY_WAIT_STEPS {
                relay.send_waiting(&connection, &mut run).await;
            }
            assert_eq!(connection.pushes().len(), 1);
            relay.send_waiting(&connection, &mut run).await;
            let pushes = connection.pushes();
            assert_eq!(pushes.len(), 2);
            assert_eq!(pushes[1].1, vec![ChangeId("c1".to_owned())]);
        });
    }

    #[test]
    fn sync_starts_only_after_the_sign_in_is_granted() {
        use heem_core::fakes::memory_sync_stores;
        use heem_protocol::sync::Follow;

        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_sync(SyncClient::new(memory_sync_stores())),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            let script = async {
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                // A welcome without a device: not signed in, so no follow.
                server
                    .send(Frame::Text(
                        r#"{"type":"session.welcome","id":1,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h"}}"#
                            .to_owned(),
                    ))
                    .unwrap();
                server
                    .send(Frame::Text(format!(
                        r#"{{"type":"{}","id":2,"body":{{}}}}"#,
                        Pong::TYPE
                    )))
                    .unwrap();
                wait_until(|| got.lock().unwrap().iter().any(|e| e.is::<Pong>())).await;
                let granted = Granted {
                    credential: Credential("new".into()),
                    device: DeviceId("device-1".into()),
                    person: None,
                    role: None,
                };
                let granted = Envelope::new(MessageId(3), &granted).unwrap();
                server
                    .send(Frame::Text(granted.to_json().unwrap()))
                    .unwrap();
                // The first frame after the hello is the follow, sent only now.
                assert!(text(server.recv().await).is::<Follow>());
            };
            run_until_done(relay.run(bridge.ui()), script).await;
        });
    }

    #[test]
    fn a_refused_grant_is_neither_kept_nor_told_and_ends_the_relay() {
        use heem_core::fakes::MemorySignIn;
        use heem_core::fakes::{MemoryLastPage, memory_sync_stores};

        let sign_in = Arc::new(MemorySignIn::new());
        let network = Arc::new(FakeNetwork::new());
        let heard = Arc::new(Mutex::new(Vec::new()));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let ended = Arc::new(Mutex::new(0));
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_stores(sign_in.clone(), Arc::new(MemoryLastPage::new()))
                .with_sync(SyncClient::new(memory_sync_stores()))
                .with_connection_key(|| Some("ab12".to_owned()))
                .with_server_message_observer({
                    let heard = heard.clone();
                    move |text| heard.lock().unwrap().push(text.to_owned())
                })
                .with_sign_in_observer(|_| panic!("told of the sign-in"))
                .with_session_observer({
                    let ended = ended.clone();
                    move |event| match event {
                        SessionEvent::Ended(_) => *ended.lock().unwrap() += 1,
                        SessionEvent::SignedIn(_) => panic!("told of the sign-in"),
                        SessionEvent::Started(_) => {}
                    }
                })
                .with_grant_gate({
                    let asked = asked.clone();
                    move |sign_in, granted| {
                        asked
                            .lock()
                            .unwrap()
                            .push((sign_in.clone(), granted.device.clone()));
                        false
                    }
                }),
        );
        relay.on_credential(|_: &Credential| panic!("told of the credential"));
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            let script = async {
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                let granted = Granted {
                    credential: Credential("new".into()),
                    device: DeviceId("device-1".into()),
                    person: None,
                    role: None,
                };
                let granted = Envelope::new(MessageId(3), &granted).unwrap();
                server
                    .send(Frame::Text(granted.to_json().unwrap()))
                    .unwrap();
                // Nothing is sent after the hello: the connection only closes.
                assert!(server.recv().await.is_none());
            };
            futures::join!(relay.run(bridge.ui()), script);
            // A later connect finds nobody.
            relay.run(bridge.ui()).await;
            assert!(sign_in.kept().await.unwrap().is_none());
        });
        let kept = KeptSignIn {
            address: "wss://example/connection".to_owned(),
            server_key_fingerprint: Some("ab12".to_owned()),
            credential: Credential("new".to_owned()),
        };
        assert_eq!(
            *asked.lock().unwrap(),
            [(kept, DeviceId("device-1".into()))]
        );
        assert!(heard.lock().unwrap().is_empty());
        assert!(got.lock().unwrap().is_empty());
        assert_eq!(*ended.lock().unwrap(), 1);
        assert!(lock(&relay.state).credentials.is_empty());
        assert!(!relay.start_afresh());
    }

    #[test]
    fn while_a_device_pairs_only_the_pairing_goes_out_until_the_gate_agrees() {
        for agrees in [true, false] {
            let network = Arc::new(FakeNetwork::new());
            let bridge_in_gate: Arc<Mutex<Option<Bridge>>> = Arc::default();
            let relay = Arc::new(
                RelayCore::new(network.clone(), "wss://example/connection").with_grant_gate({
                    let bridge = bridge_in_gate.clone();
                    move |_, _| {
                        // A read that finishes while the gate decides.
                        let bridge = bridge.lock().unwrap();
                        let ui = bridge.as_ref().unwrap().ui();
                        ui.send(&Pong {}).unwrap();
                        agrees
                    }
                }),
            );
            let bridge = Bridge::new(relay.clone());
            *bridge_in_gate.lock().unwrap() = Some(bridge.clone());
            let got = collect(&bridge);
            let ping = |id: u32| format!(r#"{{"type":"{}","id":{id},"body":{{}}}}"#, Ping::TYPE);
            let granted = Granted {
                credential: Credential("new".into()),
                device: DeviceId("device-1".into()),
                person: None,
                role: None,
            };
            let granted = Envelope::new(MessageId(3), &granted).unwrap();

            block_on(async {
                // It waits for the connection, and does not go out on it.
                bridge.send(&ping(1)).await.unwrap();
                let script = async {
                    wait_until(|| lock(&relay.state).ready.is_some()).await;
                    let mut server = network.take_server_end().unwrap();
                    assert_eq!(text(server.recv().await).kind, "session.hello");
                    bridge.send(&ping(2)).await.unwrap();
                    bridge
                        .send(r#"{"type":"rooms.list","id":3,"body":{}}"#)
                        .await
                        .unwrap();
                    assert_eq!(text(server.recv().await).kind, "rooms.list");
                    let grant = Frame::Text(granted.to_json().unwrap());
                    server.send(grant).unwrap();
                    if agrees {
                        wait_until(|| count_of(&got, Granted::TYPE) == 1).await;
                        bridge.send(&ping(4)).await.unwrap();
                        assert_eq!(text(server.recv().await).kind, Ping::TYPE);
                    } else {
                        assert!(server.recv().await.is_none());
                    }
                };
                run_until_done(relay.run(bridge.ui()), script).await;
            });
            // Each was answered as home answers one before the sign-in.
            assert_eq!(count_of(&got, PermissionDenied::TYPE), 2);
            // Handed over after the yes, and never after a no.
            assert_eq!(count_of(&got, Pong::TYPE), usize::from(agrees));
            bridge.ui().send(&Pong {}).unwrap();
            assert_eq!(count_of(&got, Pong::TYPE), 2 * usize::from(agrees));
        }
    }

    /// A new attempt in place of one that hangs, as after a change of the
    /// network: the gate and the hold are the same on it.
    #[test]
    fn an_attempt_that_replaces_another_pairs_under_the_same_gate() {
        let network = Arc::new(FakeNetwork::new());
        let asked = Arc::new(Mutex::new(0));
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection").with_grant_gate({
                let asked = asked.clone();
                move |_, _| {
                    *asked.lock().unwrap() += 1;
                    false
                }
            }),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);
        let granted = Granted {
            credential: Credential("new".into()),
            device: DeviceId("device-1".into()),
            person: None,
            role: None,
        };
        let granted = Envelope::new(MessageId(3), &granted).unwrap();
        block_on(async {
            let script = async {
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                let mut replaced = network.take_server_end().unwrap();
                assert_eq!(text(replaced.recv().await).kind, "session.hello");
                assert!(relay.start_afresh());
                assert!(replaced.recv().await.is_none());
                wait_until(|| lock(&relay.state).ready.is_some()).await;
                let mut server = network.take_server_end().unwrap();
                assert_eq!(text(server.recv().await).kind, "session.hello");
                let ping = format!(r#"{{"type":"{}","id":4,"body":{{}}}}"#, Ping::TYPE);
                bridge.send(&ping).await.unwrap();
                let grant = Frame::Text(granted.to_json().unwrap());
                server.send(grant).unwrap();
                assert!(server.recv().await.is_none());
            };
            futures::join!(relay.run(bridge.ui()), script);
        });
        assert_eq!(*asked.lock().unwrap(), 1);
        assert_eq!(count_of(&got, PermissionDenied::TYPE), 1);
        assert_eq!(count_of(&got, Granted::TYPE), 0);
        assert!(!relay.start_afresh());
    }

    #[test]
    fn forget_sign_in_clears_both_and_goes_nowhere() {
        use heem_core::fakes::{MemoryLastPage, MemorySignIn};
        let sign_in = Arc::new(MemorySignIn::new());
        let last_page = Arc::new(MemoryLastPage::new());
        let network = Arc::new(FakeNetwork::new());
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_stores(sign_in.clone(), last_page.clone()),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            sign_in
                .keep(KeptSignIn {
                    address: "a".to_owned(),
                    server_key_fingerprint: None,
                    credential: Credential("c".to_owned()),
                })
                .await
                .unwrap();
            bridge.send(&page_location_json(1, "home")).await.unwrap();
            assert!(last_page.kept().await.unwrap().is_some());
            bridge
                .send(r#"{"type":"session.forget_sign_in","id":2,"body":{}}"#)
                .await
                .unwrap();
            assert!(sign_in.kept().await.unwrap().is_none());
            assert!(last_page.kept().await.unwrap().is_none());
            assert!(lock(&relay.state).credentials.is_empty());
            // Nothing was queued for the server.
            assert!(lock(&relay.state).waiting.is_empty());
            // The UI got its answer, after the storage was cleared.
            let got = got.lock().unwrap();
            assert_eq!(got.len(), 1);
            assert_eq!(got[0].kind, ForgetSignIn::TYPE);
            assert_eq!(got[0].re, Some(MessageId(2)));
        });
    }

    /// A sign-in store that refuses a number of forgets, as a full browser does.
    /// The last of them fails only after the sign-in is gone.
    struct RefusingSignIn(heem_core::fakes::MemorySignIn, Mutex<u32>);

    #[async_trait::async_trait]
    impl SignInStore for RefusingSignIn {
        async fn kept(&self) -> Result<Option<KeptSignIn>, PortError> {
            self.0.kept().await
        }

        async fn keep(&self, sign_in: KeptSignIn) -> Result<(), PortError> {
            self.0.keep(sign_in).await
        }

        async fn forget(&self) -> Result<(), PortError> {
            let refusals = std::mem::take(&mut *self.1.lock().unwrap());
            if refusals > 1 {
                *self.1.lock().unwrap() = refusals - 1;
                return Err(PortError::other("full"));
            }
            self.0.forget().await?;
            match refusals {
                0 => Ok(()),
                _ => Err(PortError::other("a file stays")),
            }
        }
    }

    #[test]
    fn a_sign_in_that_could_not_be_forgotten_is_an_error_and_can_be_tried_again() {
        use heem_core::fakes::{MemoryLastPage, MemorySignIn};
        let address = "wss://example/connection";
        let sign_in = Arc::new(RefusingSignIn(MemorySignIn::new(), Mutex::new(2)));
        let last_page = Arc::new(MemoryLastPage::new());
        let relay = Arc::new(
            RelayCore::new(Arc::new(FakeNetwork::new()), address)
                .with_credential(address, None, Credential("c".to_owned()))
                .with_stores(sign_in.clone(), last_page.clone()),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);
        let forget = || bridge.send(r#"{"type":"session.forget_sign_in","id":2,"body":{}}"#);

        block_on(async {
            let kept = KeptSignIn {
                address: address.to_owned(),
                server_key_fingerprint: None,
                credential: Credential("c".to_owned()),
            };
            sign_in.keep(kept).await.unwrap();
            bridge.send(&page_location_json(1, "home")).await.unwrap();

            // Nothing is forgotten, in the stores or in memory.
            assert!(forget().await.is_err());
            assert!(last_page.kept().await.unwrap().is_some());
            assert_eq!(lock(&relay.state).credentials.len(), 1);
            assert_eq!(lock(&relay.state).sign_in_generation, 0);

            // The sign-in is gone, and something next to it is not.
            assert!(forget().await.is_err());
            assert!(lock(&relay.state).credentials.is_empty());
            assert!(got.lock().unwrap().is_empty());

            forget().await.unwrap();
            assert_eq!(count_of(&got, ForgetSignIn::TYPE), 1);
        });
    }

    /// A host that answers every `device_copy.*` message with an empty settings list.
    struct EmptyCopy(Mutex<Vec<String>>);

    #[async_trait::async_trait]
    impl DeviceCopyHost for EmptyCopy {
        async fn answer(&self, message: &Envelope) -> Option<DeviceCopyReply> {
            self.0.lock().unwrap().push(message.kind.clone());
            DeviceCopyReply::of(&heem_protocol::device_copy::DeviceSettings {
                settings: vec![],
                waiting_changes: vec![],
            })
        }
    }

    #[test]
    fn a_device_copy_message_goes_to_the_host_and_not_to_the_server() {
        let network = Arc::new(FakeNetwork::new());
        let host = Arc::new(EmptyCopy(Mutex::new(Vec::new())));
        let relay = Arc::new(
            RelayCore::new(network.clone(), "wss://example/connection")
                .with_device_copy(host.clone()),
        );
        let bridge = Bridge::new(relay.clone());
        let got = collect(&bridge);

        block_on(async {
            bridge
                .send(r#"{"type":"device_copy.settings_read","id":4,"body":{}}"#)
                .await
                .unwrap();
            assert_eq!(*host.0.lock().unwrap(), ["device_copy.settings_read"]);
            // Not queued for the server, though a connection is under way.
            assert!(lock(&relay.state).waiting.is_empty());
            {
                let got = got.lock().unwrap();
                assert_eq!(got.len(), 1);
                assert_eq!(got[0].kind, "device_copy.settings");
                assert_eq!(got[0].re, Some(MessageId(4)));
            }
            // A notice of the host reaches the UI with a new id.
            relay.tell_ui(
                &bridge.ui(),
                &heem_protocol::device_copy::DeviceTimersChanged {},
            );
            assert_eq!(got.lock().unwrap()[1].kind, "device_copy.timers_changed");
        });
    }
}
