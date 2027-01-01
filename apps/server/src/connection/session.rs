//! What the server does with the messages of one connection.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use heem_core::approvals::{Answerer, ApprovalAnswer};
use heem_core::lists::{ListEditor, is_item_change};
use heem_core::ports::event_log::EventLog;
use heem_core::ports::permission::{Action, Actor, Decision, Owner, Risk, Role as CheckRole};
use heem_core::ports::sound::PlaybackPosition;
use heem_core::ports::{PortError, PortErrorKind};
use heem_core::settings::{
    ENGLISH, HOUSEHOLD_ADDRESS, INTERFACE_LANGUAGE, INTERFACE_LANGUAGES, SETTING_CHANGED,
    SettingChanged,
};
use heem_core::sync::{Positions, SyncSession};
use heem_modules::feedback::ReportKind;
use heem_protocol::a2ui::{
    CardAnswer, CardAnswerOutcome, CardAnswerResult, CardEntered, CardValuesResult,
};
use heem_protocol::admin::{CreateAdminLink, RemovePerson, SignInLink};
use heem_protocol::admin_confirmation::{
    AdminConfirmationAccepted, AdminConfirmationCheckCode, AdminConfirmationCodeRequested,
    AdminConfirmationNeeded, AdminConfirmationRefused, AdminConfirmationRefusedReason,
    AdminConfirmationRequestCode,
};
use heem_protocol::call::{EndCall, MuteCall, StartCall};
use heem_protocol::clipboard::{ClipboardSearch, ClipboardSendTargetsRead};
use heem_protocol::conversations::{ConversationRead, ConversationsList};
use heem_protocol::device_control::DeviceCommandOutcome;
use heem_protocol::devices::{
    ApproveDevice, CreateDeviceInvite, DeviceDone, DeviceInviteCreated, HouseholdDeviceName,
    HouseholdDevices, HouseholdDevicesRead, ListNotSignedIn, ListWaitingDevices, NotSignedIn,
    OpenWithoutSignIn, RevokeDevice, WaitingDevices, WithdrawDeviceInvite,
};
use heem_protocol::email::{
    EmailEmail, EmailReference, EmailReplySend, EmailSummarise, EmailSummaryStarted, EmailTurnBusy,
};
use heem_protocol::enrolment::{
    Delete as WireDelete, Done as WireDone, EnrolmentRefused as WireRefused,
    RecordingKind as WireRecordingKind, Submit as WireSubmit,
};
use heem_protocol::feedback::{
    FeedbackFiled, FeedbackKind, FeedbackRefused, FileFeedback, ReportDeviceDescribed,
};
use heem_protocol::google_sign_in::{
    GoogleRefused, GoogleRefusedReason, GoogleSignInCancel, GoogleSignInCheck, GoogleSignInStart,
    GoogleWaiting, SignInMethods, SignInMethodsRead,
};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::ids::{
    AssistantId, CardId, Credential, DeviceId, ListId, LogId, PersonId, Version,
};
use heem_protocol::layouts::LayoutsHeld;
use heem_protocol::lists::{ListsEndShare, ListsSend, ListsSendTargetsRead, ListsShare};
use heem_protocol::models::{ModelsDownload, ModelsList};
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationOwner, Section,
};
use heem_protocol::people::{
    HouseholdPeople, HouseholdPeopleRead, InvitePerson, ListPeople, ListedPerson, PeopleListed,
    PersonInvited, Role as WireRole,
};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::push_to_talk::{PushToTalk, PushToTalkChange};
use heem_protocol::rooms::ListRooms;
use heem_protocol::session::{
    Capabilities, CapabilitiesChanged, Hello, PROTOCOL_VERSION, ProtocolVersion, ServerAddressKind,
    Side, UpdateNeeded, Welcome,
};
use heem_protocol::setup::{
    MailSecurity as WireMailSecurity, SetupAiProvider, SetupHousehold, SetupMailAccount,
    SetupNeeded, SetupRefused, SetupRefusedReason, SetupSaved,
};
use heem_protocol::signin::{
    AskToJoin, CodeSent, DeviceForm, DeviceKind, ExistingDevices, Granted, JoinApproved,
    ListExistingDevices, Refused, RefusedReason, Register, SignInAccepted, SignInCode, SignInEmail,
    SignInInvite, WaitingForApproval, Withdraw, Withdrawn,
};
use heem_protocol::speaker::{ReportWrongMatch, SpeakerChipId};
use heem_protocol::sync::{Accepted, Follow, Followed, NOT_ALLOWED, Push, ReadTo, RefusedChange};
use heem_protocol::voice::{Closed, Played, Typed};
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{Notify, OwnedMutexGuard, watch};

use super::admin_confirmation::{self, Confirmation};
use super::card_replies::{self, CardReply, WordsKept};
use super::registry::{Command, ConnectionId, ConnectionSink, ConnectionVoiceSink};
use crate::a2ui::PressedCard;
use crate::admin::AcceptedLink;
use crate::bootstrap::{AppState, HOUSEHOLD_TIME_ZONE_SETTING, is_known_time_zone};
use crate::conversation::{
    NO_SUCH_CONVERSATION, OPENROUTER, OPENROUTER_VAULT_SECRET_NAME, PersonsWords, ReplySink,
    TurnOrigin,
};
use crate::enrolment::{
    EnrolmentError, EnrolmentRecording, EnrolmentRequirements, RecordingKind, VoiceStore,
    phrases_to_record, send_voice_state_to_connection, send_voice_state_to_person,
    wake_words_of_person,
};
use crate::feedback::{AppReport, FeedbackError, PictureProblem, clean_pictures};
use crate::figures::assistants_and_figures_of_device;
use crate::google_sign_in::Checked;
use crate::identity::secrets::new_id;
use crate::identity::{NewDevice, Person, area_of_kind, normalize_email};
use crate::mail::{MailAccount, MailSecurity, send_sign_in_code};
use crate::notifications::{CardReplyFor, SpokenNotice};
use crate::pairing::codes::VALID_MS;
use crate::pairing::{
    Approval, LiveConnection, NewRequest, Place, WaitingRequest, household_address,
};
use crate::settings::SettingWrite;
use crate::setup::{DefaultAssistantChoice, can_be_called, make_default_assistant};
use crate::voice::VoiceSession;

/// How many wrong invite codes one connection may try.
const MAX_INVITE_TRIES: u32 = 5;

/// How many wrong sign-in codes one attempt may give.
const MAX_CODE_TRIES: u32 = 5;

/// How many characters the key of a browser has at least. A shorter one could be guessed,
/// and is not used.
const SHORTEST_BROWSER_KEY: usize = 32;

/// One pairing attempt by email: when `signin.email` came and how the codes went.
/// The same for every address, so the answers tell nothing about the address.
struct SignInAttempt {
    email: String,
    started_at: i64,
    wrong_tries: u32,
    /// Set once the attempt ran out: every later code is refused with this.
    locked: Option<RefusedReason>,
}

/// The device a connection is, once it is a registered device.
#[derive(Clone)]
struct Principal {
    device: DeviceId,
    person: Option<PersonId>,
    /// What signed the connection in. Once the device has another one, this connection is
    /// not the device any more.
    credential: Credential,
}

/// The request to join that a connection waits with, or goes on with once it is approved.
struct OwnRequest {
    /// The id of the request.
    request: DeviceId,
    /// The device it becomes: another one than the request when it took its place.
    becomes: DeviceId,
    /// The device's secret for it. The server stores only the hash.
    waiting_token: String,
}

/// A personal sign-in that was accepted here, and that registered no device yet. Whether it
/// still stands is asked again at each use, see [`Session::accepted_person`].
enum AcceptedSignIn {
    /// With a code, which is used up. This is the address it was for.
    Code(String),
    /// With a one-time link. It ends with the sign-in that made the link.
    Link(AcceptedLink),
    /// With Google, which registers one device over all connections.
    Google {
        email: String,
        attempt_token: String,
    },
}

/// Whose device is being set up, once that is certain.
enum SetUpFor {
    /// A person whose sign-in was accepted.
    Person(PersonId),
    /// The household, by a request that an admin approved.
    Household(WaitingRequest),
}

/// One connection's state and its handling of messages. It does no input or
/// output itself: it collects what it wants to send, and the connection task
/// sends it.
pub struct Session {
    state: AppState,
    connection: ConnectionId,
    /// Where on the network the connection comes from, for the sign-in limits.
    place: Place,
    commands: UnboundedSender<Command>,
    ids: MessageIds,
    outgoing: Vec<Envelope>,
    closing: bool,
    greeted: bool,
    capabilities: Capabilities,
    principal: Option<Principal>,
    /// An admin confirmed at this device; it may remove itself for a while.
    admin_confirmation: Option<Confirmation>,
    accepted_sign_in: Option<AcceptedSignIn>,
    invite: Option<String>,
    wrong_invites: u32,
    sign_in_attempt: Option<SignInAttempt>,
    own_request: Option<OwnRequest>,
    /// The form the device said it has in `signin.register`. Kept when the connection
    /// becomes that device. A connection that resumes with a credential has none.
    device_form: Option<DeviceForm>,
    sync: Option<SyncSession>,
    /// The typed turns still to run, taken in order by one task. Made on the first one.
    turns: Option<TurnTask>,
    /// Wakes a turn that runs with the permissions of a person recognised by voice, when
    /// that match is reported as wrong.
    wrong_match_reported: Arc<Notify>,
    /// The voice loop of this device. Started on the first frame of sound.
    voice_session: Option<VoiceSession>,
    /// How many times the voice slot had changed when the voice loop started.
    voice_slot_changes: u64,
    /// When a voice loop was last tried and could not start (no engines, no assistant).
    voice_tried_at: Option<Instant>,
    /// The push-to-talk key is held: its voice loop has the press, maybe still in its
    /// queue, so it is not replaced until the release or the cancel.
    push_to_talk_held: bool,
    /// The `call.start` of the call that is on: the `voice.closed` that ends the call
    /// answers it.
    call_start: Option<MessageId>,
}

/// How long to wait before a voice loop that could not start is tried again.
const VOICE_RETRY: Duration = Duration::from_secs(1);

/// How many typed turns of one connection may wait; more are denied.
const MAX_WAITING_TYPED_TURNS: usize = 8;
/// Said for one more.
const TOO_MUCH_WAITS: &str = "too much is waiting already";

/// A typed turn waiting its turn: what arrived and from which device. The actor
/// is built when the turn runs.
struct PendingTurn {
    device: DeviceId,
    person: Option<PersonId>,
    /// Set when `person` is not the device's own but was recognised by voice on this
    /// connection: the turn runs only while they still are.
    recognised_on: Option<ConnectionId>,
    capabilities: Capabilities,
    start: TurnStart,
    sink: Arc<ConnectionSink>,
}

/// What a waiting turn starts with.
enum TurnStart {
    Typed {
        re: MessageId,
        typed: Typed,
    },
    EmailSummary {
        re: MessageId,
        asked: EmailSummarise,
    },
    /// A card's answer, in the words the model gets. The device is told what
    /// came of it once it is saved.
    CardAnswer {
        re: MessageId,
        assistant: AssistantId,
        card_id: CardId,
        pressed: PressedCard,
        /// Noted at the press: the reply may be said long after it.
        reply_for: CardReplyFor,
    },
}

/// Run a turn that points at an email. The email is read once the turn's time
/// has come. Without words it is gone or not this person's: the device is told
/// so, and no turn starts.
async fn run_email_turn(
    state: &AppState,
    origin: TurnOrigin,
    sink: Arc<ConnectionSink>,
    (re, assistant, email): (MessageId, &AssistantId, &EmailReference),
    read: impl FnOnce(&Actor) -> Option<PersonsWords>,
) {
    let speaker = state
        .conversations
        .speaker_turn(assistant, origin.actor.person.as_ref())
        .await;
    let Some(words) = read(&origin.actor) else {
        let gone = EmailEmail {
            email_reference: email.clone(),
            email: None,
        };
        if let Ok(envelope) = Envelope::reply(MessageId(0), re, &gone) {
            sink.send(envelope);
        }
        return;
    };
    // A summary shows no line of the person, so the press is told its turn starts.
    if words.shown_text.is_none() {
        let started = EmailSummaryStarted {
            email_reference: email.clone(),
        };
        if let Ok(envelope) = Envelope::reply(MessageId(0), re, &started) {
            sink.send(envelope);
        }
    }
    state
        .conversations
        .started_with(speaker, origin, assistant, words, sink)
        .await;
}

/// Take a card's answer and run its turn. It waits for the turn that may still
/// be running, the one that made the card among them: the answer is saved after
/// it, and only then said to be accepted. A connection that ends stops it as
/// it stops a typed turn: before the save the card stays open, after it the
/// answer is in the history. `still_theirs` is asked once the wait is over: a card
/// that is no longer the person's to answer here is not saved. `result_sent` is set
/// once the device is told what came of the answer. The reply to a card from a spoken
/// conversation is handed to `replies`, to be said.
#[allow(clippy::too_many_arguments)]
async fn run_card_answer(
    state: &AppState,
    origin: TurnOrigin,
    sink: Arc<ConnectionSink>,
    re: MessageId,
    assistant: AssistantId,
    card_id: CardId,
    pressed: PressedCard,
    still_theirs: &(dyn Fn() -> bool + Sync),
    result_sent: &AtomicBool,
    reply_for: CardReplyFor,
    replies: &UnboundedSender<CardReply>,
) {
    let conversations = &state.conversations;
    let device = origin.actor.device.clone();
    let is_read_aloud = pressed.made_in_spoken_turn
        && state
            .voice
            .can_say_card_reply(&device, origin.capabilities.speaker);
    let speaker = conversations
        .speaker_turn(&assistant, origin.actor.person.as_ref())
        .await;
    if !still_theirs() {
        result_sent.store(true, Ordering::SeqCst);
        send_card_unknown(&sink, re, card_id);
        return;
    }
    let saved = conversations.save_answer(
        &speaker,
        &origin,
        &assistant,
        &pressed.conversation_id,
        &pressed.told_text,
        pressed.from_outside,
        &|connection, entry_number| {
            state
                .cards
                .note_answered(connection, &card_id, entry_number)
        },
    );
    let outcome = match &saved {
        Ok(Some(_)) => CardAnswerOutcome::Accepted,
        Ok(None) => CardAnswerOutcome::AlreadyAnswered,
        Err(error) => {
            tracing::warn!(%error, "a card's answer was not taken");
            match error.kind {
                PortErrorKind::NotFound => CardAnswerOutcome::CardUnknown,
                _ => CardAnswerOutcome::Busy,
            }
        }
    };
    let result = CardAnswerResult { card_id, outcome };
    result_sent.store(true, Ordering::SeqCst);
    if let Ok(envelope) = Envelope::reply(MessageId(0), re, &result) {
        sink.send(envelope);
    }
    let Ok(Some(saved)) = saved else {
        return;
    };
    if !is_read_aloud {
        conversations.answered(speaker, origin, saved, sink).await;
        return;
    }
    let kept = Arc::new(WordsKept::new(sink));
    conversations
        .answered(speaker, origin, saved.read_aloud(), kept.clone())
        .await;
    let _ = replies.send(CardReply {
        text: kept.text(),
        assistant,
        device,
        reply_for,
    });
}

/// Tell the device that the card is not one it may answer.
fn send_card_unknown(sink: &ConnectionSink, re: MessageId, card_id: CardId) {
    let result = CardAnswerResult {
        card_id,
        outcome: CardAnswerOutcome::CardUnknown,
    };
    if let Ok(envelope) = Envelope::reply(MessageId(0), re, &result) {
        sink.send(envelope);
    }
}

/// How often a running turn looks whether its person is still the recognised one.
const MATCH_LOOK_EVERY: Duration = Duration::from_millis(100);

/// Ready once the person is no longer the recognised one: the match was reported, which
/// `reported` says at once, or the conversation closed. `keep_open` is called for as long
/// as they are: a turn that takes long is no silence.
async fn match_ended(
    still_theirs: &(dyn Fn() -> bool + Sync),
    keep_open: &(dyn Fn() + Sync),
    reported: &Notify,
) {
    while still_theirs() {
        keep_open();
        tokio::select! {
            () = reported.notified() => {}
            () = tokio::time::sleep(MATCH_LOOK_EVERY) => {}
        }
    }
}

/// The queue of typed turns and the task that runs them. The task stops when
/// this is dropped.
struct TurnTask {
    queue: tokio::sync::mpsc::Sender<PendingTurn>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for TurnTask {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Session {
    /// A session for a connection that has not said hello yet.
    pub fn new(
        state: AppState,
        connection: ConnectionId,
        place: Place,
        commands: UnboundedSender<Command>,
    ) -> Self {
        Self {
            state,
            connection,
            place,
            commands,
            ids: MessageIds::new(),
            outgoing: Vec::new(),
            closing: false,
            greeted: false,
            capabilities: Capabilities::default(),
            principal: None,
            admin_confirmation: None,
            accepted_sign_in: None,
            invite: None,
            wrong_invites: 0,
            sign_in_attempt: None,
            own_request: None,
            device_form: None,
            sync: None,
            turns: None,
            wrong_match_reported: Arc::new(Notify::new()),
            voice_session: None,
            voice_slot_changes: 0,
            voice_tried_at: None,
            push_to_talk_held: false,
            call_start: None,
        }
    }

    /// A binary message came from the device: a frame of microphone sound. It
    /// starts the voice loop when the device is signed in and the server can
    /// speak; otherwise the frame is dropped. A loop that runs on engines the server
    /// has since replaced or removed is closed at the first frame that finds the device
    /// idle, and the frame starts a new one on the engines now held (none: dropped).
    pub fn on_binary(&mut self, bytes: &[u8]) {
        self.close_stale_voice_session();
        if self.voice_session.is_none() {
            self.start_voice_session(None);
        }
        if let Some(voice_session) = &self.voice_session {
            voice_session.on_binary(bytes);
        }
    }

    /// Close a voice loop that runs on engines the server has since replaced or removed,
    /// when the device is idle and no key is held. The next sound or key press starts a
    /// new one.
    fn close_stale_voice_session(&mut self) {
        if let Some(principal) = &self.principal
            && self.voice_session.is_some()
            && !self.push_to_talk_held
            && self
                .state
                .voice
                .stale_and_idle(&principal.device, self.voice_slot_changes)
        {
            self.voice_session = None;
            self.voice_tried_at = None;
            self.state
                .voice
                .connection_closed(&principal.device, self.connection);
        }
    }

    /// Start the voice loop, with `assistant` or else the first assistant of this device.
    /// A named assistant is a call: it is tried at once, not after the retry wait.
    fn start_voice_session(&mut self, assistant: Option<AssistantId>) {
        let Some(principal) = &self.principal else {
            return;
        };
        if assistant.is_none()
            && self
                .voice_tried_at
                .is_some_and(|tried| tried.elapsed() < VOICE_RETRY)
        {
            return;
        }
        self.voice_tried_at = Some(Instant::now());
        let assistant = match assistant {
            Some(assistant) => assistant,
            None => match self.state.assistants.assigned_to(&principal.device) {
                Ok(assigned) => match assigned.into_iter().next() {
                    Some(first) => first.assistant,
                    None => return,
                },
                Err(error) => {
                    tracing::warn!("the assistants of a device could not be read: {error}");
                    return;
                }
            },
        };
        let actor = match self
            .state
            .identity
            .actor(&principal.device, principal.person.as_ref())
        {
            Ok(actor) => actor,
            Err(error) => {
                tracing::warn!("the actor of a device could not be read: {error}");
                return;
            }
        };
        let origin = TurnOrigin {
            actor,
            capabilities: self.capabilities.clone(),
            speaker_is_known: true,
        };
        let sink = Arc::new(ConnectionVoiceSink::new(self.commands.clone()));
        self.voice_slot_changes = self.state.voice.slot_changes();
        self.voice_session =
            self.state
                .voice
                .start_session(self.connection, origin, assistant, sink);
    }

    /// Speak a notification over the voice loop, which is started for it when none runs.
    fn speak_notification(&mut self, notice: SpokenNotice) {
        self.close_stale_voice_session();
        if self.voice_session.is_none() {
            self.start_voice_session(None);
        }
        // Without a voice loop the notice is dropped, which says it was not spoken.
        if let (Some(principal), Some(voice_session)) = (&self.principal, &self.voice_session)
            && self
                .state
                .voice
                .hand_announcement(&principal.device, self.connection, notice)
        {
            voice_session.announce();
        }
    }

    /// The envelopes to send now, in order.
    pub fn take_outgoing(&mut self) -> Vec<Envelope> {
        std::mem::take(&mut self.outgoing)
    }

    /// Whether the connection is to be closed once the outgoing envelopes are sent.
    pub fn is_closing(&self) -> bool {
        self.closing
    }

    /// The connection ended: stop what runs beside its messages, and let go of its
    /// request to join, which stays stored. Returns once the running turn has stopped.
    pub async fn ended(&mut self) {
        // Stops the running turn and the queued ones.
        if let Some(mut turns) = self.turns.take() {
            turns.task.abort();
            let _ = (&mut turns.task).await;
        }
        // Dropping the voice loop closes it.
        self.voice_session = None;
        // The summoner has the device Idle, whatever the closed loop was doing.
        if let Some(principal) = &self.principal {
            self.state
                .voice
                .connection_closed(&principal.device, self.connection);
        }
        self.cancel_waiting();
    }

    /// The device this connection is, or waits to be.
    pub fn device(&self) -> Option<&DeviceId> {
        self.principal
            .as_ref()
            .map(|principal| &principal.device)
            .or(self.own_request.as_ref().map(|own| &own.becomes))
    }

    /// The older connections that have to end before this message is handled, told to do
    /// so: a web app works on one connection (decision 2580). None for most messages.
    /// `None`: a newer connection took this one's place.
    pub fn takes_over(
        &self,
        envelope: &Envelope,
    ) -> Result<Option<Vec<watch::Sender<bool>>>, PortError> {
        // Looked up without the claim lock first, which every connection shares: most
        // messages sign no web app in.
        if self.web_app_signed_in_by(envelope)?.is_none() {
            return Ok(Some(Vec::new()));
        }
        // And again under it, so what is found still holds when the others are told.
        self.state
            .connections
            .take_place_of(self.connection, || self.web_app_signed_in_by(envelope))
    }

    /// The web app that this message signs the connection in as: with its credential, or
    /// by taking its waiting request over. What is stored says whether it is a web app.
    fn web_app_signed_in_by(&self, envelope: &Envelope) -> Result<Option<DeviceId>, PortError> {
        if !self.greeted {
            let Some(Ok(hello)) = envelope.decode::<Hello>() else {
                return Ok(None);
            };
            let Some(credential) = hello
                .credential
                .filter(|_| ProtocolVersion::works_with_major(hello.version.major))
            else {
                return Ok(None);
            };
            let Some(device) = self.state.identity.device_by_credential(&credential)? else {
                return Ok(None);
            };
            return Ok(self.is_web_app(&device.id)?.then_some(device.id));
        }
        if self.principal.is_some() {
            return Ok(None);
        }
        let waiting_token = if let Some(Ok(ask)) = envelope.decode::<AskToJoin>() {
            ask.waiting_token
        } else if let Some(Ok(register)) = envelope.decode::<Register>() {
            household_token(&register).cloned()
        } else {
            None
        };
        // While the set-up is not finished it is refused, and ends nobody.
        Ok(match self.request_of(waiting_token.as_ref())? {
            Some(request)
                if request.form == DeviceForm::WebApp && self.default_assistant_exists()? =>
            {
                Some(request.becomes().clone())
            }
            _ => None,
        })
    }

    /// Whether a registered device is the web app.
    fn is_web_app(&self, device: &DeviceId) -> Result<bool, PortError> {
        Ok(self.state.identity.device_form(device)? == Some(DeviceForm::WebApp))
    }

    /// Store what this device can do, as it said on this connection. A household web
    /// app is on the wall, and its page does not know that when it says so: what
    /// follows from that is added here, from what is stored of the device.
    fn keep_capabilities(&mut self, device: &DeviceId) -> Result<(), PortError> {
        let household = self
            .state
            .identity
            .device_by_id(device)?
            .is_some_and(|device| device.kind == DeviceKind::Household);
        if household && self.is_web_app(device)? {
            self.capabilities.always_on = true;
            self.capabilities.idle_screen = true;
            self.capabilities.window_control = false;
            self.capabilities.open_settings = false;
        }
        self.state
            .identity
            .set_capabilities(device, &self.capabilities)
    }

    /// The stored request of a waiting token.
    fn request_of(
        &self,
        waiting_token: Option<&String>,
    ) -> Result<Option<WaitingRequest>, PortError> {
        match waiting_token {
            Some(token) => self.state.waiting_devices.request_of_token(token),
            None => Ok(None),
        }
    }

    /// Let go of this connection's request to join, if it has one. The request
    /// stays stored, so the device can take it over when it is back. Gives the request
    /// when it was still this connection's: another one may have taken it over.
    fn cancel_waiting(&mut self) -> Option<DeviceId> {
        let own = self.own_request.take()?;
        self.state
            .waiting_devices
            .disconnect(&own.request, &self.commands)
            .then_some(own.request)
    }

    /// Whether this connection waits with that request, or goes on with it.
    fn has_request(&self, request: &DeviceId) -> bool {
        self.own_request
            .as_ref()
            .is_some_and(|own| &own.request == request)
    }

    fn send<M: Message>(&mut self, message: &M) {
        let id = self.ids.next();
        if let Ok(envelope) = Envelope::new(id, message) {
            self.outgoing.push(envelope);
        }
    }

    fn reply<M: Message>(&mut self, re: MessageId, message: &M) {
        let id = self.ids.next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.outgoing.push(envelope);
        }
    }

    fn deny(&mut self, re: MessageId, reason: &str) {
        self.reply(
            re,
            &PermissionDenied {
                reason: reason.to_string(),
            },
        );
    }

    /// Handle one message from the device. A failure inside is logged and the
    /// message is dropped.
    pub async fn handle(&mut self, envelope: Envelope) {
        if let Err(error) = self.dispatch(envelope).await {
            tracing::warn!("a message could not be handled: {error}");
        }
    }

    /// Handle a command from the rest of the server.
    pub async fn command(&mut self, command: Command) {
        let result = match command {
            Command::Approved { request } => {
                // Only the connection that waits with this request is told. For one that
                // does not any more, the approval stays until the device comes back.
                if let Some(own) = self
                    .own_request
                    .as_ref()
                    .filter(|own| own.request == request)
                {
                    let approved = JoinApproved {
                        waiting_token: own.waiting_token.clone(),
                    };
                    self.send(&approved);
                }
                Ok(())
            }
            Command::Refuse {
                request,
                reason,
                re,
            } => {
                // Only the current waiting request of this connection is refused.
                if self.has_request(&request) {
                    self.own_request = None;
                    self.reply(re, &Refused { reason });
                    self.closing = true;
                }
                Ok(())
            }
            Command::Send(mut envelope) => {
                envelope.id = self.ids.next();
                self.outgoing.push(envelope);
                Ok(())
            }
            // Written to the socket by the connection task, not here.
            Command::VoiceBinary(_) => Ok(()),
            Command::SpeakNotification(notice) => {
                self.speak_notification(notice);
                Ok(())
            }
            Command::Wake => self.send_new_events().await,
            Command::PeopleChanged => self.send_household_people(),
            Command::Close => {
                self.closing = true;
                Ok(())
            }
        };
        if let Err(error) = result {
            tracing::warn!("a command could not be handled: {error}");
        }
    }

    async fn dispatch(&mut self, envelope: Envelope) -> Result<(), PortError> {
        let re = envelope.id;
        if !self.greeted {
            // The first message must be a hello.
            match envelope.decode::<Hello>() {
                Some(Ok(hello)) => return self.on_hello(re, hello).await,
                _ => {
                    self.closing = true;
                    return Ok(());
                }
            }
        }
        // A device that was revoked since the last message can do nothing, even
        // if its socket is still open.
        if !self.still_active()? {
            return Ok(());
        }
        // Notification messages from a signed-in device belong to the notification service.
        if let Some(principal) = &self.principal {
            let actor = self
                .state
                .identity
                .actor(&principal.device, principal.person.as_ref())?;
            if self.answer_approval(&actor, &envelope).await? {
                return Ok(());
            }
            if self
                .state
                .update
                .act(&actor, self.connection, &envelope)
                .await?
            {
                return Ok(());
            }
            // Only an acknowledgment that really settled the notification stops
            // its timer: the service also "consumes" a refused action.
            let watched = envelope
                .decode::<NotificationActed>()
                .and_then(Result::ok)
                .filter(|acted| matches!(acted.action, NotificationAction::Acknowledge))
                .map(|acted| acted.notification_id);
            let was_settled = |state: &AppState, id: &_| {
                state
                    .notifications
                    .notification(id)
                    .is_none_or(|n| n.section == Section::Settled)
            };
            // Read once, before the service acts. `may_acknowledge` mirrors the
            // hub's rule for an acknowledgment (the household's: anyone; a
            // person's: only that person; never one that needs an answer), so a
            // refused acknowledgment can never stop a timer, whatever the owner
            // does to the notification at the same moment.
            let before = watched
                .as_ref()
                .and_then(|id| self.state.notifications.notification(id));
            let open_before = before
                .as_ref()
                .is_some_and(|n| n.section != Section::Settled);
            let may_acknowledge = before.as_ref().is_some_and(|n| {
                !n.needs_answer
                    && match &n.owner {
                        NotificationOwner::Household => true,
                        NotificationOwner::Person { person } => {
                            actor.person.as_ref() == Some(person)
                        }
                    }
            });
            let accepted = self.state.notifications.handle(&actor, &envelope);
            let acknowledged = open_before
                && may_acknowledge
                && accepted
                && watched
                    .as_ref()
                    .is_some_and(|id| was_settled(&self.state, id));
            if self.state.timers.handle(&envelope, acknowledged) {
                self.state.connections.wake_all();
            }
            if accepted {
                return Ok(());
            }
            if envelope.kind.starts_with("timers.") {
                // Under the write lock with the device rechecked, as a push is,
                // so a revoke cannot land between the check and the write.
                let stored = {
                    let Some(_held) = self.lock_writes().await? else {
                        return Ok(());
                    };
                    self.state.timers.command(&actor, &actor.device, &envelope)
                };
                if let Some(stored) = stored {
                    if stored {
                        self.state.connections.wake_all();
                    }
                    return Ok(());
                }
            }
            // GitHub is asked, and what an admin said is written down, beside the
            // other requests of this connection: it may take seconds.
            if matches!(
                envelope.kind.as_str(),
                "feedback.read_token"
                    | "feedback.set_token"
                    | "feedback.send"
                    | "feedback.add_pictures"
                    | "speech.test_transcription"
                    | "speech.test_wake_word"
            ) {
                let admin = self.state.admin.clone();
                tokio::spawn(async move {
                    if let Err(error) = admin.handle(&actor, &envelope).await {
                        tracing::warn!("{} failed: {error}", envelope.kind);
                    }
                });
                return Ok(());
            }
            {
                // A link ends with the sign-in that made it, so none is made after that:
                // checked again under the lock that a sign-in ends under. With a person who
                // is removed the sign-ins of their devices end.
                let _held = if envelope.is::<CreateAdminLink>() || envelope.is::<RemovePerson>() {
                    let Some(held) = self.lock_writes().await? else {
                        return Ok(());
                    };
                    Some(held)
                } else {
                    None
                };
                if self.state.admin.handle(&actor, &envelope).await? {
                    return Ok(());
                }
            }
            if self.state.admin_logs.handle(&actor, &envelope).await? {
                return Ok(());
            }
            if self.state.wallpapers.handle(&actor, &envelope).await? {
                return Ok(());
            }
            // A mail server may take long to answer. The send also goes on when
            // this connection closes, so what came of it is always stored.
            if envelope.kind == EmailReplySend::TYPE {
                let email = self.state.email.clone();
                tokio::spawn(async move {
                    if let Err(error) = email.handle(&actor, &envelope).await {
                        tracing::warn!("{} failed: {error}", envelope.kind);
                    }
                });
                return Ok(());
            }
            if self.state.email.handle(&actor, &envelope).await? {
                return Ok(());
            }
            if self
                .state
                .media
                .handle(&actor, self.capabilities.screen, &envelope)
                .await?
            {
                return Ok(());
            }
            if self
                .state
                .live_information
                .handle(&actor, &envelope)
                .await?
            {
                return Ok(());
            }
            if self.state.usage_limits.handle(&actor, &envelope) {
                return Ok(());
            }
            if self.state.google_sign_in.handle(&actor, &envelope).await {
                return Ok(());
            }
            if self
                .state
                .vendor_tools
                .handle(&actor, self.connection, &envelope)
                .await?
            {
                return Ok(());
            }
            if self
                .state
                .update
                .handle(&actor, self.connection, &envelope)
                .await?
            {
                return Ok(());
            }
            if self.state.models.handle(
                actor.role == Some(CheckRole::Admin),
                self.connection,
                &envelope,
            ) {
                return Ok(());
            }
        }
        match envelope.kind.as_str() {
            Ping::TYPE => self.reply(re, &Pong {}),
            CapabilitiesChanged::TYPE => {
                if let Some(Ok(changed)) = envelope.decode::<CapabilitiesChanged>() {
                    // Another installation may have become the device since: what this one
                    // can do is not stored over that.
                    let Some(_held) = self.lock_writes().await? else {
                        return Ok(());
                    };
                    self.capabilities = changed.capabilities;
                    let device = self.principal.as_ref().map(|p| p.device.clone());
                    let kept = device.map_or(Ok(()), |device| self.keep_capabilities(&device));
                    // Also when they could not be stored: they hold on this connection.
                    self.announce_capabilities();
                    kept?;
                    if let Some(principal) = &self.principal {
                        self.state.voice.set_capabilities(
                            &principal.device,
                            self.connection,
                            &self.capabilities,
                        );
                    }
                }
            }
            // Answered from the message alone, signed in or not.
            LayoutsHeld::TYPE => {
                if let Some(Ok(held)) = envelope.decode::<LayoutsHeld>() {
                    let updates = self.state.layouts.held(held.a2ui_catalog, held.layouts);
                    for update in &updates {
                        self.send(update);
                    }
                }
            }
            SetupMailAccount::TYPE => {
                if let Some(Ok(account)) = envelope.decode::<SetupMailAccount>() {
                    self.on_setup_mail_account(re, account).await?;
                }
            }
            SetupHousehold::TYPE => {
                if let Some(Ok(household)) = envelope.decode::<SetupHousehold>() {
                    self.on_setup_household(re, household).await?;
                }
            }
            SetupAiProvider::TYPE => {
                if let Some(Ok(provider)) = envelope.decode::<SetupAiProvider>() {
                    self.on_setup_ai_provider(re, provider).await?;
                }
            }
            // The speech step of the first set-up asks before the device is
            // registered. A registered device never gets here: its messages
            // were answered above.
            ModelsList::TYPE | ModelsDownload::TYPE => self.on_setup_models(&envelope).await?,
            AdminConfirmationRequestCode::TYPE => {
                if let Some(Ok(_)) = envelope.decode::<AdminConfirmationRequestCode>() {
                    self.on_confirmation_request_code(re).await?;
                }
            }
            AdminConfirmationCheckCode::TYPE => {
                if let Some(Ok(check)) = envelope.decode::<AdminConfirmationCheckCode>() {
                    self.on_confirmation_check_code(re, check).await?;
                }
            }
            SignInEmail::TYPE => {
                if let Some(Ok(email)) = envelope.decode::<SignInEmail>() {
                    self.on_sign_in_email(re, email).await?;
                }
            }
            SignInCode::TYPE => {
                if let Some(Ok(code)) = envelope.decode::<SignInCode>() {
                    self.on_sign_in_code(re, code).await?;
                }
            }
            SignInLink::TYPE => {
                if let Some(Ok(link)) = envelope.decode::<SignInLink>() {
                    self.on_sign_in_link(re, link).await?;
                }
            }
            SignInMethodsRead::TYPE => {
                let has_google = self.state.google_sign_in.is_set_up();
                self.reply(re, &SignInMethods { has_google });
            }
            GoogleSignInStart::TYPE => self.on_google_sign_in_start(re).await,
            GoogleSignInCheck::TYPE => {
                if let Some(Ok(check)) = envelope.decode::<GoogleSignInCheck>() {
                    self.on_google_sign_in_check(re, check).await;
                }
            }
            GoogleSignInCancel::TYPE => {
                if let Some(Ok(cancel)) = envelope.decode::<GoogleSignInCancel>() {
                    self.on_google_sign_in_cancel(&cancel);
                }
            }
            SignInInvite::TYPE => {
                if let Some(Ok(invite)) = envelope.decode::<SignInInvite>() {
                    self.on_sign_in_invite(re, invite)?;
                }
            }
            ClipboardSearch::TYPE => {
                if let Some(Ok(search)) = envelope.decode::<ClipboardSearch>() {
                    self.on_clipboard_search(re, search);
                }
            }
            FileFeedback::TYPE => {
                if let Some(Ok(feedback)) = envelope.decode::<FileFeedback>() {
                    self.on_file_feedback(re, feedback).await;
                }
            }
            HouseholdDevicesRead::TYPE => self.on_household_devices(re),
            ClipboardSendTargetsRead::TYPE => self.on_clipboard_send_targets(re),
            ListsSendTargetsRead::TYPE => {
                if let Some(Ok(read)) = envelope.decode::<ListsSendTargetsRead>() {
                    self.on_lists_send_targets(re, read);
                }
            }
            ListsSend::TYPE => {
                if let Some(Ok(send)) = envelope.decode::<ListsSend>() {
                    self.on_lists_send(re, send).await;
                }
            }
            ListsShare::TYPE => {
                if let Some(Ok(share)) = envelope.decode::<ListsShare>() {
                    self.on_lists_share(re, share).await;
                }
            }
            ListsEndShare::TYPE => {
                if let Some(Ok(end)) = envelope.decode::<ListsEndShare>() {
                    self.on_lists_end_share(re, end).await;
                }
            }
            ListRooms::TYPE => self.on_list_rooms(re).await?,
            ListExistingDevices::TYPE => {
                if let Some(Ok(list)) = envelope.decode::<ListExistingDevices>() {
                    self.on_list_existing_devices(re, list).await?;
                }
            }
            AskToJoin::TYPE => {
                if let Some(Ok(ask)) = envelope.decode::<AskToJoin>() {
                    self.on_ask_to_join(re, ask).await?;
                }
            }
            Register::TYPE => {
                if let Some(Ok(register)) = envelope.decode::<Register>() {
                    self.on_register(re, register).await?;
                }
            }
            Withdraw::TYPE => {
                if let Some(Ok(withdraw)) = envelope.decode::<Withdraw>() {
                    self.on_withdraw(re, &withdraw).await?;
                }
            }
            InvitePerson::TYPE => {
                if let Some(Ok(invite)) = envelope.decode::<InvitePerson>() {
                    self.on_invite_person(re, invite).await?;
                }
            }
            ListPeople::TYPE => self.on_list_people(re).await?,
            HouseholdPeopleRead::TYPE => self.on_household_people(re)?,
            ConversationsList::TYPE => {
                if let Some(Ok(list)) = envelope.decode::<ConversationsList>() {
                    self.on_conversations_list(re, &list)?;
                }
            }
            ConversationRead::TYPE => {
                if let Some(Ok(read)) = envelope.decode::<ConversationRead>() {
                    self.on_conversation_read(re, &read)?;
                }
            }
            ListWaitingDevices::TYPE => self.on_list_waiting(re).await?,
            ListNotSignedIn::TYPE => self.on_list_not_signed_in(re).await?,
            ApproveDevice::TYPE => {
                if let Some(Ok(approve)) = envelope.decode::<ApproveDevice>() {
                    self.on_approve(re, approve).await?;
                }
            }
            RevokeDevice::TYPE => {
                if let Some(Ok(revoke)) = envelope.decode::<RevokeDevice>() {
                    self.on_revoke(re, revoke).await?;
                }
            }
            CreateDeviceInvite::TYPE => {
                if let Some(Ok(create)) = envelope.decode::<CreateDeviceInvite>() {
                    self.on_invite_create(re, create).await?;
                }
            }
            WithdrawDeviceInvite::TYPE => {
                if let Some(Ok(withdraw)) = envelope.decode::<WithdrawDeviceInvite>() {
                    self.on_invite_withdraw(re, withdraw).await?;
                }
            }
            Follow::TYPE => {
                if let Some(Ok(follow)) = envelope.decode::<Follow>() {
                    self.on_follow(re, follow).await?;
                }
            }
            Push::TYPE => {
                if let Some(Ok(push)) = envelope.decode::<Push>() {
                    self.on_push(re, push).await?;
                }
            }
            ReadTo::TYPE => {
                if let Some(Ok(read_to)) = envelope.decode::<ReadTo>() {
                    // A revoked device must not move its position.
                    let Some(_held) = self.lock_writes().await? else {
                        return Ok(());
                    };
                    match self.sync.as_mut() {
                        Some(sync) => sync.on_read_to(read_to).await?,
                        None => self.deny(re, NOT_SIGNED_IN),
                    }
                }
            }
            CardAnswer::TYPE => {
                if let Some(Ok(answer)) = envelope.decode::<CardAnswer>() {
                    self.on_card_answer(re, &answer)?;
                }
            }
            CardEntered::TYPE => {
                if let Some(Ok(entered)) = envelope.decode::<CardEntered>() {
                    self.on_card_entered(&entered)?;
                }
            }
            Typed::TYPE => {
                if let Some(Ok(typed)) = envelope.decode::<Typed>() {
                    self.queue_turn(TurnStart::Typed { re, typed });
                }
            }
            EmailSummarise::TYPE => {
                if let Some(Ok(asked)) = envelope.decode::<EmailSummarise>() {
                    self.queue_turn(TurnStart::EmailSummary { re, asked });
                }
            }
            StartCall::TYPE => {
                if let Some(Ok(start)) = envelope.decode::<StartCall>() {
                    self.on_call_start(re, start.assistant);
                }
            }
            MuteCall::TYPE => {
                if let Some(Ok(mute)) = envelope.decode::<MuteCall>() {
                    self.on_call_mute(re, mute.muted);
                }
            }
            EndCall::TYPE => {
                if envelope.decode::<EndCall>().is_some_and(|end| end.is_ok()) {
                    self.on_call_end(re);
                }
            }
            PushToTalk::TYPE => {
                if let Some(Ok(push)) = envelope.decode::<PushToTalk>() {
                    self.on_push_to_talk(re, push.change);
                }
            }
            WireSubmit::TYPE => {
                if let Some(Ok(submit)) = envelope.decode::<WireSubmit>() {
                    self.on_enrolment_submit(re, submit);
                }
            }
            WireDelete::TYPE => self.on_enrolment_delete(re),
            ReportWrongMatch::TYPE => {
                if let Some(Ok(report)) = envelope.decode::<ReportWrongMatch>() {
                    self.on_wrong_match_report(report.chip);
                }
            }
            Played::TYPE => {
                if let Some(Ok(played)) = envelope.decode::<Played>()
                    && let Some(voice_session) = &self.voice_session
                {
                    voice_session.on_played(
                        PlaybackPosition {
                            samples_played: played.samples_played,
                            output_delay_ms: played.output_delay_ms,
                        },
                        played.playback_stopped,
                    );
                }
            }
            DeviceCommandOutcome::TYPE => {
                if let (Some(Ok(outcome)), Some(principal)) =
                    (envelope.decode::<DeviceCommandOutcome>(), &self.principal)
                {
                    self.state.connections.device_commands.resolve(
                        &principal.device,
                        self.connection,
                        outcome,
                    );
                }
            }
            ReportDeviceDescribed::TYPE => {
                if let (Some(Ok(described)), Some(principal)) =
                    (envelope.decode::<ReportDeviceDescribed>(), &self.principal)
                {
                    self.state.connections.report_devices.resolve(
                        &principal.device,
                        self.connection,
                        described,
                    );
                }
            }
            CardValuesResult::TYPE => {
                if let (Some(Ok(result)), Some(principal)) =
                    (envelope.decode::<CardValuesResult>(), &self.principal)
                {
                    self.state.cards.values_shown(&principal.device, &result);
                }
            }
            // A message type this server does not know is ignored.
            _ => {}
        }
        Ok(())
    }

    /// An answer on a notification that shows an approval goes to the approvals.
    /// Returns true when the message was handled here. A refused answer is
    /// logged and answered with `permission.denied`.
    async fn answer_approval(
        &mut self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let Some(Ok(acted)) = envelope.decode::<NotificationActed>() else {
            return Ok(false);
        };
        let answer = match acted.action {
            NotificationAction::Approve => ApprovalAnswer::Yes,
            NotificationAction::Refuse => ApprovalAnswer::No,
            NotificationAction::Reply { text } => ApprovalAnswer::Text(text),
            NotificationAction::Delete => ApprovalAnswer::Dismiss,
            _ => return Ok(false),
        };
        let Some(approval_id) = self
            .state
            .approval_items
            .approval_of(&acted.notification_id)
        else {
            return Ok(false);
        };
        // A settled approval's notification is handled as any other.
        if !self.state.approvals.is_pending(&approval_id)? {
            return Ok(false);
        }
        // Its time is up the moment its conversation stopped, also when the regular
        // look at the stopped conversations has not come by yet.
        if let Some(conversation) = self.state.approvals.conversation_of_pending(&approval_id)?
            && self.state.conversations.has_stopped(&conversation)?
        {
            self.state
                .approvals
                .conversation_stopped(&conversation)
                .await?;
            // One that was asked a moment ago still has its time.
            if !self.state.approvals.is_pending(&approval_id)? {
                self.deny(envelope.id, "the approval has expired");
                return Ok(true);
            }
        }
        let on_household_device = self
            .state
            .identity
            .device_by_id(&actor.device)?
            .is_some_and(|device| device.kind == DeviceKind::Household);
        let answerer = Answerer {
            person: actor.person.clone(),
            is_admin: actor.role == Some(CheckRole::Admin),
            on_household_device,
        };
        if let Err(error) = self
            .state
            .approvals
            .answer(&approval_id, &answerer, &actor.device, answer)
            .await
        {
            tracing::warn!("approval answer refused: {error}");
            self.deny(envelope.id, &error.to_string());
        }
        Ok(true)
    }

    /// Enrol the person's voice from their recordings. Made into a voiceprint off
    /// the session loop; the answer comes back through the connection's commands.
    fn on_enrolment_submit(&mut self, re: MessageId, submit: WireSubmit) {
        let Some(principal) = self.principal.as_ref() else {
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        let Some(person) = principal.person.clone() else {
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        let Some(enrolment) = self.state.voice.enrolment() else {
            self.refuse_enrolment(re, "voice is not available");
            self.tell_voice_state(&person);
            return;
        };
        // The server decides which wake words must be recorded: the first spelling of
        // every wake phrase of the person's assistants, on whichever device they record.
        let wake_words: Vec<String> =
            match wake_words_of_person(&self.state.assistants, &self.state.identity, &person) {
                Ok(words) => phrases_to_record(&words),
                Err(error) => {
                    tracing::warn!("the wake words to record could not be read: {error}");
                    self.refuse_enrolment(re, "enrolment failed");
                    self.tell_voice_state(&person);
                    return;
                }
            };
        if wake_words.is_empty() {
            self.refuse_enrolment(re, "no wake word to record");
            self.tell_voice_state(&person);
            return;
        }
        let mut recordings = Vec::new();
        for recording in submit.recordings {
            let kind = match recording.kind {
                WireRecordingKind::WakeWord { phrase } => {
                    // A recording of a phrase that needs none is ignored.
                    if !wake_words.contains(&phrase) {
                        continue;
                    }
                    RecordingKind::WakeWord(phrase)
                }
                WireRecordingKind::Sentence { index } => RecordingKind::Sentence(index),
            };
            recordings.push(EnrolmentRecording {
                kind,
                audio: recording.frames,
            });
        }
        // Numbered now, in the order received, so a delete that arrives before the
        // task runs still supersedes this submit. It also takes this submit's place in
        // the person's line, so their submits are handled one at a time in this order.
        // The time is read in the same step, so it follows that order too.
        let attempt = match enrolment.begin_attempt(&person, || self.state.clock.now()) {
            Ok(attempt) => attempt,
            Err(error) => {
                tracing::warn!("an enrolment could not be numbered: {error}");
                self.refuse_enrolment(re, "enrolment failed");
                return;
            }
        };
        let commands = self.commands.clone();
        let id = self.ids.next();
        let registry = self.state.connections.clone();
        let assistants = self.state.assistants.clone();
        let identity = self.state.identity.clone();
        let voice_store = self.state.voice_store.clone();
        tokio::spawn(async move {
            let result = enrolment
                .enrol_attempt(
                    &person,
                    attempt,
                    &wake_words,
                    recordings,
                    EnrolmentRequirements::default(),
                )
                .await;
            let envelope = match result {
                Ok(_) => Envelope::reply(id, re, &WireDone {}),
                Err(error) => {
                    tracing::warn!("an enrolment was refused: {error:?}");
                    let reason = match error {
                        EnrolmentError::TooFewWakeWordRecordings { .. }
                        | EnrolmentError::TooFewSentenceRecordings { .. } => "too few recordings",
                        EnrolmentError::NothingSent => "no recordings",
                        _ => "enrolment failed",
                    };
                    Envelope::reply(
                        id,
                        re,
                        &WireRefused {
                            reason: reason.to_string(),
                        },
                    )
                }
            };
            if let Ok(envelope) = envelope {
                let _ = commands.send(Command::Send(envelope));
            }
            send_voice_state_to_person(&registry, &assistants, &identity, &*voice_store, &person);
        });
    }

    /// The device says the person on one chip was the wrong person. A stale report is
    /// ignored. After an accepted one the conversation is a guest's: what still runs with
    /// that person's permissions stops, and the device is told.
    fn on_wrong_match_report(&mut self, chip: SpeakerChipId) {
        let Some(principal) = &self.principal else {
            return;
        };
        if !self
            .state
            .speaker_reports
            .on_wrong_match(&principal.device, self.connection, chip)
        {
            return;
        }
        let running_answer = self
            .state
            .voice
            .wrong_match_accepted(&principal.device, self.connection);
        if let (Some(request_id), Some(voice_session)) = (running_answer, &self.voice_session) {
            voice_session.withdraw_answer(request_id);
        }
        // The turn of a card's answer looks at once whether it may go on.
        self.wrong_match_reported.notify_waiters();
    }

    /// Search the signed-in person's own copy history.
    fn on_clipboard_search(&mut self, re: MessageId, search: ClipboardSearch) {
        let Some(person) = self.principal.as_ref().and_then(|p| p.person.clone()) else {
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        match self.state.clipboard.search(&person, search) {
            Ok(found) => self.reply(re, &found),
            Err(error) => {
                tracing::warn!("a clipboard search failed: {error}");
                self.deny(re, "the clipboard cannot be searched");
            }
        }
    }

    /// The device files a bug report or a suggestion. Guests may file one too.
    async fn on_file_feedback(&mut self, re: MessageId, feedback: FileFeedback) {
        let Some(principal) = &self.principal else {
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        let Ok(actor) = self
            .state
            .identity
            .actor(&principal.device, principal.person.as_ref())
        else {
            self.refuse_feedback(re, feedback.device_report_key, "the report cannot be filed");
            return;
        };
        let device_report_key = feedback.device_report_key;
        let given = feedback.pictures_base64;
        // Reading a picture takes a while: off the async threads.
        let cleaned = tokio::task::spawn_blocking(move || clean_pictures(&given)).await;
        let pictures = match cleaned {
            Ok(Ok(pictures)) => pictures,
            refused => {
                let reason = match refused {
                    Ok(Err(PictureProblem::TooMany)) => "the report has too many pictures",
                    Ok(Err(PictureProblem::TooLarge)) => "a picture is too large",
                    _ => "a picture cannot be read",
                };
                self.refuse_feedback(re, device_report_key, reason);
                return;
            }
        };
        let report = AppReport {
            device_report_key: device_report_key.clone(),
            kind: match feedback.kind {
                FeedbackKind::BugReport => ReportKind::BugReport,
                FeedbackKind::Suggestion => ReportKind::Suggestion,
            },
            words: feedback.words,
            // The panel's files come with this server.
            app_version: if self.capabilities.admin_panel {
                crate::update::running_version()
            } else {
                feedback.app_version
            },
            platform: feedback.platform,
            device_type: feedback.device_type,
            app_log_lines: feedback.app_log_lines,
            pictures,
        };
        match self.state.feedback.file_from_app(&actor, report) {
            Ok(report_key) => self.reply(
                re,
                &FeedbackFiled {
                    report_key: report_key.0,
                    device_report_key,
                },
            ),
            Err(error @ (FeedbackError::NoWords | FeedbackError::BadDeviceReportKey)) => {
                self.refuse_feedback(re, device_report_key, &error.to_string());
            }
            Err(error) => {
                tracing::warn!("a report from a device was not kept: {error}");
                self.refuse_feedback(re, device_report_key, "the report cannot be filed");
            }
        }
    }

    /// Answer `feedback.file` with why the report is not kept.
    fn refuse_feedback(&mut self, re: MessageId, device_report_key: String, reason: &str) {
        self.reply(
            re,
            &FeedbackRefused {
                device_report_key,
                reason: reason.to_string(),
            },
        );
    }

    /// The asking device's actor and the list, when the actor may see the list.
    fn actor_and_list(
        &self,
        list: &ListId,
    ) -> Result<(Actor, heem_core::ports::lists::ListSummary), &'static str> {
        let Some(principal) = &self.principal else {
            return Err(NOT_SIGNED_IN);
        };
        let actor = self
            .state
            .identity
            .actor(&principal.device, principal.person.as_ref())
            .map_err(|_| "the list cannot be read")?;
        let summary = self
            .state
            .lists
            .visible(&actor, list)
            .map_err(|_| "no such list")?;
        Ok((actor, summary))
    }

    /// The devices a list can be sent to.
    fn on_lists_send_targets(&mut self, re: MessageId, read: ListsSendTargetsRead) {
        let (actor, summary) = match self.actor_and_list(&read.list_id) {
            Ok(found) => found,
            Err(reason) => {
                self.deny(re, reason);
                return;
            }
        };
        match crate::lists::send_targets(&self.state.identity, &actor, &summary) {
            Ok(found) => self.reply(re, &found),
            Err(error) => {
                tracing::warn!("the list send targets could not be read: {error}");
                self.deny(re, "the devices cannot be read");
            }
        }
    }

    /// Share a list with a person, or change what they may do.
    async fn on_lists_share(&mut self, re: MessageId, share: ListsShare) {
        let shared = match self.actor_and_list(&share.list_id) {
            Ok((actor, _)) => {
                let (list, with) = (&share.list_id, &share.person_id);
                let lists = self.state.lists.clone();
                lists.share_list(&actor, list, with, share.may_change).await
            }
            Err(reason) => Err(PortError::refused(reason)),
        };
        self.reply_shared(re, shared);
    }

    /// End the share of a list with a person.
    async fn on_lists_end_share(&mut self, re: MessageId, end: ListsEndShare) {
        let ended = match self.actor_and_list(&end.list_id) {
            Ok((actor, _)) => {
                let lists = self.state.lists.clone();
                lists
                    .end_list_share(&actor, &end.list_id, &end.person_id)
                    .await
            }
            Err(reason) => Err(PortError::refused(reason)),
        };
        // A share that had ended already is as asked for.
        self.reply_shared(re, ended.map(|_| ()));
    }

    fn reply_shared(&mut self, re: MessageId, result: Result<(), PortError>) {
        match result {
            Ok(()) => self.reply(re, &WireDone {}),
            Err(error) if error.kind == PortErrorKind::Refused => self.deny(re, &error.message),
            Err(error) => {
                tracing::warn!("the share of a list could not be changed: {error}");
                self.deny(re, "the share of the list cannot be changed");
            }
        }
    }

    /// Send a list to a device.
    async fn on_lists_send(&mut self, re: MessageId, send: ListsSend) {
        let (actor, summary) = match self.actor_and_list(&send.list_id) {
            Ok(found) => found,
            Err(reason) => {
                self.deny(re, reason);
                return;
            }
        };
        let sent = crate::lists::send_list(
            &self.state.identity,
            &*self.state.notifications,
            &actor,
            &summary,
            &send.device_id,
        )
        .await;
        match sent {
            Ok(()) => self.reply(re, &WireDone {}),
            Err(error) => {
                tracing::warn!("a list could not be sent: {error}");
                self.deny(re, "the list cannot be sent to that device");
            }
        }
    }

    /// The household's devices by name, for a person on a device of their own.
    fn on_household_devices(&mut self, re: MessageId) {
        if self.principal.as_ref().is_none_or(|p| p.person.is_none()) {
            self.deny(re, NOT_SIGNED_IN);
            return;
        }
        match self.state.identity.list_devices() {
            Ok(records) => {
                let mut household_devices: Vec<HouseholdDeviceName> = records
                    .into_iter()
                    .filter(|record| !record.revoked && record.kind == DeviceKind::Household)
                    .map(|record| HouseholdDeviceName {
                        device_id: record.id,
                        device_name: record.name,
                    })
                    .collect();
                household_devices.sort_by_key(|device| device.device_name.to_lowercase());
                self.reply(re, &HouseholdDevices { household_devices });
            }
            Err(error) => {
                tracing::warn!("the household's devices could not be read: {error}");
                self.deny(re, "the devices cannot be read");
            }
        }
    }

    /// The signed-in person's other devices, to send a copied item to.
    fn on_clipboard_send_targets(&mut self, re: MessageId) {
        let Some((device, Some(person))) = self
            .principal
            .as_ref()
            .map(|p| (p.device.clone(), p.person.clone()))
        else {
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        match self.state.clipboard.send_targets(&person, &device) {
            Ok(found) => self.reply(re, &found),
            Err(error) => {
                tracing::warn!("the send targets could not be read: {error}");
                self.deny(re, "the devices cannot be read");
            }
        }
    }

    /// Delete the person's voice.
    fn on_enrolment_delete(&mut self, re: MessageId) {
        let Some(person) = self.principal.as_ref().and_then(|p| p.person.clone()) else {
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        // Deleting needs no engines: it goes to the voice store directly.
        match self.state.voice_store.delete_person(&person) {
            Ok(()) => {
                self.reply(re, &WireDone {});
                self.tell_voice_state(&person);
            }
            Err(error) => {
                tracing::warn!("an enrolment could not be deleted: {error}");
                self.refuse_enrolment(re, "the voice could not be deleted");
            }
        }
    }

    /// Tell the person's apps the state of their voice.
    fn tell_voice_state(&self, person: &PersonId) {
        send_voice_state_to_person(
            &self.state.connections,
            &self.state.assistants,
            &self.state.identity,
            &*self.state.voice_store,
            person,
        );
    }

    /// Answer an enrolment message with a refusal.
    fn refuse_enrolment(&mut self, re: MessageId, reason: &str) {
        self.reply(
            re,
            &WireRefused {
                reason: reason.to_string(),
            },
        );
    }

    /// Start a turn from a message. It runs in its own task, so the reply
    /// streams and the connection keeps reading.
    fn queue_turn(&mut self, start: TurnStart) {
        let Some(principal) = &self.principal else {
            let (TurnStart::Typed { re, .. }
            | TurnStart::EmailSummary { re, .. }
            | TurnStart::CardAnswer { re, .. }) = start;
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        if let TurnStart::Typed { re, typed } = &start
            && let Some(chosen) = &typed.conversation
        {
            let refused = self
                .state
                .identity
                .actor(&principal.device, principal.person.as_ref())
                .and_then(|actor| {
                    self.state
                        .conversations
                        .why_not_into(&actor, &typed.assistant, chosen)
                })
                .unwrap_or_else(|error| {
                    tracing::warn!("cannot read whose a conversation is: {error}");
                    Some(NO_SUCH_CONVERSATION)
                });
            if let Some(reason) = refused {
                self.deny(*re, reason);
                return;
            }
        }
        // A press on an email card is answered when it cannot wait.
        let named_email = match &start {
            TurnStart::EmailSummary { re, asked } => Some((*re, asked.email.clone())),
            TurnStart::Typed { re, typed } => typed
                .about_email
                .as_ref()
                .map(|about| (*re, about.email.clone())),
            TurnStart::CardAnswer { .. } => None,
        };
        let (TurnStart::Typed { re, .. }
        | TurnStart::EmailSummary { re, .. }
        | TurnStart::CardAnswer { re, .. }) = &start;
        let re = *re;
        let pending = self.pending_turn(principal.device.clone(), principal.person.clone(), start);
        // The words are not taken: the device gives them back to the person.
        if self.turn_queue().try_send(pending).is_err() {
            match named_email {
                Some((re, email_reference)) => self.reply(re, &EmailTurnBusy { email_reference }),
                None => self.deny(re, TOO_MUCH_WAITS),
            }
        }
    }

    /// Keep what stands on a card that is not sent, for the person's next words. Taken
    /// from the same people as its answer: see [`Self::on_card_answer`].
    fn on_card_entered(&mut self, entered: &CardEntered) -> Result<(), PortError> {
        let Some(principal) = &self.principal else {
            return Ok(());
        };
        let (device, person) = (principal.device.clone(), principal.person.clone());
        let actor = self.state.identity.actor(&device, person.as_ref())?;
        if !self.state.cards.entered(&actor, entered)?
            && person.is_none()
            && let Some(recognised) = self.state.voice.recognised_person(&device, self.connection)
        {
            let actor = self.state.identity.actor(&device, Some(&recognised))?;
            if self.state.cards.entered(&actor, entered)? {
                self.state.voice.card_in_use(&device);
            }
        }
        Ok(())
    }

    /// Queue a card's answer. The turn takes it when its time comes; what is
    /// wrong already now is answered at once.
    fn on_card_answer(&mut self, re: MessageId, answer: &CardAnswer) -> Result<(), PortError> {
        let Some(principal) = &self.principal else {
            self.deny(re, NOT_SIGNED_IN);
            return Ok(());
        };
        let (device, mut person) = (principal.device.clone(), principal.person.clone());
        let mut recognised_on = None;
        let actor = self.state.identity.actor(&device, person.as_ref())?;
        let mut checked = self.state.cards.answer(&actor, answer);
        // A card made in a spoken turn on a household device belongs to the person who was
        // recognised. It is theirs to answer there for as long as their chip shows.
        if person.is_none()
            && matches!(checked, Err(CardAnswerOutcome::CardUnknown))
            && let Some(recognised) = self.state.voice.recognised_person(&device, self.connection)
        {
            let actor = self.state.identity.actor(&device, Some(&recognised))?;
            checked = self.state.cards.answer(&actor, answer);
            person = Some(recognised);
            recognised_on = Some(self.connection);
            if checked.is_ok() {
                // The press is part of the conversation: its silence starts again.
                self.state.voice.card_in_use(&device);
            }
        }
        let outcome = match checked {
            Err(outcome) => outcome,
            Ok(pressed) => {
                let is_household = self
                    .principal
                    .as_ref()
                    .is_some_and(|principal| principal.person.is_none());
                let recognised = person.clone().filter(|_| recognised_on.is_some());
                let reply_for = self
                    .state
                    .voice
                    .card_reply_for(&device, is_household, recognised);
                let mut pending = self.pending_turn(
                    device,
                    person,
                    TurnStart::CardAnswer {
                        re,
                        assistant: answer.assistant.clone(),
                        card_id: answer.card_id.clone(),
                        pressed,
                        reply_for,
                    },
                );
                pending.recognised_on = recognised_on;
                match self.turn_queue().try_send(pending) {
                    Ok(()) => return Ok(()),
                    Err(_) => CardAnswerOutcome::Busy,
                }
            }
        };
        self.reply(
            re,
            &CardAnswerResult {
                card_id: answer.card_id.clone(),
                outcome,
            },
        );
        Ok(())
    }

    fn pending_turn(
        &self,
        device: DeviceId,
        person: Option<PersonId>,
        start: TurnStart,
    ) -> PendingTurn {
        let words = match &start {
            TurnStart::Typed { re, .. } => Some(*re),
            TurnStart::EmailSummary { .. } | TurnStart::CardAnswer { .. } => None,
        };
        let sink = ConnectionSink::new(self.commands.clone(), self.state.connections.clone());
        PendingTurn {
            device,
            person,
            recognised_on: None,
            capabilities: self.capabilities.clone(),
            start,
            sink: Arc::new(sink.about_words(words)),
        }
    }

    /// The queue of this connection's turns. One task takes them one by one,
    /// so they are answered in the order they arrived.
    fn turn_queue(&mut self) -> &tokio::sync::mpsc::Sender<PendingTurn> {
        let turns = self.turns.get_or_insert_with(|| {
            let (queue, mut waiting) =
                tokio::sync::mpsc::channel::<PendingTurn>(MAX_WAITING_TYPED_TURNS);
            let state = self.state.clone();
            let wrong_match_reported = self.wrong_match_reported.clone();
            let replies = card_replies::say_in_order(self.state.clone());
            let task = tokio::spawn(async move {
                while let Some(turn) = waiting.recv().await {
                    // Who acts is decided now, not when the turn was typed.
                    let allowed = matches!(state.identity.device_by_id(&turn.device), Ok(Some(_)));
                    let actor = state.identity.actor(&turn.device, turn.person.as_ref());
                    let (true, Ok(actor)) = (allowed, actor) else {
                        tracing::warn!("a turn is not run: its device or person cannot be read");
                        // The words go back to the person, who can send them again.
                        if let TurnStart::Typed { re, .. } = turn.start
                            && let Ok(envelope) = Envelope::reply(
                                MessageId(0),
                                re,
                                &PermissionDenied {
                                    reason: "This device or its person cannot be read now.".into(),
                                },
                            )
                        {
                            turn.sink.send(envelope);
                        }
                        continue;
                    };
                    let origin = TurnOrigin {
                        actor,
                        capabilities: turn.capabilities,
                        speaker_is_known: true,
                    };
                    match turn.start {
                        TurnStart::Typed { re, typed } => match &typed.about_email {
                            None => {
                                state.conversations.typed(origin, typed, turn.sink).await;
                            }
                            Some(about) => {
                                let asked = (re, &typed.assistant, &about.email);
                                run_email_turn(&state, origin, turn.sink, asked, |actor| {
                                    let words =
                                        state.email.words_about(actor, about, &typed.text)?;
                                    Some(PersonsWords {
                                        conversation: typed.conversation.clone(),
                                        ..words
                                    })
                                })
                                .await;
                            }
                        },
                        TurnStart::EmailSummary { re, asked } => {
                            let named = (re, &asked.assistant, &asked.email);
                            run_email_turn(&state, origin, turn.sink, named, |actor| {
                                state.email.summary_request(actor, &asked.email)
                            })
                            .await;
                        }
                        TurnStart::CardAnswer {
                            re,
                            assistant,
                            card_id,
                            pressed,
                            reply_for,
                        } => {
                            let still_theirs = || {
                                turn.recognised_on.is_none_or(|connection| {
                                    state.voice.recognised_person(&turn.device, connection)
                                        == turn.person
                                })
                            };
                            let result_sent = AtomicBool::new(false);
                            let running = run_card_answer(
                                &state,
                                origin,
                                turn.sink.clone(),
                                re,
                                assistant,
                                card_id.clone(),
                                pressed,
                                &still_theirs,
                                &result_sent,
                                reply_for,
                                &replies,
                            );
                            if turn.recognised_on.is_none() {
                                running.await;
                                continue;
                            }
                            // The turn has the person's permissions only while they are the
                            // recognised one. Only this turn stops: the queue goes on.
                            let keep_open = || state.voice.card_in_use(&turn.device);
                            let ended =
                                match_ended(&still_theirs, &keep_open, &wrong_match_reported);
                            tokio::select! {
                                biased;
                                () = ended => {
                                    if !result_sent.load(Ordering::SeqCst) {
                                        send_card_unknown(&turn.sink, re, card_id);
                                    } else if let Ok(envelope) = Envelope::new(
                                        MessageId(0),
                                        &state.voice.state_message(&turn.device),
                                    ) {
                                        turn.sink.send(envelope);
                                    }
                                }
                                () = running => {}
                            }
                        }
                    }
                }
            });
            TurnTask { queue, task }
        });
        &turns.queue
    }

    /// Start a call: the device listens at once, without the wake word. The voice loop
    /// starts here when the device has not sent sound yet. A personal device's person
    /// speaks the call; a household device's speaker is identified as after a wake word.
    /// A call takes over a held key: the loop hears the call, and what was said in the
    /// hold is dropped. Without a voice loop the start is refused.
    fn on_call_start(&mut self, re: MessageId, assistant: AssistantId) {
        let Some(principal) = &self.principal else {
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        let device = principal.device.clone();
        let person = principal.person.clone();
        if self.voice_session.is_none() {
            self.start_voice_session(Some(assistant.clone()));
        }
        if !self
            .state
            .voice
            .start_call(&device, self.connection, assistant, person)
        {
            self.deny(re, "voice is not available");
            return;
        }
        self.call_start = Some(re);
        if self.push_to_talk_held
            && let Some(voice_session) = &self.voice_session
        {
            voice_session.on_push_to_talk(PushToTalkChange::Cancelled);
        }
    }

    /// Mute or unmute the call. The voice loop starts here when it has not yet, so the
    /// mute holds for the sound that follows.
    fn on_call_mute(&mut self, re: MessageId, muted: bool) {
        let Some(principal) = &self.principal else {
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        let device = principal.device.clone();
        if self.voice_session.is_none() {
            self.start_voice_session(None);
        }
        if !self.state.voice.set_muted(&device, self.connection, muted) {
            self.deny(re, "voice is not available");
        }
    }

    /// End the call. Without a voice loop there is nothing to close, but the device is
    /// still told the conversation is closed. The ended session sends nothing more: it is
    /// dropped, and a fresh one starts for the next call. A key that is still held is
    /// pressed again there. The `voice.closed` answers the `call.start` it ends.
    fn on_call_end(&mut self, re: MessageId) {
        let Some(principal) = &self.principal else {
            self.deny(re, NOT_SIGNED_IN);
            return;
        };
        let call_start = self.call_start.take();
        if !self
            .state
            .voice
            .end_call(&principal.device, self.connection, call_start)
        {
            match call_start {
                Some(start) => self.reply(start, &Closed {}),
                None => self.send(&Closed {}),
            }
        } else {
            // Dropping it ends its loop, which cuts a running answer and a held request.
            self.voice_session = None;
            // The next call must not wait for the retry time.
            self.voice_tried_at = None;
            self.start_voice_session(None);
            if self.push_to_talk_held
                && let Some(voice_session) = &self.voice_session
            {
                voice_session.on_push_to_talk(PushToTalkChange::Pressed);
            }
        }
    }

    /// The push-to-talk key went down, was let go or was cancelled. A press starts the
    /// voice loop when there is none, at once and not after the retry wait. A release or
    /// a cancel with no loop has nothing to end and is ignored.
    fn on_push_to_talk(&mut self, re: MessageId, change: PushToTalkChange) {
        if self.principal.is_none() {
            self.deny(re, NOT_SIGNED_IN);
            return;
        }
        if change == PushToTalkChange::Pressed {
            self.close_stale_voice_session();
            if self.voice_session.is_none() {
                self.voice_tried_at = None;
                self.start_voice_session(None);
            }
            if self.voice_session.is_none() {
                self.deny(re, "voice is not available");
                return;
            }
        }
        self.push_to_talk_held = change == PushToTalkChange::Pressed;
        if let Some(voice_session) = &self.voice_session {
            voice_session.on_push_to_talk(change);
        }
    }

    // Session

    async fn on_hello(&mut self, re: MessageId, hello: Hello) -> Result<(), PortError> {
        if !ProtocolVersion::works_with_major(hello.version.major) {
            let behind = if hello.version.major < PROTOCOL_VERSION.major {
                Side::App
            } else {
                Side::Server
            };
            self.reply(re, &UpdateNeeded { behind });
            self.closing = true;
            return Ok(());
        }
        self.greeted = true;
        self.capabilities = hello.capabilities;
        self.state
            .connections
            .set_time_zone(self.connection, hello.time_zone.clone());
        if let Some(credential) = &hello.credential {
            // The credential is checked and the device attached under one lock, which a
            // sign-in also ends under. So an old credential changes nothing of the device.
            let Some(_held) = self.lock_set_up().await else {
                return Ok(());
            };
            if let Some(device) = self.state.identity.device_by_credential(credential)? {
                // It has its credential, so an approved request that was kept for it has
                // done its work.
                self.state.waiting_devices.remove_of_device(&device.id)?;
                self.become_device(device.id, device.person, credential.clone());
                // A person is removed without the lock.
                self.still_active()?;
            }
        }
        // A registered device is what is stored; before that, what it says it is.
        let web_app = match &self.principal {
            Some(principal) => self.is_web_app(&principal.device)?,
            None => self.capabilities.web_app,
        };
        if self.principal.is_none() {
            let form = if self.capabilities.admin_panel {
                Some(DeviceForm::AdminPanel)
            } else {
                self.capabilities.web_app.then_some(DeviceForm::WebApp)
            };
            let connected_at = self.state.clock.now();
            self.state.connections.set_open_without_sign_in(
                self.connection,
                OpenWithoutSignIn { form, connected_at },
            );
        }
        let person = self
            .principal
            .as_ref()
            .and_then(|principal| principal.person.clone());
        let role = match &person {
            Some(id) => self
                .state
                .identity
                .person_by_id(id)?
                .filter(|person| !person.removed)
                .map(|person| person.role),
            None => None,
        };
        if role == Some(WireRole::Admin)
            && let Some(time_zone) = &hello.time_zone
            && let Err(error) = self.fill_household_time_zone(time_zone).await
        {
            tracing::warn!("the household's time zone could not be filled in: {error}");
        }
        let welcome = Welcome {
            version: PROTOCOL_VERSION,
            server_version: crate::update::running_version(),
            household_name: self.state.identity.household_name()?,
            device: self
                .principal
                .as_ref()
                .map(|principal| principal.device.clone()),
            person,
            role,
        };
        self.reply(re, &welcome);
        // Set-up is offered to a household without an admin, and again to a
        // registered admin device while the first set-up is unfinished (no
        // household assistant yet), so it resumes after a reload. A web app is told only
        // while it is not signed in, until that set-up is finished, and nothing but that:
        // it sends the person to the admin panel.
        let setup = match (web_app, &self.principal) {
            (true, None) if !self.default_assistant_exists()? => Some(SetupNeeded {
                mail_account_set: false,
                suggested_household_address: None,
            }),
            (false, None) if !self.state.identity.has_admin()? => Some(self.setup_needed()?),
            (false, Some(_)) if self.setup_unfinished_for_admin()? => Some(self.setup_needed()?),
            _ => None,
        };
        if let Some(setup) = setup {
            self.send(&setup);
        }
        self.send_assistants()
    }

    /// A household that was set up before the set-up asked for a time zone gets that of
    /// the first admin device that connects. One that has a zone keeps it.
    async fn fill_household_time_zone(&self, time_zone: &str) -> Result<(), PortError> {
        let Some(principal) = &self.principal else {
            return Ok(());
        };
        let filled = self
            .state
            .settings
            .fill_household_time_zone(
                principal.person.as_ref(),
                Some(&principal.device),
                time_zone,
            )
            .await?;
        if filled {
            self.state.connections.wake_all();
        }
        Ok(())
    }

    /// Whether this registered device belongs to an admin and the household has
    /// no default household assistant yet (an assistant without an owner).
    fn setup_unfinished_for_admin(&self) -> Result<bool, PortError> {
        let Some(person) = self
            .principal
            .as_ref()
            .and_then(|principal| principal.person.as_ref())
        else {
            return Ok(false);
        };
        let is_admin = self
            .state
            .identity
            .person_by_id(person)?
            .is_some_and(|person| !person.removed && person.role == WireRole::Admin);
        if !is_admin {
            return Ok(false);
        }
        Ok(!self.default_assistant_exists()?)
    }

    /// Whether the household has its default assistant (one without an owner).
    fn default_assistant_exists(&self) -> Result<bool, PortError> {
        Ok(self
            .state
            .assistants
            .list()?
            .iter()
            .any(|assistant| assistant.owner.is_none()))
    }

    /// The offer of the set-up, with what its address field is filled with.
    fn setup_needed(&self) -> Result<SetupNeeded, PortError> {
        let chosen = household_address::stored(self.state.settings.values())?;
        let suggested_household_address = chosen.or_else(|| {
            let told = self.state.server_addresses.get()?;
            // IPv4 comes first among the home addresses.
            told.addresses
                .iter()
                .filter(|address| address.kind == ServerAddressKind::Home)
                .find_map(|address| address.address.parse::<SocketAddr>().ok())
                .map(|socket| socket.ip().to_string())
        });
        Ok(SetupNeeded {
            mail_account_set: self.mail_account().is_some(),
            suggested_household_address,
        })
    }

    /// Tell a device that just signed in what it needs from the start: its
    /// assistants, and where the server can be reached. Nothing is sent to a
    /// connection that is not a registered device, nor to the admin panel, which
    /// nobody talks to: a member does not get the household assistant's wake
    /// phrases there (decision 1541).
    fn send_assistants(&mut self) -> Result<(), PortError> {
        let Some(principal) = self.principal.clone() else {
            return Ok(());
        };
        if self.capabilities.admin_panel {
            return Ok(());
        }
        // Read after the device is known by its connection, so a change that
        // comes now is told by the watch and none is missed.
        if let Some(addresses) = self.state.server_addresses.get() {
            self.send(&addresses);
        }
        // One read, so the list and the figures describe the same assistants.
        let (assigned, figures) =
            assistants_and_figures_of_device(&self.state.assistants, &principal.device)?;
        let person = principal.person.clone();
        self.send(&assigned);
        self.send(&figures);
        // A person's apps are told their voice state. A failure does not fail the connect.
        // Queued under the lock of the broadcasts, so an older one cannot follow it.
        if let Some(person) = &person {
            send_voice_state_to_connection(
                &self.commands,
                &self.state.assistants,
                &self.state.identity,
                &*self.state.voice_store,
                person,
            );
        }
        Ok(())
    }

    /// Tell the live connections what the rest of the server asks them about this one.
    fn announce_capabilities(&self) {
        let connections = &self.state.connections;
        connections.set_idle_screen(self.connection, self.capabilities.idle_screen);
        connections.set_admin_panel(self.connection, self.capabilities.admin_panel);
        connections.set_can_ring_now(self.connection, self.capabilities.can_ring_now);
    }

    /// From now on this connection is that registered device, by that credential.
    fn become_device(
        &mut self,
        device: DeviceId,
        person: Option<PersonId>,
        credential: Credential,
    ) {
        let log: Arc<dyn EventLog> = self.state.event_log.clone();
        let positions: Arc<dyn Positions> = self.state.positions.clone();
        self.sync = Some(
            SyncSession::new(log, positions, device.clone(), person.clone())
                .with_shared_history(self.state.shared_history.clone()),
        );
        // Every way to become a device comes here. A failure does not stop the sign-in.
        if let Err(error) = self.keep_capabilities(&device) {
            tracing::warn!("a device's capabilities could not be kept: {error}");
        }
        // Before the device is known by its connection: from then on others send to it.
        self.announce_capabilities();
        self.state
            .connections
            .set_device(self.connection, device.clone());
        // The form the device said at sign-in, kept before notifications learn the
        // device is here, so routing already knows it. A failure does not stop the sign-in.
        if let Some(form) = self.device_form
            && let Err(error) = self.state.identity.set_device_form(&device, form)
        {
            tracing::warn!("a device's form could not be kept: {error}");
        }
        self.state.notifications.device_connected(&device);
        self.state.timers.device_connected(&device);
        self.admin_confirmation = None;
        self.principal = Some(Principal {
            device,
            person,
            credential,
        });
    }

    /// Whether this connection is still its device. When the device was revoked or signed
    /// out, its person removed, or its place taken by another installation, the connection
    /// forgets it and is closed. A connection that is not a registered device has nothing
    /// to lose: `true`.
    fn still_active(&mut self) -> Result<bool, PortError> {
        let Some(principal) = &self.principal else {
            return Ok(true);
        };
        if self
            .state
            .identity
            .credential_works(&principal.device, &principal.credential)?
        {
            return Ok(true);
        }
        self.admin_confirmation = None;
        self.principal = None;
        self.sync = None;
        self.closing = true;
        Ok(false)
    }

    fn mail_account(&self) -> Option<MailAccount> {
        MailAccount::load(&self.state.vault).ok().flatten()
    }

    // Permission

    /// Whether this connection's device may do an action. A connection that is
    /// not a registered device may do nothing.
    async fn decide(&self, area: &str, verb: Risk, owner: Owner) -> Result<Decision, PortError> {
        let Some(principal) = &self.principal else {
            return Ok(Decision::Deny {
                reason: NOT_SIGNED_IN.to_string(),
            });
        };
        let actor = self
            .state
            .identity
            .actor(&principal.device, principal.person.as_ref())?;
        let action = Action {
            area: area.to_string(),
            verb,
            owner,
        };
        Ok(self.state.permissions.check(&actor, &action).await)
    }

    /// Check an action, and answer `permission.denied` when it is not allowed.
    async fn allowed(
        &mut self,
        re: MessageId,
        area: &str,
        verb: Risk,
        owner: Owner,
    ) -> Result<bool, PortError> {
        match self.decide(area, verb, owner).await? {
            Decision::Allow => Ok(true),
            Decision::Deny { reason } => {
                self.deny(re, &reason);
                Ok(false)
            }
        }
    }

    // Set-up

    /// Set-up is open while the household has no admin. After that it is only for
    /// an admin: a registered device of an admin, or the connection on which an
    /// admin's address was just confirmed and which has not registered yet.
    /// Call it with the set-up lock held.
    async fn setup_open(&mut self) -> Result<bool, PortError> {
        if !self.state.identity.has_admin()? {
            return Ok(true);
        }
        if self.principal.is_some() {
            // The device may have been revoked while this request waited for the lock.
            if !self.still_active()? {
                return Ok(false);
            }
            let decision = self
                .decide("settings", Risk::Change, Owner::Household)
                .await?;
            return Ok(decision == Decision::Allow);
        }
        Ok(self
            .accepted_person()
            .await?
            .is_ok_and(|person| person.role == WireRole::Admin))
    }

    fn refuse_setup(&mut self, re: MessageId) {
        self.reply(
            re,
            &SetupRefused {
                reason: SetupRefusedReason::AlreadySetUp,
                detail: None,
            },
        );
    }

    async fn on_setup_mail_account(
        &mut self,
        re: MessageId,
        account: SetupMailAccount,
    ) -> Result<(), PortError> {
        let lock = self.state.write_lock.clone();
        let _held = lock.lock().await;
        if !self.setup_open().await? {
            self.refuse_setup(re);
            return Ok(());
        }
        let account = MailAccount {
            host: account.host,
            port: account.port,
            security: match account.security {
                WireMailSecurity::Tls => MailSecurity::Tls,
                WireMailSecurity::StartTls => MailSecurity::StartTls,
                WireMailSecurity::None => MailSecurity::None,
            },
            username: account.username,
            password: account.password,
            from_address: account.from_address,
        };
        account
            .save(&self.state.vault)
            .map_err(|e| PortError::other(e.to_string()))?;
        self.reply(re, &SetupSaved {});
        Ok(())
    }

    /// Whether the household's address of this message was looked up and leads
    /// to this server. Nothing is looked up for a confirmed or unchanged
    /// address, nor for a sender the set-up is not open to.
    async fn household_address_leads_here(
        &mut self,
        household: &SetupHousehold,
    ) -> Result<bool, PortError> {
        let Some(host) = household_address::household_host(&household.household_address) else {
            return Ok(false);
        };
        if household.household_address_confirmed
            || !self.setup_open().await?
            || household_address::stored(self.state.settings.values())?.as_ref() == Some(&host)
        {
            return Ok(false);
        }
        Ok(household_address::leads_here(&host, self.state.announcer.is_announcing()).await)
    }

    /// Whether the served certificate names this household address.
    async fn certificate_names_household(&self, host: &str) -> bool {
        match self.state.address_watch.get() {
            Some(watch) => watch.lock().await.household() == Some(host),
            None => false,
        }
    }

    async fn on_setup_household(
        &mut self,
        re: MessageId,
        household: SetupHousehold,
    ) -> Result<(), PortError> {
        // Looked up before the lock is taken, which is never held during a lookup.
        let leads_here = self.household_address_leads_here(&household).await?;
        let lock = self.state.write_lock.clone();
        {
            let _held = lock.lock().await;
            if !self.setup_open().await? {
                self.refuse_setup(re);
                return Ok(());
            }
            // Before anything is saved: the step is asked again as a whole.
            // The address to choose now; none when it is unchanged.
            let mut new_address = None;
            let refused = match household_address::household_host(&household.household_address) {
                None => Some(SetupRefusedReason::HouseholdAddressNotValid),
                Some(host) => {
                    let chosen = household_address::stored(self.state.settings.values())?;
                    if chosen.as_ref() == Some(&host) {
                        // A save that failed after it stored the address
                        // left the certificate behind: sign it now.
                        if !self.certificate_names_household(&host).await {
                            new_address = Some(host);
                        }
                        None
                    } else if self.state.identity.household_address_fixed()?
                        || self.default_assistant_exists()?
                    {
                        Some(SetupRefusedReason::HouseholdAddressFixed)
                    } else if !leads_here && !household.household_address_confirmed {
                        Some(SetupRefusedReason::HouseholdAddressElsewhere)
                    } else {
                        new_address = Some(host);
                        None
                    }
                }
            };
            if let Some(reason) = refused {
                self.reply(
                    re,
                    &SetupRefused {
                        reason,
                        detail: None,
                    },
                );
                return Ok(());
            }
            if household
                .time_zone
                .as_deref()
                .is_some_and(|name| !is_known_time_zone(name))
            {
                self.reply(
                    re,
                    &SetupRefused {
                        reason: SetupRefusedReason::TimeZoneNotKnown,
                        detail: None,
                    },
                );
                return Ok(());
            }
            // The set-up never stops on a language: one the interface does not
            // have becomes English.
            let language = household.interface_language.as_str();
            let language = if INTERFACE_LANGUAGES.contains(&language) {
                language
            } else {
                tracing::warn!("the interface has no language {language:?}: English is kept");
                ENGLISH
            };
            let (person, device) = match &self.principal {
                Some(principal) => (principal.person.clone(), Some(principal.device.clone())),
                None => {
                    let person = self.accepted_person().await?;
                    (person.ok().map(|person| person.id), None)
                }
            };
            // Signed before anything is saved, so a failure saves nothing. The
            // watch stays held until the certificate is served.
            let certificate = match new_address {
                Some(host) => {
                    let watch = self
                        .state
                        .address_watch
                        .get()
                        .ok_or_else(|| PortError::other("there is no certificate yet"))?
                        .lock()
                        .await;
                    let signed = watch
                        .sign_for_household(&host)
                        .map_err(|error| PortError::other(error.to_string()))?;
                    Some((watch, host, signed))
                }
                None => None,
            };
            if let Some((mut watch, host, signed)) = certificate {
                self.state
                    .settings
                    .save_in_setup(
                        person.as_ref(),
                        device.as_ref(),
                        HOUSEHOLD_ADDRESS,
                        host.as_str().into(),
                    )
                    .await?;
                watch.use_household(host, signed, &self.state);
            }
            self.state
                .settings
                .save_in_setup(
                    person.as_ref(),
                    device.as_ref(),
                    INTERFACE_LANGUAGE,
                    language.into(),
                )
                .await?;
            if let Some(time_zone) = &household.time_zone {
                self.state
                    .settings
                    .save_in_setup(
                        person.as_ref(),
                        device.as_ref(),
                        HOUSEHOLD_TIME_ZONE_SETTING,
                        time_zone.as_str().into(),
                    )
                    .await?;
            }
            self.state.connections.wake_all();
            let name = household.household_name.trim().to_string();
            self.state.identity.set_household_name(&name)?;
        }
        // The announcement is made after the lock is released, under the name
        // that is stored at that moment.
        if self.state.config.announce_on_mdns {
            self.state
                .announcer
                .rename(self.state.identity.clone())
                .await;
        }
        self.reply(re, &SetupSaved {});
        Ok(())
    }

    /// `models.*` before the device is registered, during the first set-up. As
    /// for the AI provider, only the first admin may ask: the household has an
    /// admin and the address of one was confirmed on this connection. Anyone
    /// else is told it is not theirs to ask.
    async fn on_setup_models(&mut self, envelope: &Envelope) -> Result<(), PortError> {
        let is_setup_admin = {
            let lock = self.state.write_lock.clone();
            let _held = lock.lock().await;
            self.state.identity.has_admin()? && self.setup_open().await?
        };
        self.state
            .models
            .handle(is_setup_admin, self.connection, envelope);
        Ok(())
    }

    async fn on_setup_ai_provider(
        &mut self,
        re: MessageId,
        provider: SetupAiProvider,
    ) -> Result<(), PortError> {
        let lock = self.state.write_lock.clone();
        let _held = lock.lock().await;
        // The first admin of this set-up must have confirmed a code on this
        // connection first; after that only an admin may set up.
        if !self.state.identity.has_admin()? {
            self.reply(
                re,
                &SetupRefused {
                    reason: SetupRefusedReason::AdminNotSignedIn,
                    detail: None,
                },
            );
            return Ok(());
        }
        if !self.setup_open().await? {
            self.refuse_setup(re);
            return Ok(());
        }
        // This step fixes the address, so one must be chosen before it.
        let Some(chosen) = household_address::stored(self.state.settings.values())? else {
            self.reply(
                re,
                &SetupRefused {
                    reason: SetupRefusedReason::HouseholdAddressMissing,
                    detail: None,
                },
            );
            return Ok(());
        };
        // Another window may have saved another one since the sender saw it.
        let seen = household_address::household_host(&provider.household_address);
        if seen.as_ref() != Some(&chosen) {
            self.send(&self.setup_needed()?);
            self.reply(
                re,
                &SetupRefused {
                    reason: SetupRefusedReason::HouseholdAddressChanged,
                    // The panel names it, so that going on is a choice.
                    detail: Some(chosen),
                },
            );
            return Ok(());
        }
        if !can_be_called(&provider.assistant_name) {
            self.reply(
                re,
                &SetupRefused {
                    reason: SetupRefusedReason::AssistantNameNotValid,
                    detail: None,
                },
            );
            return Ok(());
        }
        if !self
            .state
            .conversations
            .providers()
            .is_supported(&provider.provider_name)
        {
            self.reply(
                re,
                &SetupRefused {
                    reason: SetupRefusedReason::ProviderNotSupported,
                    detail: Some(format!(
                        "the provider {} is not supported",
                        provider.provider_name
                    )),
                },
            );
            return Ok(());
        }
        // OpenRouter needs a key: from this message, or one the vault already holds.
        if provider.provider_name == OPENROUTER
            && provider.api_key.is_empty()
            && self.state.vault.get(OPENROUTER_VAULT_SECRET_NAME).is_none()
        {
            self.reply(
                re,
                &SetupRefused {
                    reason: SetupRefusedReason::ApiKeyMissing,
                    detail: None,
                },
            );
            return Ok(());
        }
        // The key is stored before the reply. An empty key keeps the one in the vault.
        if !provider.api_key.is_empty()
            && let Err(error) = self
                .state
                .vault
                .set(OPENROUTER_VAULT_SECRET_NAME, &provider.api_key)
        {
            self.reply(
                re,
                &SetupRefused {
                    reason: SetupRefusedReason::VaultFailed,
                    detail: Some(error.to_string()),
                },
            );
            return Ok(());
        }
        // From here on the address stays. Fixed before the assistant is made: a
        // stop in between must not leave a finished set-up with an open address.
        self.state.identity.fix_household_address()?;
        make_default_assistant(
            &self.state.assistants,
            DefaultAssistantChoice {
                assistant_name: provider.assistant_name,
                language: provider.language,
                provider_name: provider.provider_name,
                model_name: provider.model_name,
            },
        )?;
        self.reply(re, &SetupSaved {});
        Ok(())
    }

    // An admin confirms at a household device

    /// This connection's device when it is a household device without a person.
    fn household_device(&self) -> Result<Option<DeviceId>, PortError> {
        let Some(principal) = self
            .principal
            .as_ref()
            .filter(|principal| principal.person.is_none())
        else {
            return Ok(None);
        };
        Ok(self
            .state
            .identity
            .device_by_id(&principal.device)?
            .filter(|device| device.kind == DeviceKind::Household && device.person.is_none())
            .map(|device| device.id))
    }

    /// [`Self::household_device`], answering `permission.denied` to anyone else.
    fn confirming_device(&mut self, re: MessageId) -> Result<Option<DeviceId>, PortError> {
        let device = self.household_device()?;
        if device.is_none() {
            self.deny(re, "only a household device may ask an admin to confirm");
        }
        Ok(device)
    }

    async fn on_confirmation_request_code(&mut self, re: MessageId) -> Result<(), PortError> {
        let Some(device) = self.confirming_device(re)? else {
            return Ok(());
        };
        let Some(_held) = self.lock_writes().await? else {
            return Ok(());
        };
        if self.state.confirmation_codes.is_blocked(&device) {
            self.reply(
                re,
                &AdminConfirmationRefused {
                    reason: AdminConfirmationRefusedReason::TooManyTries,
                },
            );
            return Ok(());
        }
        admin_confirmation::request_code(&self.state, &device)?;
        self.reply(re, &AdminConfirmationCodeRequested {});
        Ok(())
    }

    async fn on_confirmation_check_code(
        &mut self,
        re: MessageId,
        check: AdminConfirmationCheckCode,
    ) -> Result<(), PortError> {
        let Some(device) = self.confirming_device(re)? else {
            return Ok(());
        };
        let Some(_held) = self.lock_writes().await? else {
            return Ok(());
        };
        match admin_confirmation::check_code(&self.state, &device, &check.code)? {
            Ok(()) => {
                self.admin_confirmation = Some(Confirmation::new(device, &*self.state.clock));
                self.reply(
                    re,
                    &AdminConfirmationAccepted {
                        valid_for_seconds: admin_confirmation::VALID_FOR_SECONDS,
                    },
                );
            }
            Err(reason) => self.reply(re, &AdminConfirmationRefused { reason }),
        }
        Ok(())
    }

    // Signing in

    async fn on_sign_in_email(
        &mut self,
        re: MessageId,
        email: SignInEmail,
    ) -> Result<(), PortError> {
        // A new attempt starts again.
        self.cancel_waiting();
        self.accepted_sign_in = None;
        self.invite = None;
        let email = normalize_email(&email.email);
        // The same for a known and an unknown address. A code that is out already
        // goes on working.
        if !self.state.sign_in_limits.ask_code(self.place, &email) {
            self.reply(
                re,
                &Refused {
                    reason: RefusedReason::TooManyTries,
                },
            );
            return Ok(());
        }
        self.sign_in_attempt = Some(SignInAttempt {
            email: email.clone(),
            started_at: self.state.clock.now().0,
            wrong_tries: 0,
            locked: None,
        });
        if !self.state.identity.has_admin()? {
            // Set-up: a code goes to any address, and a failing mail is told.
            let Some(account) = self.mail_account() else {
                self.state
                    .sign_in_limits
                    .code_was_not_sent(self.place, &email);
                self.reply(
                    re,
                    &SetupRefused {
                        reason: SetupRefusedReason::MailFailed,
                        detail: Some("no mail account is set".to_string()),
                    },
                );
                return Ok(());
            };
            let Some(to_mail) = self.state.sign_in_codes.issue_for_mail(&email) else {
                tracing::warn!("a sign-in code could not be made: too many codes are waiting");
                self.reply(
                    re,
                    &SetupRefused {
                        reason: SetupRefusedReason::MailFailed,
                        detail: Some("too many sign-in codes are waiting".to_string()),
                    },
                );
                return Ok(());
            };
            match send_sign_in_code(&account, &email, &to_mail.code).await {
                Ok(()) => self.reply(re, &CodeSent {}),
                Err(error) => {
                    // A code that was not mailed must not be redeemable. Trying the
                    // mail account until it works does not run into the limit.
                    if let Some(number) = to_mail.new {
                        self.state.sign_in_codes.forget_code(&email, number);
                    }
                    self.state
                        .sign_in_limits
                        .code_was_not_sent(self.place, &email);
                    self.reply(
                        re,
                        &SetupRefused {
                            reason: SetupRefusedReason::MailFailed,
                            detail: Some(error.to_string()),
                        },
                    );
                }
            }
            return Ok(());
        }
        // Whether the address is known is not told: the answer comes at once and
        // the mail goes in the background.
        let known = self
            .state
            .identity
            .person_by_email(&email)?
            .is_some_and(|person| !person.removed);
        if known {
            match self.mail_account() {
                Some(account) => match self.state.sign_in_codes.issue_for_mail(&email) {
                    Some(to_mail) => {
                        let codes = self.state.sign_in_codes.clone();
                        tokio::spawn(async move {
                            let sent = send_sign_in_code(&account, &email, &to_mail.code).await;
                            if let Err(error) = sent {
                                tracing::warn!("a sign-in code could not be mailed: {error}");
                                if let Some(number) = to_mail.new {
                                    codes.forget_code(&email, number);
                                }
                            }
                        });
                    }
                    None => tracing::warn!(
                        "a sign-in code could not be mailed: too many codes are waiting"
                    ),
                },
                None => tracing::warn!("a sign-in code could not be mailed: no mail account"),
            }
        } else {
            // No code for this address, and an old one must not work any more.
            // The answers to `signin.code` come from the connection, so they are
            // the same as for a known address.
            self.state.sign_in_codes.forget(&email);
        }
        self.reply(re, &CodeSent {});
        Ok(())
    }

    /// Check a code. Without an admin, the address that confirms a code becomes the
    /// first admin, at once, so that only one address can win.
    async fn on_sign_in_code(&mut self, re: MessageId, code: SignInCode) -> Result<(), PortError> {
        self.cancel_waiting();
        self.accepted_sign_in = None;
        self.invite = None;
        let email = normalize_email(&code.email);
        let lock = self.state.write_lock.clone();
        let _held = lock.lock().await;
        let now = self.state.clock.now().0;
        // The code may have been asked for on an earlier connection: a phone drops
        // it while its person reads the mail. The code's own time and its own count
        // of wrong tries, both in the database, still hold.
        let attempt = match &mut self.sign_in_attempt {
            Some(attempt) if attempt.email == email => attempt,
            other => other.insert(SignInAttempt {
                email: email.clone(),
                started_at: now,
                wrong_tries: 0,
                locked: None,
            }),
        };
        // The attempt's own state answers first, so a locked or expired attempt
        // never uses up a code or counts a try against it.
        if attempt.locked.is_none() && now - attempt.started_at > VALID_MS {
            attempt.locked = Some(RefusedReason::Expired);
        }
        // So does the place it comes from: one that has to wait cannot try a code, and
        // cannot use up the tries of the person the code is for.
        let limits = &self.state.sign_in_limits;
        let reason = if let Some(reason) = attempt.locked {
            Some(reason)
        } else if !limits.may_try_code(self.place, &email) {
            Some(RefusedReason::TooManyTries)
        } else if self.state.sign_in_codes.check(&email, &code.code) {
            None
        } else {
            limits.wrong_code(self.place, &email);
            attempt.wrong_tries += 1;
            if attempt.wrong_tries >= MAX_CODE_TRIES {
                attempt.locked = Some(RefusedReason::TooManyTries);
                attempt.locked
            } else {
                Some(RefusedReason::Wrong)
            }
        };
        if let Some(reason) = reason {
            self.reply(re, &Refused { reason });
            return Ok(());
        }
        let known = self
            .state
            .identity
            .person_by_email(&email)?
            .is_some_and(|person| !person.removed);
        if !known && self.state.identity.create_first_admin(&email)?.is_none() {
            // Not a person of the household, and the admin is there already.
            self.reply(
                re,
                &Refused {
                    reason: RefusedReason::Wrong,
                },
            );
            return Ok(());
        }
        self.accepted_sign_in = Some(AcceptedSignIn::Code(email));
        self.reply(re, &SignInAccepted {});
        Ok(())
    }

    /// Use a one-time link: a valid one is treated like an accepted code for its
    /// person's address. Anything else is refused as a wrong code.
    async fn on_sign_in_link(&mut self, re: MessageId, link: SignInLink) -> Result<(), PortError> {
        self.cancel_waiting();
        self.accepted_sign_in = None;
        self.invite = None;
        let lock = self.state.write_lock.clone();
        let _held = lock.lock().await;
        match self.state.admin.redeem_admin_link(&link.link_token)? {
            Some(accepted) => {
                self.accepted_sign_in = Some(AcceptedSignIn::Link(accepted));
                self.reply(re, &SignInAccepted {});
            }
            None => self.reply(
                re,
                &Refused {
                    reason: RefusedReason::Wrong,
                },
            ),
        }
        Ok(())
    }

    async fn on_google_sign_in_start(&mut self, re: MessageId) {
        let started = if self.state.sign_in_limits.ask_google(self.place) {
            self.state.google_sign_in.start_sign_in().await
        } else {
            Err(GoogleRefusedReason::TooManyTries)
        };
        match started {
            Ok(code) => self.reply(re, &code),
            Err(reason) => self.reply(re, &GoogleRefused { reason }),
        }
    }

    /// A person who is done on Google's page is treated like one with an accepted
    /// code for their own address.
    async fn on_google_sign_in_check(&mut self, re: MessageId, check: GoogleSignInCheck) {
        let google = self.state.google_sign_in.clone();
        match google.check_sign_in(&check.attempt_token).await {
            Checked::Waiting => self.reply(re, &GoogleWaiting {}),
            Checked::Done(person) => {
                self.cancel_waiting();
                self.invite = None;
                self.accepted_sign_in = Some(AcceptedSignIn::Google {
                    email: person.email,
                    attempt_token: check.attempt_token,
                });
                self.reply(re, &SignInAccepted {});
            }
            Checked::Refused(reason) => self.reply(re, &GoogleRefused { reason }),
        }
    }

    /// The person went back. An attempt that was accepted meanwhile does not stand any more.
    fn on_google_sign_in_cancel(&mut self, cancel: &GoogleSignInCancel) {
        self.state.google_sign_in.end_sign_in(&cancel.attempt_token);
    }

    /// Who signed in here with a code, a link or Google, and registered no device yet. Or
    /// why nobody did: also when what they signed in with has ended since. Asking uses
    /// nothing up.
    async fn accepted_person(&self) -> Result<Result<Person, RefusedReason>, PortError> {
        let (email, stands) = match &self.accepted_sign_in {
            None => return Ok(Err(RefusedReason::Wrong)),
            Some(AcceptedSignIn::Code(email)) => (email, true),
            Some(AcceptedSignIn::Link(link)) => {
                (&link.email, self.state.admin.admin_link_stands(link)?)
            }
            Some(AcceptedSignIn::Google {
                email,
                attempt_token,
            }) => {
                let google = &self.state.google_sign_in;
                (email, google.sign_in_stands(attempt_token).await)
            }
        };
        if !stands {
            return Ok(Err(RefusedReason::Expired));
        }
        let person = self.state.identity.person_by_email(email)?;
        Ok(person
            .filter(|person| !person.removed)
            .ok_or(RefusedReason::Wrong))
    }

    /// Whose device is being set up here. None before a personal sign-in was accepted or
    /// an admin approved the request to join, and on a device that is signed in. The person
    /// and the request are checked again at each ask.
    async fn set_up_for(&self) -> Result<Option<SetUpFor>, PortError> {
        if self.principal.is_some() {
            return Ok(None);
        }
        if let Some(own) = &self.own_request {
            let request = self.state.waiting_devices.get(&own.request)?;
            return Ok(request
                .filter(|request| request.approved)
                .map(SetUpFor::Household));
        }
        let person = self.accepted_person().await?;
        Ok(person.ok().map(|person| SetUpFor::Person(person.id)))
    }

    /// A device that is being set up may read the rooms, as suggestions for its room, once
    /// it is certain whose it is. An invite alone is not enough: a stranger may have it.
    async fn on_list_rooms(&mut self, re: MessageId) -> Result<(), PortError> {
        if self.set_up_for().await?.is_some() {
            let rooms = super::rooms::rooms_listed(&self.state.identity)?;
            self.reply(re, &rooms);
        } else {
            self.deny(re, NOT_SIGNED_IN);
        }
        Ok(())
    }

    /// The devices that the device being set up may take the place of.
    async fn on_list_existing_devices(
        &mut self,
        re: MessageId,
        list: ListExistingDevices,
    ) -> Result<(), PortError> {
        let set_up_for = self.set_up_for().await?;
        let browser_key = usable_browser_key(list.browser_key.as_deref());
        let identity = &self.state.identity;
        let connected = self.state.connections.connected_devices();
        let devices = match set_up_for {
            None => {
                self.deny(re, NOT_SIGNED_IN);
                return Ok(());
            }
            Some(SetUpFor::Person(person)) => {
                identity.existing_devices(Some(&person), &connected, browser_key)?
            }
            Some(SetUpFor::Household(request)) => {
                let mut devices = identity.existing_devices(None, &connected, browser_key)?;
                // It registered already and lost the answer: it stays what it became then.
                if let Some(became) = &request.registered_device {
                    devices.retain(|one| request.took_a_place() && &one.device == became);
                }
                devices
            }
        };
        self.reply(re, &ExistingDevices { devices });
        Ok(())
    }

    fn on_sign_in_invite(&mut self, re: MessageId, invite: SignInInvite) -> Result<(), PortError> {
        self.cancel_waiting();
        self.accepted_sign_in = None;
        self.invite = None;
        if self.wrong_invites >= MAX_INVITE_TRIES
            || !self.state.sign_in_limits.may_try_invite(self.place)
        {
            self.reply(
                re,
                &Refused {
                    reason: RefusedReason::TooManyTries,
                },
            );
            return Ok(());
        }
        match self.state.device_invites.check(&invite.code)? {
            // Not used up yet: a use is counted when an admin approves the device.
            Ok(()) => {
                self.invite = Some(invite.code.trim().to_string());
                self.reply(re, &SignInAccepted {});
            }
            Err(reason) => {
                self.state.sign_in_limits.wrong_invite(self.place);
                self.wrong_invites += 1;
                let reason = if self.wrong_invites >= MAX_INVITE_TRIES {
                    RefusedReason::TooManyTries
                } else {
                    reason
                };
                self.reply(re, &Refused { reason });
            }
        }
        Ok(())
    }

    /// Take the write lock for a device that is being set up or says hello. Held so that an
    /// approval cannot run between reading a request and linking this connection to it, or
    /// removing it, and no sign-in ends while this connection becomes its device. `None`:
    /// a newer tab took this one's place while it waited, and it is closing.
    async fn lock_set_up(&mut self) -> Option<OwnedMutexGuard<()>> {
        let held = self.state.write_lock.clone().lock_owned().await;
        let connections = &self.state.connections;
        if connections
            .unless_replaced(self.connection, || ())
            .is_none()
        {
            self.closing = true;
            return None;
        }
        Some(held)
    }

    /// Whether what is being set up is a web app that may not be yet: the first set-up of
    /// the server is not finished. It is told so then. Ask it before anything is stored or
    /// used up, so the same code or invite still works after that set-up.
    ///
    /// A request that is stored says what it is. Anything else is a web app when its form
    /// says so, or what it can do, as told in the hello or here. It is stored as one then,
    /// so what comes later agrees.
    fn is_too_early(
        &mut self,
        re: MessageId,
        request: Option<&WaitingRequest>,
        form: &mut DeviceForm,
        capabilities: &mut Capabilities,
    ) -> Result<bool, PortError> {
        let web_app = match request {
            Some(request) => request.form == DeviceForm::WebApp,
            None => {
                let says_so = *form == DeviceForm::WebApp
                    || capabilities.web_app
                    || self.capabilities.web_app;
                if says_so {
                    *form = DeviceForm::WebApp;
                    capabilities.web_app = true;
                }
                says_so
            }
        };
        if !web_app || self.default_assistant_exists()? {
            return Ok(false);
        }
        let reason = RefusedReason::SetupNotFinished;
        self.reply(re, &Refused { reason });
        Ok(true)
    }

    /// A household device announces itself: it asks to join, or comes back to its request.
    async fn on_ask_to_join(&mut self, re: MessageId, mut ask: AskToJoin) -> Result<(), PortError> {
        // A registered device does not ask.
        if self.principal.is_some() {
            return Ok(());
        }
        let Some(_held) = self.lock_set_up().await else {
            return Ok(());
        };
        let request = self.request_of(ask.waiting_token.as_ref())?;
        if self.is_too_early(re, request.as_ref(), &mut ask.form, &mut ask.capabilities)? {
            return Ok(());
        }
        if ask.form == DeviceForm::AdminPanel {
            self.deny(re, "an admin panel is always a person's own");
            return Ok(());
        }
        self.capabilities = ask.capabilities.clone();
        self.accepted_sign_in = None;
        // A new announcement replaces an earlier one of this connection. One that another
        // connection took over is not this one's to remove.
        let earlier = self.cancel_waiting();
        let result = self.ask_to_join(re, ask);
        // A request this connection now waits with stays. So does one an admin already
        // approved: its device goes on with it when it comes back with its token.
        if let Some(earlier) = earlier
            && !self.has_request(&earlier)
            && self
                .state
                .waiting_devices
                .get(&earlier)?
                .is_some_and(|request| request.is_waiting())
        {
            self.state.waiting_devices.remove(&earlier)?;
        }
        result
    }

    fn ask_to_join(&mut self, re: MessageId, ask: AskToJoin) -> Result<(), PortError> {
        let live = LiveConnection {
            connection: self.commands.clone(),
            ask_message: re,
        };
        // A device that shows the token of its request takes that request over. What is
        // stored stays, whatever this announcement says.
        if let Some(waiting_token) = ask.waiting_token
            && let Some(request) = self
                .state
                .waiting_devices
                .take_over(&waiting_token, live.clone())?
        {
            if request.rejected {
                return self.tell_rejected(re, &request);
            }
            self.own_request = Some(OwnRequest {
                request: request.device.clone(),
                becomes: request.becomes().clone(),
                waiting_token: waiting_token.clone(),
            });
            // The same token: a reply lost on the way strands nothing.
            if request.approved {
                self.reply(re, &JoinApproved { waiting_token });
            } else {
                let match_number = request.match_number;
                self.reply(
                    re,
                    &WaitingForApproval {
                        waiting_token,
                        match_number,
                    },
                );
            }
            return Ok(());
        }
        let device = DeviceId(new_id());
        let (waiting_token, match_number) = self.state.waiting_devices.add(
            &NewRequest {
                device: device.clone(),
                capabilities: ask.capabilities,
                form: ask.form,
                invite: self.invite.clone(),
            },
            live,
        )?;
        self.own_request = Some(OwnRequest {
            request: device.clone(),
            becomes: device,
            waiting_token: waiting_token.clone(),
        });
        self.reply(
            re,
            &WaitingForApproval {
                waiting_token,
                match_number,
            },
        );
        Ok(())
    }

    /// An admin rejected the request, and its device did not hear it: it is told now, and
    /// forgets its token, so the request is done with.
    fn tell_rejected(&mut self, re: MessageId, request: &WaitingRequest) -> Result<(), PortError> {
        self.state.waiting_devices.remove(&request.device)?;
        let reason = RefusedReason::NotApproved;
        self.reply(re, &Refused { reason });
        self.closing = true;
        Ok(())
    }

    async fn on_register(
        &mut self,
        re: MessageId,
        mut register: Register,
    ) -> Result<(), PortError> {
        // A device that is a registered device already is not registered twice.
        if self.principal.is_some() {
            return Ok(());
        }
        let Some(_held) = self.lock_set_up().await else {
            return Ok(());
        };
        let request = self.request_of(household_token(&register))?;
        if self.is_too_early(
            re,
            request.as_ref(),
            &mut register.form,
            &mut register.capabilities,
        )? {
            return Ok(());
        }
        match register.kind {
            DeviceKind::Personal => self.register_personal(re, register).await,
            DeviceKind::Household => self.register_household(re, register, request),
        }
    }

    /// The last step of a household device: its request was approved, and it has its name
    /// and its room now.
    fn register_household(
        &mut self,
        re: MessageId,
        register: Register,
        request: Option<WaitingRequest>,
    ) -> Result<(), PortError> {
        let request = match request {
            Some(request) if request.rejected => return self.tell_rejected(re, &request),
            Some(request) if request.approved => request,
            _ => {
                let reason = RefusedReason::NotApproved;
                self.reply(re, &Refused { reason });
                return Ok(());
            }
        };
        let is_online_unconfirmed = self.is_online_unconfirmed(&register);
        let new = NewDevice {
            id: request.device.clone(),
            kind: DeviceKind::Household,
            person: None,
            name: register.name,
            room: register.room,
            capabilities: register.capabilities.clone(),
        };
        // No newer tab can take this one's place while that is written.
        let registered = self.state.connections.unless_replaced(self.connection, || {
            self.state.identity.register_approved_device(
                &request,
                new,
                register.existing_device,
                usable_browser_key(register.browser_key.as_deref()),
                is_online_unconfirmed,
            )
        });
        let Some(registered) = registered else {
            self.closing = true;
            return Ok(());
        };
        let (device, credential) = match registered? {
            Ok(registered) => registered,
            // The request stays approved, so the person chooses again.
            Err(reason) => {
                self.reply(re, &Refused { reason });
                return Ok(());
            }
        };
        self.take_place_of_earlier_installation(&device);
        // Only the stored request stays, until the device says hello with this credential:
        // when the answer is lost, the same token gets a fresh one.
        self.state
            .waiting_devices
            .disconnect(&request.device, &self.commands);
        // It may have asked with another request before.
        self.cancel_waiting();
        self.capabilities = register.capabilities;
        // The stored form stays, whatever the device says now.
        self.device_form = Some(request.form);
        self.become_device(device.clone(), None, credential.clone());
        self.reply(
            re,
            &Granted {
                credential,
                device,
                person: None,
                role: None,
            },
        );
        self.send_assistants()
    }

    /// Whether the device that was chosen is online, and the person did not say that it may
    /// be taken over then. Under the write lock, under which alone a connection becomes a
    /// device, so none comes online before this one is registered.
    fn is_online_unconfirmed(&self, register: &Register) -> bool {
        !register.confirms_online_device
            && register.existing_device.as_ref().is_some_and(|existing| {
                let connected = self.state.connections.connected_devices();
                connected.contains(existing)
            })
    }

    /// This connection is about to be a device that another installation was, or may have
    /// been: its connections are ended, and what is kept for it is reset. Call it as soon as
    /// the new credential is written, under the same write lock, and before
    /// [`Self::become_device`].
    fn take_place_of_earlier_installation(&self, device: &DeviceId) {
        // First: what the earlier one still had queued is not taken any more.
        self.state.connections.close_others(device, self.connection);
        self.state.confirmation_codes.forget(device);
        self.state.notifications.device_replaced(device);
    }

    async fn register_personal(
        &mut self,
        re: MessageId,
        register: Register,
    ) -> Result<(), PortError> {
        // The person was made (the first admin) or found when the code was confirmed.
        let person = match self.accepted_person().await? {
            Ok(person) => person,
            Err(reason) => {
                self.accepted_sign_in = None;
                self.reply(re, &Refused { reason });
                return Ok(());
            }
        };
        let is_online_unconfirmed = self.is_online_unconfirmed(&register);
        let mut new = NewDevice {
            id: DeviceId(new_id()),
            kind: DeviceKind::Personal,
            person: Some(person.id.clone()),
            name: register.name,
            room: register.room,
            capabilities: register.capabilities.clone(),
        };
        let form = register.form;
        let browser_key = usable_browser_key(register.browser_key.as_deref());
        let identity = &self.state.identity;
        let write = || {
            if let Some(existing) = register.existing_device {
                new.id = existing;
                let taken =
                    identity.take_device_place(&new, form, browser_key, is_online_unconfirmed)?;
                return Ok(taken.map(|credential| (new.id, credential)));
            }
            if let Some(browser_key) = browser_key {
                return Ok(Ok(identity.register_in_browser(new, form, browser_key)?));
            }
            let device = new.id.clone();
            Ok(Ok((device, identity.register_device(new)?)))
        };
        let registered = match &self.accepted_sign_in {
            // Another connection with the same attempt waits for the write lock, and finds
            // it used up.
            Some(AcceptedSignIn::Google { attempt_token, .. }) => self
                .state
                .google_sign_in
                .register_with(attempt_token, write)?,
            _ => write()?,
        };
        let (device, credential) = match registered {
            Ok(registered) => registered,
            Err(reason) => {
                // It was cancelled just now. After any other refusal the sign-in stays
                // accepted here, so the person chooses again.
                if reason == RefusedReason::Expired {
                    self.accepted_sign_in = None;
                }
                self.reply(re, &Refused { reason });
                return Ok(());
            }
        };
        self.take_place_of_earlier_installation(&device);
        self.accepted_sign_in = None;
        self.capabilities = register.capabilities;
        self.device_form = Some(register.form);
        self.become_device(device.clone(), Some(person.id.clone()), credential.clone());
        self.reply(
            re,
            &Granted {
                credential,
                device,
                person: Some(person.id),
                role: Some(person.role),
            },
        );
        // As after a hello: an admin who signs in goes on with an unfinished set-up.
        if self.setup_unfinished_for_admin()? {
            self.send(&self.setup_needed()?);
        }
        self.send_assistants()
    }

    /// "Start over" on a device that waits: its request is taken back. It asks by its
    /// waiting token, before or after a sign-in, and learns nothing from the answer.
    async fn on_withdraw(&mut self, re: MessageId, withdraw: &Withdraw) -> Result<(), PortError> {
        let removed_device = {
            let _held = self.state.write_lock.clone().lock_owned().await;
            // A newer tab of a web app may have taken this one's place meanwhile, and
            // none can while the request and its device are taken out.
            let taken = self.state.connections.unless_replaced(self.connection, || {
                self.take_back_request(&withdraw.waiting_token)
            });
            let Some(taken) = taken else {
                self.closing = true;
                return Ok(());
            };
            let request = taken?;
            // It registered meanwhile: a new device goes too, and one whose place it took
            // is signed out.
            let removed_device = request
                .as_ref()
                .and_then(|request| request.registered_device.clone());
            if let Some(device) = &removed_device {
                self.end_sign_in_of(device);
            }
            if let Some(request) = &request {
                if self.has_request(&request.device) {
                    self.own_request = None;
                }
                // The row of one that was approved went with its device. Its live link not.
                if request.approved {
                    self.state.waiting_devices.remove(&request.device)?;
                }
            }
            removed_device
        };
        self.reply(re, &Withdrawn {});
        if removed_device.is_some() {
            self.tell_voice_state_after_removal();
        }
        Ok(())
    }

    /// Take out the request of a waiting token. One that was approved is undone: the invite
    /// gets its use back, and the device it registered as, which has not said hello with
    /// its credential yet, loses it. The live link of that one is left to the caller, who
    /// ends the connections of the device first. Must not call the connections' registry.
    fn take_back_request(&self, token: &str) -> Result<Option<WaitingRequest>, PortError> {
        let Some(request) = self.state.waiting_devices.request_of_token(token)? else {
            return Ok(None);
        };
        if request.approved {
            // The device, the invite's use and the row of the request, all or nothing.
            self.state.identity.undo_approved_request(&request)?;
        } else {
            self.state.waiting_devices.remove(&request.device)?;
        }
        Ok(Some(request))
    }

    /// A registered device was removed or signed out just now: end its connections, and drop
    /// what is kept for it. This one still answers when it is the device itself. Under the
    /// write lock that the sign-in was ended under, so that a next sign-in is not ended with
    /// it.
    fn end_sign_in_of(&mut self, device: &DeviceId) {
        // First: what the device still had queued is not taken any more.
        let connections = &self.state.connections;
        connections.end_sign_in(device, Some(self.connection));
        self.state.confirmation_codes.forget(device);
        self.state.notifications.device_revoked(device);
        if self
            .principal
            .as_ref()
            .is_some_and(|principal| &principal.device == device)
        {
            self.closing = true;
        }
    }

    /// The wake words a person records may have changed with a removed device.
    fn tell_voice_state_after_removal(&self) {
        crate::enrolment::send_voice_state_to_connected_people(
            &self.state.connections,
            &self.state.assistants,
            &self.state.identity,
            &*self.state.voice_store,
        );
    }

    // What an admin does

    async fn on_invite_person(
        &mut self,
        re: MessageId,
        invite: InvitePerson,
    ) -> Result<(), PortError> {
        let Some(_held) = self.lock_allowed(re, "people", Owner::Household).await? else {
            return Ok(());
        };
        let person = self
            .state
            .identity
            .invite_person(&invite.email, invite.role)?;
        self.reply(re, &PersonInvited { person: person.id });
        self.state.connections.people_changed();
        Ok(())
    }

    async fn on_list_people(&mut self, re: MessageId) -> Result<(), PortError> {
        let people = {
            let Some(_held) = self.lock_allowed(re, "people", Owner::Household).await? else {
                return Ok(());
            };
            self.state.identity.list_people()?
        };
        let people = people
            .into_iter()
            .map(|person| {
                Ok(ListedPerson {
                    name: self.state.identity.person_name(&person.id)?,
                    person: person.id,
                    email: person.email,
                    role: person.role,
                })
            })
            .collect::<Result<Vec<_>, PortError>>()?;
        self.reply(re, &PeopleListed { people });
        Ok(())
    }

    /// The person whose kept conversations this device may show: the one it belongs to. A
    /// household device has none, also while it recognises somebody. It is denied then.
    fn person_with_conversations(&mut self, re: MessageId) -> Option<PersonId> {
        let person = match &self.principal {
            None => Err(NOT_SIGNED_IN),
            Some(principal) => principal
                .person
                .clone()
                .ok_or("conversations show on a person's own device only"),
        };
        person.map_err(|reason| self.deny(re, reason)).ok()
    }

    fn on_conversations_list(
        &mut self,
        re: MessageId,
        list: &ConversationsList,
    ) -> Result<(), PortError> {
        let Some(person) = self.person_with_conversations(re) else {
            return Ok(());
        };
        let Some(device) = self.principal.as_ref().map(|one| one.device.clone()) else {
            return Ok(());
        };
        let actor = self.state.identity.actor(&device, Some(&person))?;
        let page = self
            .state
            .conversations
            .kept_page(&actor, list.after.as_ref())?;
        self.reply(re, &page);
        Ok(())
    }

    fn on_conversation_read(
        &mut self,
        re: MessageId,
        read: &ConversationRead,
    ) -> Result<(), PortError> {
        let Some(person) = self.person_with_conversations(re) else {
            return Ok(());
        };
        let lines = self.state.conversations.kept_lines(
            &person,
            &read.conversation_id,
            read.before_line,
        )?;
        match lines {
            Some(lines) => self.reply(re, &lines),
            None => self.deny(re, NO_SUCH_CONVERSATION),
        }
        Ok(())
    }

    /// Every member of the household, for any signed-in device.
    fn on_household_people(&mut self, re: MessageId) -> Result<(), PortError> {
        if self.principal.is_none() {
            self.deny(re, NOT_SIGNED_IN);
            return Ok(());
        }
        let people = self
            .state
            .identity
            .household_members(self.state.settings.values())?;
        self.reply(re, &HouseholdPeople { people });
        Ok(())
    }

    /// The members of the household as they are now, to a signed-in device that did not
    /// ask: they changed. Its own person may be the one who was removed meanwhile.
    fn send_household_people(&mut self) -> Result<(), PortError> {
        if !self.still_active()? || self.principal.is_none() {
            return Ok(());
        }
        let values = self.state.settings.values();
        let people = self.state.identity.household_members(values)?;
        self.send(&HouseholdPeople { people });
        Ok(())
    }

    async fn on_list_waiting(&mut self, re: MessageId) -> Result<(), PortError> {
        let devices = {
            let Some(_held) = self.lock_allowed(re, "devices", Owner::Household).await? else {
                return Ok(());
            };
            self.state.waiting_devices.list()?
        };
        self.reply(re, &WaitingDevices { devices });
        Ok(())
    }

    /// What is open without a sign-in, for an admin. Read from the open connections: nothing
    /// of it is stored.
    async fn on_list_not_signed_in(&mut self, re: MessageId) -> Result<(), PortError> {
        if !self
            .allowed(re, "devices", Risk::Change, Owner::Household)
            .await?
        {
            return Ok(());
        }
        let open_without_sign_in = self.state.connections.open_without_sign_in();
        self.reply(
            re,
            &NotSignedIn {
                open_without_sign_in,
            },
        );
        Ok(())
    }

    /// Approve a request to join. The device is not in the list yet: it gets its name and
    /// its room next, and registers with them.
    async fn on_approve(&mut self, re: MessageId, approve: ApproveDevice) -> Result<(), PortError> {
        let Some(_held) = self.lock_allowed(re, "devices", Owner::Household).await? else {
            return Ok(());
        };
        let request = approve.device;
        let live = self.state.waiting_devices.live_connection(&request);
        match self.state.waiting_devices.approve(&request) {
            Ok(Approval::Done) => {
                // Told at once when it is connected. When it is away, or the send fails, it
                // is told when it is back.
                if let Some(live) = live {
                    let _ = live.connection.send(Command::Approved { request });
                }
                self.reply(re, &DeviceDone {});
            }
            Ok(Approval::NotWaiting) => {
                self.deny(re, "that device is not waiting for approval");
            }
            Ok(Approval::InviteEnded) => {
                self.state.waiting_devices.remove(&request)?;
                if let Some(live) = live {
                    let _ = live.connection.send(Command::Refuse {
                        request,
                        reason: RefusedReason::Expired,
                        re: live.ask_message,
                    });
                }
                self.deny(re, "the invite of this device no longer works");
            }
            Err(error) => {
                // The device keeps waiting, so the admin can try again.
                tracing::warn!("a device could not be approved: {error}");
                self.deny(re, "the device could not be approved, try again");
            }
        }
        Ok(())
    }

    async fn on_revoke(&mut self, re: MessageId, revoke: RevokeDevice) -> Result<(), PortError> {
        let waiting = {
            let Some(_held) = self.lock_writes().await? else {
                return Ok(());
            };
            // Also one that is signed out: it goes when somebody removes it.
            let record = self.state.identity.device_record(&revoke.device)?;
            let device = record.filter(|device| !device.revoked);
            // A person may remove their own device; anything else is for an admin.
            let owner = match device.as_ref().and_then(|device| device.person.clone()) {
                Some(person) => Owner::Person(person),
                None => Owner::Household,
            };
            // A household device may remove itself, and only itself, while an
            // admin's confirmation holds. Checked here, under the write lock.
            let own = self.household_device()?.filter(|own| *own == revoke.device);
            let confirmed_self = own.as_ref().is_some_and(|own| self.admin_confirmed(own));
            if !confirmed_self
                && let Decision::Deny { reason } =
                    self.decide("devices", Risk::Change, owner).await?
            {
                // A household device can ask an admin to confirm, so it is told
                // that. A denial would clear it without a code.
                if own.is_some() {
                    self.reply(re, &AdminConfirmationNeeded {});
                } else {
                    self.deny(re, &reason);
                }
                return Ok(());
            }
            if revoke.keeps_device {
                if device.is_none_or(|device| device.kind != DeviceKind::Personal) {
                    self.deny(re, "only a personal device stays in the list");
                    return Ok(());
                }
                self.state.identity.sign_out_device(&revoke.device)?;
                self.end_sign_in_of(&revoke.device);
                None
            } else if device.is_some() {
                self.state.identity.revoke_device(&revoke.device)?;
                self.end_sign_in_of(&revoke.device);
                // One that has not said hello yet may still have its request.
                self.state
                    .waiting_devices
                    .remove_of_device(&revoke.device)?;
                None
            } else {
                // The request stays, marked: a device that does not hear this now is
                // told when it comes back with its token.
                let live = self.state.waiting_devices.live_connection(&revoke.device);
                if self.state.waiting_devices.reject(&revoke.device)? {
                    Some(live)
                } else {
                    self.deny(re, "there is no such device");
                    return Ok(());
                }
            }
        };
        // The lock is released: now a device that waits is told.
        let was_registered = waiting.is_none();
        if let Some(Some(live)) = waiting {
            let _ = live.connection.send(Command::Refuse {
                request: revoke.device.clone(),
                reason: RefusedReason::NotApproved,
                re: live.ask_message,
            });
        }
        self.reply(re, &DeviceDone {});
        if was_registered {
            self.tell_voice_state_after_removal();
        }
        Ok(())
    }

    /// Whether an admin's confirmation holds on this connection for `own`, its own
    /// household device.
    fn admin_confirmed(&self, own: &DeviceId) -> bool {
        self.admin_confirmation
            .as_ref()
            .is_some_and(|confirmation| confirmation.holds(own, &*self.state.clock))
    }

    /// Take the write lock, then check that this connection's device is still
    /// active. `None` when it is not: the connection is closing and nothing is written.
    async fn lock_writes(&mut self) -> Result<Option<OwnedMutexGuard<()>>, PortError> {
        let guard = self.state.write_lock.clone().lock_owned().await;
        if !self.still_active()? {
            return Ok(None);
        }
        Ok(Some(guard))
    }

    /// [`Self::lock_writes`], then check the permission under the lock too. `None`
    /// when the device is gone or not allowed (`permission.denied` is answered then).
    async fn lock_allowed(
        &mut self,
        re: MessageId,
        area: &str,
        owner: Owner,
    ) -> Result<Option<OwnedMutexGuard<()>>, PortError> {
        let Some(guard) = self.lock_writes().await? else {
            return Ok(None);
        };
        if !self.allowed(re, area, Risk::Change, owner).await? {
            return Ok(None);
        }
        Ok(Some(guard))
    }

    async fn on_invite_create(
        &mut self,
        re: MessageId,
        create: CreateDeviceInvite,
    ) -> Result<(), PortError> {
        let Some(_held) = self.lock_allowed(re, "devices", Owner::Household).await? else {
            return Ok(());
        };
        let Some(person) = self
            .principal
            .as_ref()
            .and_then(|principal| principal.person.clone())
        else {
            self.deny(re, NOT_SIGNED_IN);
            return Ok(());
        };
        let code =
            self.state
                .device_invites
                .create(&person, create.max_devices, create.valid_until)?;
        self.reply(
            re,
            &DeviceInviteCreated {
                code,
                server_key_fingerprint: self.state.server_key_fingerprint.to_string(),
            },
        );
        Ok(())
    }

    async fn on_invite_withdraw(
        &mut self,
        re: MessageId,
        withdraw: WithdrawDeviceInvite,
    ) -> Result<(), PortError> {
        let Some(_held) = self.lock_allowed(re, "devices", Owner::Household).await? else {
            return Ok(());
        };
        if self.state.device_invites.withdraw(&withdraw.code)? {
            self.reply(re, &DeviceDone {});
        } else {
            self.deny(re, "there is no such invite, or it is withdrawn already");
        }
        Ok(())
    }

    // Sync

    async fn on_follow(&mut self, re: MessageId, follow: Follow) -> Result<(), PortError> {
        // The events are read under the write lock, after a recheck that the
        // device is active, so none stored after a revocation is read. They are
        // sent after the lock is released.
        let pages = {
            let Some(_held) = self.lock_writes().await? else {
                return Ok(());
            };
            let Some(sync) = self.sync.as_mut() else {
                self.deny(re, NOT_SIGNED_IN);
                return Ok(());
            };
            sync.on_follow(follow).await?
        };
        for page in pages {
            self.send(&page);
        }
        self.reply(re, &Followed {});
        Ok(())
    }

    async fn on_push(&mut self, re: MessageId, push: Push) -> Result<(), PortError> {
        // The write lock covers the recheck that the device is active, the
        // permission check and the append, so a revoke cannot land in between.
        // It is released before anything is sent or anyone is woken.
        let result = {
            let Some(_held) = self.lock_writes().await? else {
                return Ok(());
            };
            // Each change is allowed or refused by itself: one the person may not make
            // (any more) does not hold up the others, and leaves the device's outbox.
            let Some(principal) = &self.principal else {
                self.deny(re, NOT_SIGNED_IN);
                return Ok(());
            };
            let actor = self
                .state
                .identity
                .actor(&principal.device, principal.person.as_ref())?;
            // Setting changes go to the settings service, which holds their rights table,
            // the values and the audit log. Everything else goes straight into the log.
            let mut settings = Vec::new();
            let mut others = Vec::new();
            let mut not_allowed = Vec::new();
            let mut stored_earlier = Vec::new();
            for change in push.changes {
                if change.kind == SETTING_CHANGED {
                    settings.push(change);
                    continue;
                }
                // In another person's log only the items of a list they share are changed,
                // whatever the role. Whether they share it is checked where it is written.
                if let LogId::Person(owner) = &change.log
                    && actor.person.as_ref() != Some(owner)
                {
                    let person = actor.person.as_ref();
                    let Some(person) = person.filter(|_| is_item_change(&change.kind)) else {
                        not_allowed.push(change.change);
                        continue;
                    };
                    // Stored before, and the answer was lost: it stands, also when the
                    // share has ended since.
                    let stored = &self.state.shared_history;
                    match stored.stored_before_in(&change.log, person, &change.change)? {
                        Some(seq) => stored_earlier.push(Accepted {
                            change: change.change,
                            seq,
                        }),
                        None => others.push(change),
                    }
                    continue;
                }
                let action = Action {
                    area: area_of_kind(&change.kind).to_string(),
                    verb: Risk::Change,
                    owner: match &change.log {
                        LogId::Household => Owner::Household,
                        LogId::Person(person) => Owner::Person(person.clone()),
                    },
                };
                match self.state.permissions.check(&actor, &action).await {
                    Decision::Deny { .. } => not_allowed.push(change.change),
                    Decision::Allow => others.push(change),
                }
            }
            // For this tablet's own accent. Checked here, under the write lock.
            let admin_confirmed = self
                .household_device()?
                .is_some_and(|own| self.admin_confirmed(&own));
            let Some(sync) = self.sync.as_mut() else {
                self.deny(re, NOT_SIGNED_IN);
                return Ok(());
            };
            let mut result = sync.on_push(Push { changes: others }).await?;
            result.accepted.extend(stored_earlier);
            let mut writes = Vec::new();
            for change in settings {
                let refused = RefusedChange {
                    change: change.change.clone(),
                    current: serde_json::Value::Null,
                    version: Version(0),
                    reason: Some("not a setting change".to_string()),
                };
                match serde_json::from_value::<SettingChanged>(change.data) {
                    Ok(data) => writes.push(SettingWrite {
                        change: change.change,
                        owner: data.owner,
                        setting_key: data.setting_key,
                        value: data.value,
                        based_on: change.based_on,
                    }),
                    Err(_) => result.refused.push(refused),
                }
            }
            let outcome = self
                .state
                .settings
                .save_at_device(&actor, writes, admin_confirmed)
                .await?;
            for (change, seq) in outcome.applied {
                result.accepted.push(Accepted { change, seq });
            }
            for stale in outcome.refused {
                result.refused.push(RefusedChange {
                    change: stale.change,
                    current: stale.current.unwrap_or(serde_json::Value::Null),
                    version: stale.version,
                    reason: None,
                });
            }
            // What the actor may not make is refused, and the answer never holds the value
            // that stands. A change that was stored before, and whose answer was lost, is
            // accepted once more.
            not_allowed.extend(outcome.denied);
            for change in not_allowed {
                let person = actor.person.as_ref();
                if let Some(seq) = self.state.shared_history.stored_before(person, &change)? {
                    result.accepted.push(Accepted { change, seq });
                    continue;
                }
                result.refused.push(RefusedChange {
                    change,
                    current: serde_json::Value::Null,
                    version: Version(0),
                    reason: Some(NOT_ALLOWED.to_string()),
                });
            }
            // An unknown setting or a value of the wrong type says why.
            for invalid in outcome.invalid {
                result.refused.push(RefusedChange {
                    change: invalid.change,
                    current: serde_json::Value::Null,
                    version: Version(0),
                    reason: Some(invalid.reason),
                });
            }
            result
        };
        self.reply(re, &result);
        self.send_new_events().await?;
        self.state.connections.wake_others(self.connection);
        Ok(())
    }

    /// Send the events of the followed logs that this device has not got yet.
    async fn send_new_events(&mut self) -> Result<(), PortError> {
        // Read under the write lock after a recheck (see `on_follow`), sent after.
        let pages = {
            let Some(_held) = self.lock_writes().await? else {
                return Ok(());
            };
            let Some(sync) = self.sync.as_mut() else {
                return Ok(());
            };
            sync.new_events().await?
        };
        for page in pages {
            self.send(&page);
        }
        Ok(())
    }
}

/// The waiting token a household device registers with. A personal device has none.
fn household_token(register: &Register) -> Option<&String> {
    match register.kind {
        DeviceKind::Household => register.waiting_token.as_ref(),
        DeviceKind::Personal => None,
    }
}

/// The key of a browser when it is long enough to be used.
fn usable_browser_key(browser_key: Option<&str>) -> Option<&str> {
    browser_key.filter(|key| key.chars().count() >= SHORTEST_BROWSER_KEY)
}

/// The reason given to a connection that is not a registered device.
const NOT_SIGNED_IN: &str = "this device is not signed in";
