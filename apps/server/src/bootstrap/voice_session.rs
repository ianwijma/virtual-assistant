//! Starting a device's voice loop: the engines the server holds, the assistant that answers
//! through the conversation, and the check that says whether heard speech is for the assistant.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;

use heem_core::character::{TagLogContext, TagOffer, figure_tags_from_manifest};
use heem_core::notifications::Directory;
use heem_core::ports::clock::Clock;
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher};
use heem_core::ports::speech_to_text::{SpeechToText, SttSettings};
use heem_core::ports::text_to_speech::{TextToSpeech, Voice};
use heem_core::ports::wake_word::{WakeDetection, WakePhrase};
use heem_core::ports::{PortError, boxed};
use heem_core::settings::{
    CONTINUOUS_CONVERSATION, CONVERSATION_MODE, CONVERSATION_SILENCE_SECONDS, GUESTS_ALLOWED,
    INTERRUPTION_NUMBERS, LAST_PICKED_ASSISTANT_ID, PUSH_TO_TALK_ASSISTANT_ID, SPEECH_LANGUAGE,
    SPEECH_VOICE, SettingOwner, TURN_END_SILENCE_MS,
};
use heem_protocol::audio::AudioFrame;
use heem_protocol::character::TagEvent;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use heem_protocol::session::{Capabilities, CharacterView};
use heem_protocol::signin::{DeviceForm, DeviceKind};
use heem_protocol::speaker::{SpeakerGuest, SpeakerRecognised};
use heem_protocol::voice::{Closed, DeviceState, Speaker as LineSpeaker, VoiceState, VoiceText};
use heem_protocol::{Envelope, Message, MessageId};
use heem_voice::cloud::{DEFAULT_ELEVENLABS_MODEL, elevenlabs_model_expresses};
use heem_voice::stream::{
    AnnouncementEnd, AnswerOutcome, AnswerStart, InterruptionSettings, KeptSpeech, RequestWriter,
    SpeechGate, SpeechOrigin, SummonCheck, SummonVerdict, VoiceAssistant,
};
use heem_voice::wake::{WakeMatch, WakeSensitivity, best_match};
use rusqlite::OptionalExtension;

use super::lone_wake::{self, LoneWakeWait, WaitAction};
use super::notifications::TableDirectory;
use super::spoken_notifications::Announcing;
use crate::assistants::{Assistant, AssistantFigure, AssistantStore};
use crate::connection::{ConnectionId, Registry};
use crate::conversation::{Conversations, GUESTS_REFUSED_SENTENCE, SpokenEnding, TurnOrigin};
use crate::db::Database;
use crate::enrolment::speaker::{TurnSpeaker, TurnSpeakers, speaker_message};
use crate::enrolment::{DatabaseVoiceStore, Enrolment, VoiceStore, strictness_of};
use crate::identity::secrets::new_id;
use crate::identity::{Identity, form_of_device};
use crate::notifications::{CardReplyFor, SpokenNotice};
use crate::settings::SqliteSettingStore;
use crate::summoning::{
    ConversationMode, ConversationRules, DecisionScore, GuestPolicy, Speaker, Summoner,
    SummoningState,
};
use crate::tags::{attach, log_context};
use crate::voice::{
    CloudCompany, RequestScreens, VoiceParts, VoiceSession, VoiceSink, VoiceTimelines,
};

/// The language heard when the household has not set one. The same as the admin speech test.
const DEFAULT_SPEECH_LANGUAGE: &str = "en";

/// The voice used when neither the assistant nor the household names one.
const DEFAULT_SPEECH_VOICE: &str = "amy";

/// What is said on a device of one person when the voice that woke it is not theirs.
const VOICE_NOT_RECOGNISED_SENTENCE: &str = "Sorry, I don't recognise your voice.";

/// What is said there the first time: the voice may say it once more.
const SAY_IT_AGAIN_SENTENCE: &str = "Can you say that again?";

/// How far below the sensitivity a score is still written down as nearly the wake word.
const NEARLY_HEARD_MARGIN: f32 = 0.15;

/// Below this it is ordinary talk and never written down, however easily the device wakes.
const LOWEST_NEARLY_HEARD: f32 = 0.5;

/// How many of the compared words are written down at most.
const MOST_WORDS_LOGGED: usize = 6;

/// The same when no voice of that person is recorded: there is nothing to recognise.
const VOICE_NOT_RECORDED_SENTENCE: &str =
    "Sorry, I don't know your voice yet. Record it first, in Settings under Voice.";

/// Pause after which an early end of turn is reported. The same as the admin speech test.
const EARLY_END_MS: u32 = 300;

/// Pause after which the turn has ended, when neither the device nor the household sets one.
/// The same as the admin speech test.
const END_MS: u32 = 600;

/// The speech engines a voice loop runs on. The server hands them over once its speech
/// engines are built (`speech::spawn_speech_engine_reloads`).
#[derive(Clone)]
pub struct VoiceEngines {
    /// Hears the person.
    pub speech_to_text: Arc<dyn SpeechToText>,
    /// Speaks the answer.
    pub text_to_speech: Arc<dyn TextToSpeech>,
    /// Matches a voice to a voiceprint, for enrolment.
    pub speaker_matcher: Arc<dyn SpeakerMatcher>,
    /// Makes the gate that says whether someone is speaking, one for each voice loop.
    pub speech_gate: Arc<dyn Fn() -> Box<dyn SpeechGate> + Send + Sync>,
}

/// The engines the server holds, and how many times they have changed.
struct VoiceSlot {
    engines: Option<VoiceEngines>,
    revision: u64,
}

/// What the server needs to start a voice loop for a device, and the engines it runs on.
pub struct VoiceWiring {
    /// The voice slot: the engines and the count of its changes (new engines or
    /// cleared), under one lock so they never disagree. A session started at an older
    /// count is stale.
    slot: Mutex<VoiceSlot>,
    database: Database,
    clock: Arc<dyn Clock>,
    /// Says what a recognised person may do.
    identity: Identity,
    assistants: Arc<AssistantStore>,
    conversations: Arc<Conversations>,
    summoner: Arc<Mutex<Summoner>>,
    voice_store: Arc<DatabaseVoiceStore>,
    /// Who spoke the current turn of each household device.
    turn_speakers: Arc<TurnSpeakers>,
    wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
    settings: SqliteSettingStore,
    /// The running session of each device and the connection it belongs to, so a closed
    /// connection can end it, and only its own.
    sessions: Mutex<HashMap<DeviceId, (ConnectionId, Arc<SessionLink>)>>,
    /// Who knows the cards shown in the requests, for their timelines.
    request_screens: OnceLock<Arc<dyn RequestScreens>>,
    /// Writes down the requests in the cloud, when the household chose that.
    request_writer: OnceLock<Arc<dyn RequestWriter>>,
    /// Counts the ticks, so the settings are not read at each of them.
    ticks: AtomicU64,
}

/// The settings of a device that listens on are read every second: the ticks are 50 ms.
const RULES_READ_EVERY_TICKS: u64 = 20;

impl VoiceWiring {
    /// Where the cards of a request come from. Set once; a second call changes
    /// nothing.
    pub fn set_request_screens(&self, screens: Arc<dyn RequestScreens>) {
        let _ = self.request_screens.set(screens);
    }

    /// Wiring with no engines: no voice loop starts until [`Self::set_engines`].
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        database: Database,
        clock: Arc<dyn Clock>,
        identity: Identity,
        assistants: Arc<AssistantStore>,
        conversations: Arc<Conversations>,
        summoner: Arc<Mutex<Summoner>>,
        voice_store: Arc<DatabaseVoiceStore>,
        turn_speakers: Arc<TurnSpeakers>,
        wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
    ) -> Self {
        Self {
            slot: Mutex::new(VoiceSlot {
                engines: None,
                revision: 0,
            }),
            settings: SqliteSettingStore::new(database.clone()),
            database,
            clock,
            identity,
            assistants,
            conversations,
            summoner,
            voice_store,
            turn_speakers,
            wake_sensitivity,
            sessions: Mutex::new(HashMap::new()),
            request_screens: OnceLock::new(),
            request_writer: OnceLock::new(),
            ticks: AtomicU64::new(0),
        }
    }

    /// Have the requests written down by the company the household chooses. Set once.
    pub fn set_request_writer(&self, writer: Arc<dyn RequestWriter>) {
        let _ = self.request_writer.set(writer);
    }

    /// The device's connection closed, after its voice session was closed: the summoner
    /// has the device Idle, and nothing the session still does may change that.
    // wired by the connection in the next pull request
    #[cfg_attr(not(test), allow(dead_code))]
    ///
    /// Only the connection that owns the device's session ends it: the late end of an
    /// older connection of the same device never touches a newer one.
    pub fn connection_closed(&self, device: &DeviceId, connection: ConnectionId) {
        let link = {
            let mut sessions = self.sessions.lock().unwrap();
            match sessions.get(device) {
                Some((owner, _)) if *owner == connection => {
                    sessions.remove(device).map(|(_, link)| link)
                }
                _ => None,
            }
        };
        if let Some(link) = link {
            link.close();
            self.forget_connection(device);
        }
    }

    /// The summoner has the device Idle after its connection went. A call closed with it,
    /// and so did what the assistant remembers of it.
    fn forget_connection(&self, device: &DeviceId) {
        let still_open = {
            let mut summoner = self.summoner.lock().unwrap();
            summoner.on_connection_closed(device);
            summoner.conversation_open(device)
        };
        if !still_open {
            self.conversations.voice_conversation_closed(device);
        }
    }

    /// Time passes: conversations that were silent for long close, and each device whose
    /// conversation closed is told with `voice.closed`. What was said in it is not
    /// remembered after that.
    pub fn tick_conversations(&self, connections: &Registry) {
        if self
            .ticks
            .fetch_add(1, Ordering::Relaxed)
            .is_multiple_of(RULES_READ_EVERY_TICKS)
        {
            self.stop_listening_on_where_turned_off();
        }
        let (closed, timed_out) = {
            let mut summoner = self.summoner.lock().unwrap();
            summoner.tick();
            (summoner.take_closed(), summoner.take_timed_out())
        };
        for device in timed_out {
            if let Some(link) = self.current_link(&device) {
                link.take_mute_of_summoner();
                link.state_sink.refresh();
            }
        }
        for device in closed {
            // The mute went with the conversation: the device hears the wake word again.
            if let Some(link) = self.current_link(&device) {
                link.take_mute_of_summoner();
            }
            if !self.conversations.voice_conversation_closed(&device) {
                self.tell_closed(&device, connections);
            } else if let Some(link) = self.current_link(&device) {
                // The conversation goes on by typing: only the listening is over.
                link.state_sink.refresh();
            }
        }
        for device in self.conversations.take_stopped_typing() {
            // While it is also spoken to, its close comes with the voice's.
            let spoken_to = {
                let summoner = self.summoner.lock().unwrap();
                summoner.conversation_open(&device)
                    || summoner.state(&device) != SummoningState::Idle
            };
            if !spoken_to {
                self.tell_closed(&device, connections);
            }
        }
    }

    /// A device that listens on now stops when that was turned off, or when the voice of
    /// its owner was removed.
    fn stop_listening_on_where_turned_off(&self) {
        let links: Vec<Arc<SessionLink>> = {
            let sessions = self.sessions.lock().unwrap();
            sessions.values().map(|(_, link)| link.clone()).collect()
        };
        for link in links {
            let listens_on = {
                let summoner = self.summoner.lock().unwrap();
                summoner.state(&link.device) == SummoningState::FollowUp
                    && summoner.listens_on(&link.device)
            };
            if listens_on {
                link.read_conversation_rules();
            }
        }
    }

    /// Send `voice.closed`: in order with the voice loop's messages when there is one.
    fn tell_closed(&self, device: &DeviceId, connections: &Registry) {
        if let Some(link) = self.current_link(device) {
            link.state_sink.tell_conversation_closed();
        } else if let Ok(envelope) = Envelope::new(MessageId(0), &Closed {}) {
            connections.send_to_device(device, envelope);
        }
    }

    /// The running session of the device, whichever connection owns it.
    fn current_link(&self, device: &DeviceId) -> Option<Arc<SessionLink>> {
        let sessions = self.sessions.lock().unwrap();
        sessions.get(device).map(|(_, link)| link.clone())
    }

    /// Give the server its speech engines. They are kept in memory only.
    /// Returns the slot's new revision.
    pub fn set_engines(&self, engines: VoiceEngines) -> u64 {
        let mut slot = self.slot.lock().unwrap();
        slot.engines = Some(engines);
        slot.revision += 1;
        slot.revision
    }

    /// Take the engines away: a provider was cleared or a side is missing, so a new
    /// voice session must not start on a stale pair. Loops already running keep theirs
    /// until the connection recycles them (see [`Self::stale_and_idle`]).
    pub fn clear_engines(&self) -> u64 {
        let mut slot = self.slot.lock().unwrap();
        slot.engines = None;
        slot.revision += 1;
        slot.revision
    }

    /// Take the engines away only when the slot is still at `expected`, in one critical
    /// section: no install can land between the check and the clear. Returns the new
    /// revision, or `None` when the slot had changed and was left alone.
    pub fn clear_if_revision(&self, expected: u64) -> Option<u64> {
        let mut slot = self.slot.lock().unwrap();
        if slot.revision != expected {
            return None;
        }
        slot.engines = None;
        slot.revision += 1;
        Some(slot.revision)
    }

    /// How many times the voice slot has changed. A connection notes it before it starts
    /// a session; a later change makes that session stale.
    pub fn slot_changes(&self) -> u64 {
        self.slot.lock().unwrap().revision
    }

    /// Whether a session started at `started_at` (a [`Self::slot_changes`] count) runs on
    /// engines the slot no longer holds, and the device is between requests. Only then
    /// may it be closed: a request is never cut off.
    pub fn stale_and_idle(&self, device: &DeviceId, started_at: u64) -> bool {
        let settings_changed = || {
            self.current_link(device)
                .is_some_and(|link| link.turn_taking_changed.load(Ordering::SeqCst))
        };
        (self.slot_changes() != started_at || settings_changed())
            && self.summoner.lock().unwrap().state(device) == SummoningState::Idle
    }

    /// Compare the turn-taking numbers each running session started with to the settings
    /// as they are now. A session with other numbers counts as stale: it is replaced once
    /// its device is idle.
    pub fn follow_turn_taking_settings(&self) {
        let links: Vec<Arc<SessionLink>> = {
            let sessions = self.sessions.lock().unwrap();
            sessions.values().map(|(_, link)| link.clone()).collect()
        };
        for link in links {
            let now = TurnTaking::of(&self.settings, &link.device);
            let changed = link
                .turn_taking
                .get()
                .is_some_and(|started_with| *started_with != now);
            link.turn_taking_changed.store(changed, Ordering::SeqCst);
        }
    }

    /// Enrolment over the voice store and the matcher. `None` when there are no engines.
    pub fn enrolment(&self) -> Option<Enrolment> {
        let engines = self.slot.lock().unwrap().engines.clone()?;
        Some(Enrolment::new(
            self.voice_store.clone(),
            engines.speaker_matcher,
        ))
    }

    /// Start the voice loop of one device with one assistant. `None` when there are no
    /// engines or the assistant is gone.
    // wired by the connection in the next pull request
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn start_session(
        &self,
        connection: ConnectionId,
        origin: TurnOrigin,
        assistant: AssistantId,
        sink: Arc<dyn VoiceSink>,
    ) -> Option<VoiceSession> {
        let engines = self.slot.lock().unwrap().engines.clone()?;
        let record = match self.assistants.get(&assistant) {
            Ok(Some(record)) => record,
            Ok(None) => return None,
            Err(error) => {
                tracing::warn!(%error, "cannot read the assistant for a voice loop");
                return None;
            }
        };
        let device = origin.actor.device.clone();
        let person = origin.actor.person.clone();
        let policy = GuestPolicy {
            guest_assistant: record.serves_guests,
            guests_allowed_on_device: self.guests_allowed(&SettingOwner::Device(device.clone())),
            guests_allowed_in_household: self.guests_allowed(&SettingOwner::Household),
        };
        let state_sink = Arc::new(DeviceStateSink::new(
            device.clone(),
            sink,
            self.summoner.clone(),
        ));
        let offer = tag_offer_for(record.figure.as_ref(), &origin.capabilities, true);
        let summon_check = SummonerCheck::new(
            device.clone(),
            assistant.clone(),
            self.assistants.clone(),
            self.database.clone(),
            self.summoner.clone(),
            self.wake_sensitivity.clone(),
            SpeakerOfRequest {
                owner: person.clone(),
                policy,
            },
            state_sink.clone(),
        );
        let summon_check = match self.enrolment() {
            Some(enrolment) => summon_check.with_household_speakers(HouseholdSpeakers {
                enrolment,
                turns: self.turn_speakers.clone(),
                connection,
                database: self.database.clone(),
            }),
            None => summon_check,
        };
        let link = summon_check.link();
        let muted = link.muted_flag();
        // A session that is still registered belongs to an older connection of the device.
        let earlier = self
            .sessions
            .lock()
            .unwrap()
            .insert(device.clone(), (connection, link.clone()));
        if let Some((_, earlier)) = earlier {
            // The old connection's own end and its turn's finish now do nothing, so the
            // summoner is reset here, as for a closed connection.
            earlier.close();
            self.forget_connection(&device);
        }
        link.read_conversation_rules();
        let turn_taking = TurnTaking::of(&self.settings, &device);
        let _ = link.turn_taking.set(turn_taking);
        let voice_assistant = Arc::new(ConversationVoiceAssistant::new(
            self.conversations.clone(),
            self.identity.clone(),
            origin,
            assistant.clone(),
            self.summoner.clone(),
            policy,
            state_sink.clone(),
            self.assistants.clone(),
            self.database.clone(),
            link,
        ));
        let parts = VoiceParts {
            stt: engines.speech_to_text,
            tts: engines.text_to_speech,
            stt_settings: SttSettings {
                language: self.household_text(SPEECH_LANGUAGE, DEFAULT_SPEECH_LANGUAGE),
                early_end_ms: EARLY_END_MS,
                end_ms: turn_taking.end_ms,
            },
            assistant: voice_assistant,
            summon_check: Arc::new(summon_check),
            gate: (engines.speech_gate)(),
            clock: self.clock.clone(),
            interruption: turn_taking.interruption,
            request_writer: self.request_writer.get().cloned(),
            timelines: {
                let timelines = VoiceTimelines::new(self.database.clone(), self.clock.clone())
                    .with_origin(device, person)
                    .with_details(self.conversations.clone());
                match self.request_screens.get() {
                    Some(screens) => timelines.with_screens(screens.clone()),
                    None => timelines,
                }
            },
        };
        let context = log_context(&record);
        // The tags send their messages through the state sink, which hears `listen` and
        // turns the loop's `Listening` into the summoner's state.
        let (parts, tagged_sink) = attach(parts, state_sink.clone(), offer, context);
        state_sink.set_upper(tagged_sink.clone());
        let session = VoiceSession::start(parts, tagged_sink);
        Some(session.with_muted(muted))
    }

    /// Start a call on the device: it listens at once and the next speech is the request,
    /// with no wake word, and the device is told. `person` is the person of a personal
    /// device, who then speaks the whole call; a household device identifies the voice as
    /// after a wake word. During an answer the call listens once that is done. `false` when
    /// the device has no voice session.
    pub fn start_call(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
        assistant: AssistantId,
        person: Option<PersonId>,
    ) -> bool {
        let Some(link) = self.link_of(device, connection) else {
            return false;
        };
        link.start_call(assistant, person);
        true
    }

    /// The silence that ends a person's turn on the device, in milliseconds.
    pub fn turn_end_ms(&self, device: &DeviceId) -> u32 {
        turn_end_silence_of(&self.settings, device)
    }

    /// Mute or unmute the device's conversation, and tell the device. `false` when the
    /// connection has no voice session.
    pub fn set_muted(&self, device: &DeviceId, connection: ConnectionId, muted: bool) -> bool {
        let Some(link) = self.link_of(device, connection) else {
            return false;
        };
        link.set_muted(muted);
        true
    }

    /// The device says again what it can do, such as when it no longer shows the
    /// character. Its next spoken answer follows it. Nothing without a voice session: a
    /// new one starts with what the connection knows.
    pub fn set_capabilities(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
        capabilities: &Capabilities,
    ) {
        if let Some(link) = self.link_of(device, connection) {
            *link.changed_capabilities.lock().unwrap() = Some(capabilities.clone());
        }
    }

    /// End the device's call, or its other conversation: it closes, mute is cleared, speech
    /// stops and the device is sent `voice.closed`, as the answer to `call_start` when a
    /// call ends. A typed conversation ends too. `false` when the connection has no voice
    /// session, so nothing could be sent.
    pub fn end_call(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
        call_start: Option<MessageId>,
    ) -> bool {
        let newer_owner = self
            .sessions
            .lock()
            .unwrap()
            .get(device)
            .is_some_and(|(owner, _)| *owner != connection);
        if newer_owner {
            // The late End of an older connection: the conversation is not its own.
            return false;
        }
        self.summoner.lock().unwrap().on_end_pressed(device);
        self.conversations.ended_on_device(device);
        let Some(link) = self.link_of(device, connection) else {
            return false;
        };
        link.end_call(call_start);
        // The closed link is no longer the device's session: further call controls find
        // none. A newer session's entry stays.
        let mut sessions = self.sessions.lock().unwrap();
        if matches!(sessions.get(device), Some((owner, current))
            if *owner == connection && Arc::ptr_eq(current, &link))
        {
            sessions.remove(device);
        }
        true
    }

    /// A report that the recognised person is the wrong one was accepted: the device is
    /// told that a guest speaks from here on. Gives the request whose answer still runs
    /// with that person's permissions, for the caller to withdraw from the voice loop.
    pub fn wrong_match_accepted(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
    ) -> Option<String> {
        let link = self.link_of(device, connection)?;
        // Before anything else: the loop may be about to send the sound of it.
        let withdrawn = link.take_matched_answer();
        link.withdrawn_answer.lock().unwrap().clone_from(&withdrawn);
        link.state_sink.send_message(&SpeakerGuest {});
        withdrawn
    }

    /// The person recognised in the open conversation of a household device, whose chip
    /// the device shows. `None` once the match is reported or the conversation closed.
    pub fn recognised_person(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
    ) -> Option<PersonId> {
        let mut summoner = self.summoner.lock().unwrap();
        // A conversation that is due to close does not count as open.
        summoner.tick();
        let serial = summoner.open_conversation_serial(device)?;
        self.turn_speakers.person(device, connection, serial)
    }

    /// Whether the device may be sent what belongs to this person now: always on a
    /// personal device, and on a household device only while it shows the person's chip.
    /// A device that is gone or cannot be read may not.
    pub fn may_show_person(&self, device: &DeviceId, person: &PersonId) -> bool {
        match self.identity.device_record(device) {
            Ok(Some(record)) if record.kind != DeviceKind::Household => true,
            Ok(Some(_)) => {
                let owner = self
                    .sessions
                    .lock()
                    .unwrap()
                    .get(device)
                    .map(|(connection, _)| *connection);
                owner.and_then(|connection| self.recognised_person(device, connection))
                    == Some(person.clone())
            }
            Ok(None) => false,
            Err(error) => {
                tracing::warn!(%error, "cannot read whose a device is");
                false
            }
        }
    }

    /// A card of the device's open conversation was pressed, or its answer is still
    /// worked on.
    pub fn card_in_use(&self, device: &DeviceId) {
        self.summoner.lock().unwrap().on_card_in_use(device);
    }

    /// Whether a notification can be spoken on the device: the server has its engines, and
    /// the device has a voice loop or one may be started for it.
    pub fn can_announce(&self, device: &DeviceId, may_start: bool) -> bool {
        let has_engines = self.slot.lock().unwrap().engines.is_some();
        has_engines && (may_start || self.sessions.lock().unwrap().contains_key(device))
    }

    /// Whether the reply to a card's button can be spoken on the device it was pressed on.
    /// `has_speaker` is what the device says now.
    pub fn can_say_card_reply(&self, device: &DeviceId, has_speaker: bool) -> bool {
        // A phone or a tablet plays speech only while its voice service runs, which streams
        // its microphone: then it has a voice loop. A desktop's app plays it at any time.
        let is_desktop = matches!(
            form_of_device(&self.database, device),
            Ok(Some(DeviceForm::Desktop))
        );
        has_speaker && self.can_announce(device, is_desktop)
    }

    /// Whose the reply to a card is that is pressed on the device now. `recognised` is the
    /// person a household device recognised, when the card is theirs.
    pub fn card_reply_for(
        &self,
        device: &DeviceId,
        is_household: bool,
        recognised: Option<PersonId>,
    ) -> CardReplyFor {
        let summoner = self.summoner.lock().unwrap();
        CardReplyFor {
            ends_before: summoner.ends_pressed(device),
            conversation_serial: summoner
                .open_conversation_serial(device)
                .filter(|_| is_household),
            recognised,
        }
    }

    /// Whether the device is in no turn, call or open conversation.
    pub fn is_free(&self, device: &DeviceId) -> bool {
        is_free(&mut self.summoner.lock().unwrap(), device)
    }

    /// Hand the device's voice session a notification to say next. `false` when the
    /// connection has no voice session: the notification is dropped, and so not spoken.
    pub fn hand_announcement(
        &self,
        device: &DeviceId,
        connection: ConnectionId,
        notice: SpokenNotice,
    ) -> bool {
        let Some(link) = self.link_of(device, connection) else {
            return false;
        };
        link.announcing.hand_over(notice);
        true
    }

    /// Where the device is now, for a turn that is stopped before it could say so.
    pub fn state_message(&self, device: &DeviceId) -> VoiceState {
        let summoner = self.summoner.lock().unwrap();
        VoiceState {
            state: shown_state(summoner.state(device)),
            muted: summoner.muted(device),
            notification_arrived: false,
        }
    }

    /// The session of the device, when `connection` is the one that owns it: a late
    /// control from an older connection never touches a newer one's call.
    fn link_of(&self, device: &DeviceId, connection: ConnectionId) -> Option<Arc<SessionLink>> {
        let sessions = self.sessions.lock().unwrap();
        match sessions.get(device) {
            Some((owner, link)) if *owner == connection => Some(link.clone()),
            _ => None,
        }
    }

    /// Guests are allowed for this owner (the household or a device), unless its
    /// setting says no.
    fn guests_allowed(&self, owner: &SettingOwner) -> bool {
        guests_allowed_by(&self.settings, owner)
    }

    /// A text setting of the household, or `fallback` when it is not set.
    fn household_text(&self, setting_key: &str, fallback: &str) -> String {
        household_text(&self.settings, setting_key, fallback)
    }
}

/// Whether the device is in no turn, call or open conversation.
fn is_free(summoner: &mut Summoner, device: &DeviceId) -> bool {
    // A conversation that is due to close does not count as open.
    summoner.tick();
    summoner.state(device) == SummoningState::Idle
        && !summoner.in_call(device)
        && !summoner.conversation_open(device)
}

/// Whether nobody is answered on the device now: it is idle, or it listens for the next
/// request of its open conversation or its call.
fn waits_for_person(summoner: &mut Summoner, device: &DeviceId) -> bool {
    summoner.tick();
    match summoner.state(device) {
        SummoningState::Idle | SummoningState::FollowUp => true,
        SummoningState::Listening => summoner.in_call(device),
        _ => false,
    }
}

/// Guests are allowed for this owner (the household or a device), unless its setting says
/// no. A setting that is not set or cannot be read counts as yes.
pub(crate) fn guests_allowed_by(settings: &SqliteSettingStore, owner: &SettingOwner) -> bool {
    match settings.value(owner, GUESTS_ALLOWED) {
        Ok(Some(value)) => value.as_bool().unwrap_or(true),
        Ok(None) => true,
        Err(error) => {
            tracing::warn!(%error, "cannot read the guest setting");
            true
        }
    }
}

/// The device's own value of a setting, else the household's. One that cannot be read counts
/// as not set.
fn device_or_household(
    settings: &SqliteSettingStore,
    device: &DeviceId,
    setting_key: &str,
) -> Option<serde_json::Value> {
    [
        SettingOwner::Device(device.clone()),
        SettingOwner::Household,
    ]
    .iter()
    .find_map(|owner| {
        settings.value(owner, setting_key).unwrap_or_else(|error| {
            tracing::warn!(%error, setting_key, "cannot read a speech setting");
            None
        })
    })
}

/// The numbers of taking turns on one device, as the settings say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TurnTaking {
    /// The silence that ends a person's turn, in milliseconds.
    end_ms: u32,
    /// When speech over the answer interrupts it.
    interruption: InterruptionSettings,
}

impl TurnTaking {
    fn of(settings: &SqliteSettingStore, device: &DeviceId) -> Self {
        Self {
            end_ms: turn_end_silence_of(settings, device),
            interruption: interruption_of(settings, device),
        }
    }
}

/// The silence that ends a person's turn on the device, in milliseconds.
fn turn_end_silence_of(settings: &SqliteSettingStore, device: &DeviceId) -> u32 {
    device_or_household(settings, device, TURN_END_SILENCE_MS)
        .and_then(|value| u32::try_from(value.as_u64()?).ok())
        .unwrap_or(END_MS)
}

/// When speech over the answer interrupts it on the device. A number that is not set keeps
/// its default.
fn interruption_of(settings: &SqliteSettingStore, device: &DeviceId) -> InterruptionSettings {
    let numbers = device_or_household(settings, device, INTERRUPTION_NUMBERS).unwrap_or_default();
    let number = |field: &str, default: u32| {
        numbers[field]
            .as_u64()
            .and_then(|number| u32::try_from(number).ok())
            .unwrap_or(default)
    };
    let default = InterruptionSettings::default();
    InterruptionSettings {
        interrupt_speech_ms: number("interruption_pause_after_ms", default.interrupt_speech_ms),
        speech_gap_ms: number("interruption_silence_reset_ms", default.speech_gap_ms),
        false_interruption_silence_ms: number(
            "interruption_resume_after_ms",
            default.false_interruption_silence_ms,
        ),
    }
}

/// How a conversation goes on and ends on the device, as the settings say now: the device's
/// own value, else the household's, else the default. One that cannot be read counts as not
/// set. A device of one person listens on only when that person turned it on there or asks
/// for it, never because the household does, and only when their voice can be told from others:
/// `owner_voice_known` says so, and is `None` on a household device. A person's own computer
/// listens on unless they turned that off, also after the push-to-talk key.
fn conversation_rules_of(
    settings: &SqliteSettingStore,
    device: &DeviceId,
    owner_voice_known: Option<bool>,
    is_own_computer: bool,
) -> ConversationRules {
    let stored_at = |owner: SettingOwner, setting_key: &str| {
        settings.value(&owner, setting_key).unwrap_or_else(|error| {
            tracing::warn!(%error, setting_key, "cannot read a conversation setting");
            None
        })
    };
    let at_device =
        |setting_key: &str| stored_at(SettingOwner::Device(device.clone()), setting_key);
    let at_household = |setting_key: &str| stored_at(SettingOwner::Household, setting_key);
    let mode = match owner_voice_known {
        None => at_device(CONVERSATION_MODE).or_else(|| at_household(CONVERSATION_MODE)),
        Some(true) => at_device(CONVERSATION_MODE),
        Some(false) => None,
    };
    let default = ConversationRules::default();
    ConversationRules {
        mode: match mode {
            Some(mode) if mode == CONTINUOUS_CONVERSATION => ConversationMode::Continuous,
            Some(_) => ConversationMode::AssistantDecides,
            None if is_own_computer => ConversationMode::Continuous,
            None => default.mode,
        },
        silence_ms: at_device(CONVERSATION_SILENCE_SECONDS)
            .or_else(|| at_household(CONVERSATION_SILENCE_SECONDS))
            .and_then(|seconds| seconds.as_u64())
            .map_or(default.silence_ms, |seconds| seconds.saturating_mul(1000)),
        may_listen_on: owner_voice_known.unwrap_or(true),
        is_own_computer,
    }
}

/// The guest switches of this request, read now: the device's and the household's, and
/// the serves-guests switch of the assistant the turn is with. An assistant that cannot be
/// read keeps the value of `fallback`.
fn current_guest_policy(
    settings: &SqliteSettingStore,
    assistants: &AssistantStore,
    assistant: &AssistantId,
    device: &DeviceId,
    fallback: GuestPolicy,
) -> GuestPolicy {
    let guest_assistant = match assistants.get(assistant) {
        Ok(Some(record)) => record.serves_guests,
        Ok(None) => fallback.guest_assistant,
        Err(error) => {
            tracing::warn!(%error, "cannot read the assistant of the turn");
            fallback.guest_assistant
        }
    };
    GuestPolicy {
        guest_assistant,
        guests_allowed_on_device: guests_allowed_by(
            settings,
            &SettingOwner::Device(device.clone()),
        ),
        guests_allowed_in_household: guests_allowed_by(settings, &SettingOwner::Household),
    }
}

/// The assistant's voice, else the household's, else the default.
fn voice_for(
    settings: &SqliteSettingStore,
    assistants: &AssistantStore,
    assistant: &Assistant,
) -> Voice {
    let id = assistant
        .voice_id
        .clone()
        .unwrap_or_else(|| household_text(settings, SPEECH_VOICE, DEFAULT_SPEECH_VOICE));
    let elevenlabs = assistants
        .elevenlabs_settings(&assistant.id)
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read how the voice of an assistant speaks");
            None
        });
    Voice {
        id,
        language: assistant.language.clone(),
        elevenlabs,
    }
}

/// Whether a voice can laugh, whisper and so on.
fn voice_expresses(voice: &Voice) -> bool {
    let model_name = voice
        .elevenlabs
        .as_ref()
        .map_or(DEFAULT_ELEVENLABS_MODEL, |settings| &settings.model_name);
    matches!(
        CloudCompany::of_voice(&voice.id),
        Some((CloudCompany::ElevenLabs, _))
    ) && elevenlabs_model_expresses(model_name)
}

/// A text setting of the household, or `fallback` when it is not set.
fn household_text(settings: &SqliteSettingStore, setting_key: &str, fallback: &str) -> String {
    match settings.value(&SettingOwner::Household, setting_key) {
        Ok(Some(value)) => value
            .as_str()
            .map_or_else(|| fallback.to_string(), str::to_string),
        Ok(None) => fallback.to_string(),
        Err(error) => {
            tracing::warn!(%error, setting_key, "cannot read a speech setting");
            fallback.to_string()
        }
    }
}

// How long a device listens after a wake word with nothing after it, when the assistant
// has no row in `assistant_listening_windows` (decisions 1431 and 1433).
const LISTEN_AFTER_WAKE_DEFAULT: Duration = Duration::from_secs(8);

/// How long the assistant listens after a wake word with nothing after it: its row in
/// `assistant_listening_windows`, or 8 seconds when it has none or the row cannot be read.
pub(crate) fn listen_after_wake_of(database: &Database, assistant: &AssistantId) -> Duration {
    let stored = database.with(|connection| {
        connection
            .query_row(
                "SELECT listen_after_wake_ms FROM assistant_listening_windows
                 WHERE assistant_id = ?1",
                [&assistant.0],
                |row| row.get::<_, i64>(0),
            )
            .optional()
    });
    match stored {
        Ok(Some(milliseconds)) if milliseconds > 0 => Duration::from_millis(milliseconds as u64),
        Ok(_) => LISTEN_AFTER_WAKE_DEFAULT,
        Err(error) => {
            tracing::warn!(%error, "cannot read the listening window of an assistant");
            LISTEN_AFTER_WAKE_DEFAULT
        }
    }
}

// The `figure.toml` of the figures that ship with the project. The design keeps figure
// packages on the server with their assistant (voice/character-control.md, "Where it is
// kept"); imported figures come after the first release. Until stored packages are read,
// only the manifests of the shipped figures are known.
const FIGURE_MANIFESTS: [(&str, &str); 3] = [
    (
        "axolotl",
        include_str!("../../../../figures/axolotl/figure.toml"),
    ),
    ("bee", include_str!("../../../../figures/bee/figure.toml")),
    (
        "butterfly",
        include_str!("../../../../figures/butterfly/figure.toml"),
    ),
];

/// The tags an assistant may write: the system tags, and the tags of its stored figure.
/// An assistant with no figure, or a figure whose manifest is not known, gets the system
/// tags only.
///
/// The figure's tags are offered only where the device shows a live character: a still
/// picture cannot act. No part counts as hidden: a call that is folded to the face still
/// plays every tag, and the prompt stays the same.
///
/// `device_speaks` offers `pause`: always for a spoken answer.
pub(crate) fn tag_offer_for(
    figure: Option<&AssistantFigure>,
    capabilities: &Capabilities,
    device_speaks: bool,
) -> TagOffer {
    let tags = figure
        .filter(|_| capabilities.character == Some(CharacterView::Live))
        .and_then(|figure| {
            FIGURE_MANIFESTS
                .iter()
                .find(|(figure_id, _)| *figure_id == figure.figure_id)
        })
        .and_then(
            |(figure_id, manifest)| match figure_tags_from_manifest(manifest, &[]) {
                Ok(tags) => Some(tags),
                Err(error) => {
                    tracing::warn!(%error, figure_id, "cannot read the tags of a figure");
                    None
                }
            },
        );
    TagOffer::new(device_speaks, tags)
}

/// Answers the voice loop through the conversation, and tells the summoner how the
/// answer ended.
struct ConversationVoiceAssistant {
    conversations: Arc<Conversations>,
    /// Says what the recognised person may do, read for each answer.
    identity: Identity,
    /// The device and, on a personal one, its person. A recognised speaker acts instead.
    origin: TurnOrigin,
    assistant: AssistantId,
    summoner: Arc<Mutex<Summoner>>,
    /// The switches that decide whether an unrecognised voice may carry on as a guest.
    policy: GuestPolicy,
    /// Hears whether the answer asked to keep listening.
    state_sink: Arc<DeviceStateSink>,
    /// The spoken turn that waits to be finished.
    pending: Mutex<Option<SpokenEnding>>,
    /// The request that was dropped before its answer could start.
    unanswered_request: Mutex<Option<String>>,
    /// The model was told in this turn what a notification said.
    told_of_notification: AtomicBool,
    /// Where the answering assistant's voice and figure are read, for each answer.
    assistants: Arc<AssistantStore>,
    /// Holds the household's speech settings, the voice of an assistant with none of its own.
    settings: SqliteSettingStore,
    /// What the session shares with its check: the listen timer and the closed flag.
    link: Arc<SessionLink>,
}

impl ConversationVoiceAssistant {
    #[allow(clippy::too_many_arguments)]
    fn new(
        conversations: Arc<Conversations>,
        identity: Identity,
        origin: TurnOrigin,
        assistant: AssistantId,
        summoner: Arc<Mutex<Summoner>>,
        policy: GuestPolicy,
        state_sink: Arc<DeviceStateSink>,
        assistants: Arc<AssistantStore>,
        database: Database,
        link: Arc<SessionLink>,
    ) -> Self {
        Self {
            conversations,
            identity,
            origin,
            assistant,
            summoner,
            policy,
            state_sink,
            pending: Mutex::new(None),
            unanswered_request: Mutex::new(None),
            told_of_notification: AtomicBool::new(false),
            assistants,
            settings: SqliteSettingStore::new(database),
            link,
        }
    }

    /// Who the answer acts for: the person the summoner knows, with their role as it is
    /// now, and otherwise the device's own origin (a guest on a household device). A
    /// person who is gone, or cannot be read, gets no answer.
    fn origin_of(&self, speaker: Option<&Speaker>) -> Result<TurnOrigin, PortError> {
        let person = match speaker {
            Some(Speaker::Person(person)) => Some(person),
            // Also on a device of one person: a voice that is not theirs has nothing of them.
            Some(Speaker::Guest) => None,
            None => {
                return Ok(TurnOrigin {
                    actor: self.origin.actor.clone(),
                    capabilities: self.capabilities(),
                    speaker_is_known: true,
                });
            }
        };
        let actor = self.identity.actor(&self.origin.actor.device, person)?;
        if person.is_some() && actor.person.is_none() {
            return Err(PortError::refused("the recognised person is gone"));
        }
        // On somebody's own device the owner counts. On one of the household, a later turn
        // keeps the first speaker's permissions, though another voice may have spoken it.
        // A visitor on somebody's own device is not the owner: "my phone" is not theirs.
        let speaker_is_known = (self.origin.actor.person.is_some() && person.is_some())
            || self
                .summoner
                .lock()
                .unwrap()
                .speaker_heard(&self.origin.actor.device);
        Ok(TurnOrigin {
            actor,
            capabilities: self.capabilities(),
            speaker_is_known,
        })
    }

    /// What the device can do now: it may have said so again since the session started.
    fn capabilities(&self) -> Capabilities {
        let changed = self.link.changed_capabilities.lock().unwrap().clone();
        changed.unwrap_or_else(|| self.origin.capabilities.clone())
    }

    /// The answer could not start: the turn is over and the device is told.
    fn answer_failed(&self) {
        {
            let mut summoner = self.summoner.lock().unwrap();
            // A closed session no longer owns the device: the summoner is not touched.
            if self.link.is_closed() {
                return;
            }
            summoner.on_answer_failed(&self.origin.actor.device);
        }
        self.state_sink.refresh();
    }

    /// While the answer waits for the speaker match, nothing else moves the summoner on:
    /// tick it until its time-out has passed.
    fn tick_while_thinking(&self) {
        let summoner = self.summoner.clone();
        let device = self.origin.actor.device.clone();
        tokio::spawn(async move {
            for _ in 0..SPEAKER_WAIT_TICKS {
                tokio::time::sleep(TICK_EVERY).await;
                let mut summoner = summoner.lock().unwrap();
                summoner.tick();
                if summoner.state(&device) != SummoningState::Thinking {
                    break;
                }
            }
        });
    }
}

/// What the answer asked for with its tags, once it is spoken to the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterAnswer {
    /// No tag: the conversation goes on as the settings say.
    AsSet,
    /// `[[listen]]`: the person is asked something.
    KeepListening,
    /// `[[end]]`: the person said goodbye.
    EndConversation,
}

/// Tell the summoner that the answer was spoken to the end.
fn speaking_done(summoner: &mut Summoner, device: &DeviceId, after: AfterAnswer) {
    match after {
        AfterAnswer::AsSet => summoner.on_speaking_done(device, false),
        AfterAnswer::KeepListening => summoner.on_speaking_done(device, true),
        AfterAnswer::EndConversation => summoner.on_conversation_ended(device),
    }
}

/// How the summoner learns that an answer ended, and how the device is told.
/// `refusal_answer` says the answer that ended is the fixed refusal itself: only its own
/// cut ends a refusal, not the late end of an earlier answer.
fn end_turn_in_summoner(
    summoner: &Mutex<Summoner>,
    device: &DeviceId,
    outcome: &AnswerOutcome,
    after: AfterAnswer,
    refusal_answer: bool,
) {
    let mut summoner = summoner.lock().unwrap();
    let state = summoner.state(device);
    match outcome {
        AnswerOutcome::Completed { .. } if state == SummoningState::Refusing => {
            summoner.on_refusal_spoken(device);
        }
        AnswerOutcome::Interrupted { .. } if state == SummoningState::Refusing => {
            if refusal_answer {
                summoner.on_refusal_spoken(device);
            }
        }
        AnswerOutcome::Completed { .. } => speaking_done(&mut summoner, device, after),
        // No voice could speak it: the turn is over, and nobody spoke over it.
        AnswerOutcome::NotSpoken if state == SummoningState::Refusing => {
            summoner.on_refusal_spoken(device);
        }
        AnswerOutcome::NotSpoken => summoner.on_answer_failed(device),
        // Cut before it was spoken: nothing was heard, the turn is over.
        AnswerOutcome::Interrupted { .. } if state == SummoningState::Thinking => {
            summoner.on_answer_failed(device);
        }
        // The interrupting words are the next request. After a stop word the device is
        // already Idle and nothing follows.
        AnswerOutcome::Interrupted { .. } if state == SummoningState::Speaking => {
            summoner.on_talked_over(device);
        }
        AnswerOutcome::Interrupted { .. } => {}
    }
}

#[async_trait::async_trait]
impl VoiceAssistant for ConversationVoiceAssistant {
    fn may_be_said(&self, request_id: &str) -> bool {
        if self.link.withdrawn_answer.lock().unwrap().as_deref() == Some(request_id) {
            return false;
        }
        // The voice takes a moment to make the first sound of a card's reply.
        match self.link.announcing.take_unheard_card_reply() {
            Some(reply_for) => {
                let summoner = self.summoner.lock().unwrap();
                self.link.still_holds(&reply_for, &summoner)
            }
            None => true,
        }
    }

    fn take_unanswered_request(&self) -> Option<String> {
        self.unanswered_request.lock().unwrap().take()
    }

    async fn answer(&self, request_text: String) -> Result<AnswerStart, PortError> {
        // An earlier answer that was never finished ended without being heard.
        let earlier = self.pending.lock().unwrap().take();
        if let Some(earlier) = earlier {
            earlier
                .finish(AnswerOutcome::Interrupted {
                    heard_text: String::new(),
                })
                .await;
        }
        // A tag left from an earlier answer does not count for this one.
        self.state_sink.take_after_answer();
        self.state_sink.take_converse_heard();
        self.link.take_stopped_while_thinking();
        if self.link.is_closed() {
            // The call ended: its late request is not answered.
            return Err(PortError::unavailable("the voice session is closed"));
        }
        let device = &self.origin.actor.device;
        // The assistant whose wake phrase was heard answers; the session's own is the fallback.
        let assistant = self
            .summoner
            .lock()
            .unwrap()
            .assistant(device)
            .cloned()
            .unwrap_or_else(|| self.assistant.clone());
        self.state_sink.begin_answer_of(&assistant);
        // Each assistant answers as itself: its voice and its figure's tags (decision 1436).
        let record = match self.assistants.get(&assistant) {
            Ok(record) => record,
            Err(error) => {
                tracing::warn!(%error, "cannot read the answering assistant");
                None
            }
        };
        let voice = match &record {
            Some(record) => voice_for(&self.settings, &self.assistants, record),
            None => Voice {
                id: household_text(&self.settings, SPEECH_VOICE, DEFAULT_SPEECH_VOICE),
                language: household_text(&self.settings, SPEECH_LANGUAGE, DEFAULT_SPEECH_LANGUAGE),
                ..Voice::default()
            },
        };
        // A refused voice never reaches the model: the fixed refusal is the answer, and
        // the answer side of the loop speaks it. No conversation turn is stored.
        let (state, speaker, notification_note) = {
            let summoner = self.summoner.lock().unwrap();
            let serial = summoner.open_conversation_serial(device);
            (
                summoner.state(device),
                summoner.speaker(device).cloned(),
                self.link.announcing.prompt_note(serial),
            )
        };
        if state == SummoningState::Refusing {
            self.state_sink.begin_refusal_answer();
            return Ok(AnswerStart {
                pieces: boxed(futures::stream::iter([self
                    .link
                    .refusal_sentence()
                    .to_string()])),
                voice,
                tag_offer: None,
                request_id: None,
            });
        }
        self.state_sink.end_refusal_answer();
        // The model is given what a notification said, which can be an email's subject.
        self.told_of_notification
            .store(notification_note.is_some(), Ordering::SeqCst);
        // Only a request the summoner is thinking about reaches the model: a refusal that
        // ended early, or any other state, answers nothing.
        if state != SummoningState::Thinking {
            return Err(PortError::unavailable("the request is not being answered"));
        }
        // The guest switches of this answer, read now, before the summoner is locked.
        let policy = current_guest_policy(
            &self.settings,
            &self.assistants,
            &assistant,
            device,
            self.policy,
        );
        let origin = match self.origin_of(speaker.as_ref()) {
            Ok(origin) => origin,
            Err(error) => {
                tracing::warn!(%error, "cannot tell what the speaker may do");
                self.answer_failed();
                return Err(error);
            }
        };
        let figure = record.as_ref().and_then(|record| record.figure.as_ref());
        let mut offer = tag_offer_for(figure, &origin.capabilities, true);
        // On a device of one person only once their voice can be told from others.
        if self.summoner.lock().unwrap().may_listen_on(device) {
            offer = offer.with_converse();
        }
        if voice_expresses(&voice) {
            offer = offer.with_voice_expressions();
        }
        let context = match &record {
            Some(record) => log_context(record),
            None => TagLogContext {
                assistant: assistant.0.clone(),
                figure: None,
                model: "unknown".to_string(),
            },
        };
        let turn = match self
            .conversations
            // The tag section comes from the answering assistant's tag offer (decision 1430).
            .spoken(
                origin,
                assistant,
                request_text,
                offer.prompt_section() + &notification_note.unwrap_or_default(),
            )
            .await
        {
            Ok(turn) => turn,
            Err(error) => {
                self.answer_failed();
                return Err(error);
            }
        };
        // Read under the summoner lock, where the end of the call sets it: a reply that
        // comes after the end or a reconnect must not move a later call's turn. A wrong
        // match that was reported meanwhile took the person away under the same lock: the
        // turn with their permissions is dropped.
        let matched = matches!(speaker, Some(Speaker::Person(_)));
        let still_thinking = {
            let mut summoner = self.summoner.lock().unwrap();
            if self.link.is_closed() || (matched && summoner.speaker(device) != speaker.as_ref()) {
                None
            } else {
                if matched {
                    self.link.set_matched_answer(&turn.request_id);
                }
                summoner.on_answer_ready(device, &policy);
                Some(summoner.state(device) == SummoningState::Thinking)
            }
        };
        let Some(still_thinking) = still_thinking else {
            // Dropping the text first cancels the turn; its end is then not waited for.
            drop(turn.pieces);
            turn.ending
                .finish(AnswerOutcome::Interrupted {
                    heard_text: String::new(),
                })
                .await;
            *self.unanswered_request.lock().unwrap() = Some(turn.request_id);
            return Err(PortError::unavailable("the request is no longer answered"));
        };
        *self.pending.lock().unwrap() = Some(turn.ending);
        if still_thinking {
            self.tick_while_thinking();
        }
        Ok(AnswerStart {
            pieces: boxed(turn.pieces),
            voice,
            tag_offer: Some((offer, context)),
            request_id: Some(turn.request_id),
        })
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        let device = &self.origin.actor.device;
        self.link.take_matched_answer();
        let ending = self.pending.lock().unwrap().take();
        // The answer's words went out before this, on the same connection. Before anything
        // here closes the conversation, as the person is known only until then.
        if let Some(used) = ending.as_ref().and_then(|it| it.tools_used(&outcome))
            && let Ok(envelope) = Envelope::new(MessageId(0), &used)
        {
            self.state_sink.send(envelope);
        }
        // The tags send `listen` and `end` before the loop calls `finish`.
        let mut after = self.state_sink.take_after_answer();
        let asked_to_converse = self.state_sink.take_converse_heard();
        // Whether the answer that ends is the refusal itself. It no longer waits for its end.
        let refusal_answer = self.state_sink.take_refusal_answer();
        // Words that wait to be answered are a talk-over of an answer that was still spoken
        // to its end. A refused voice gets no such turn: its answer is the refusal.
        let next_words = self.link.next_words_waiting.swap(false, Ordering::SeqCst);
        let interrupted =
            matches!(outcome, AnswerOutcome::Interrupted { .. }) || (next_words && !refusal_answer);
        let told_of_notification = self.told_of_notification.swap(false, Ordering::SeqCst);
        let has_outside_text =
            || told_of_notification || self.conversations.voice_conversation_read_outside(device);
        // An email or a web page may hold the tag for the model to repeat: it never opens
        // the microphone.
        if asked_to_converse && !self.link.is_closed_locked() && !has_outside_text() {
            self.summoner.lock().unwrap().on_conversation_asked(device);
        }
        // The same for `listen`, where the device listens on anyway: it is no question to
        // the person then, so the next voice does not get their permissions.
        if after == AfterAnswer::KeepListening
            && self.summoner.lock().unwrap().listens_on(device)
            && has_outside_text()
        {
            after = AfterAnswer::AsSet;
        }
        let thinking = self.summoner.lock().unwrap().state(device) == SummoningState::Thinking;
        if self.link.is_closed_locked() {
            // The call or the connection ended: the summoner is Idle or belongs to a later
            // session, and this one leaves it.
        } else if interrupted && self.link.take_talked_over_early() {
            // The check already took the talk-over; the stop report only came now.
            self.state_sink.refresh();
        } else if thinking {
            // The answer waits for the speaker match: end the turn when it has moved on.
            let link = self.link.clone();
            tokio::spawn(async move {
                link.end_turn_when_ready(interrupted, after).await;
                if next_words {
                    link.next_voice_speaks_for_itself();
                }
            });
        } else {
            // A stop word that came while Thinking: the summoner speaks by now, so it
            // takes the stop word before the end, and the device ends Idle.
            if self.link.take_stopped_while_thinking() && interrupted {
                self.summoner.lock().unwrap().on_stop_word(device);
            }
            let talked_over = next_words && {
                let mut summoner = self.summoner.lock().unwrap();
                let speaking = summoner.state(device) == SummoningState::Speaking;
                if speaking {
                    summoner.on_talked_over(device);
                }
                speaking
            };
            if talked_over {
                self.link.next_voice_speaks_for_itself();
            } else {
                end_turn_in_summoner(&self.summoner, device, &outcome, after, refusal_answer);
            }
            if interrupted {
                if self.summoner.lock().unwrap().state(device) == SummoningState::Listening {
                    // Nothing may follow the talk-over: the time to listen is limited.
                    self.link.start_listen_timer();
                }
                // The loop's own state message came before this: say where the device is now.
                self.state_sink.refresh();
            }
        }
        if let Some(ending) = ending {
            ending.finish(outcome).await;
        }
    }

    async fn start_announcement(&self) -> Option<AnswerStart> {
        let announcing = &self.link.announcing;
        let notice = announcing.take_ready()?;
        // The assistant that sent it speaks, else the device's own.
        let sender = notice
            .sent_by_assistant
            .as_ref()
            .and_then(|sender| self.assistants.get(sender).ok().flatten());
        let speaker = match sender {
            Some(sender) => Some(sender),
            None => self.assistants.get(&self.assistant).ok().flatten(),
        };
        let Some(speaker) = speaker else {
            notice.end(AnnouncementEnd::NotSpoken);
            return None;
        };
        let device = &self.origin.actor.device;
        let on_device = self
            .assistants
            .assigned_to(device)
            .is_ok_and(|assigned| assigned.iter().any(|one| one.assistant == speaker.id));
        let voice = voice_for(&self.settings, &self.assistants, &speaker);
        self.state_sink.begin_answer_of(&speaker.id);
        let follow_up_assistant = if on_device {
            speaker.id
        } else {
            self.assistant.clone()
        };
        let request_id = notice
            .card_reply
            .as_ref()
            .and_then(|reply_for| reply_for.recognised.as_ref())
            .map(|_| new_id());
        let text = {
            let mut summoner = self.summoner.lock().unwrap();
            let may_speak = match &notice.card_reply {
                Some(_) => waits_for_person(&mut summoner, device),
                None => is_free(&mut summoner, device),
            };
            // Under the lock a report of a wrong match and End are taken under: one that came
            // before is seen here, and one that comes later finds the reply to cut.
            let is_over = notice
                .card_reply
                .as_ref()
                .is_some_and(|reply_for| !self.link.still_holds(reply_for, &summoner));
            if is_over {
                drop(summoner);
                notice.end(AnnouncementEnd::NotSpoken);
                return None;
            }
            if self.link.is_closed() || !may_speak {
                drop(summoner);
                notice.end(AnnouncementEnd::Busy);
                return None;
            }
            if let Some(request_id) = &request_id {
                self.link.set_matched_answer(request_id);
            }
            announcing.begin(notice, follow_up_assistant)
        };
        Some(AnswerStart {
            pieces: boxed(futures::stream::iter([text])),
            voice,
            tag_offer: None,
            request_id,
        })
    }

    async fn finish_announcement(&self, end: AnnouncementEnd) {
        if end != AnnouncementEnd::Busy {
            self.link.take_matched_answer();
        }
        let said = self.link.announcing.end(end);
        // A household device listens for a moment for a question about it.
        if self.origin.actor.person.is_some() {
            return;
        }
        let Some((said, assistant)) = said else {
            return;
        };
        let device = &self.origin.actor.device;
        let mut summoner = self.summoner.lock().unwrap();
        if self.link.is_closed() || !is_free(&mut summoner, device) {
            return;
        }
        summoner.on_notification_spoken(device, assistant);
        if let Some(serial) = summoner.open_conversation_serial(device) {
            self.link.announcing.note_said(serial, said);
        }
    }
}

/// Who speaks a request, as far as the device knows.
pub struct SpeakerOfRequest {
    /// The person the device belongs to. `None` on a household device: the voice is
    /// unrecognised until a match says otherwise.
    pub owner: Option<PersonId>,
    /// Whether an unrecognised voice may carry on as a guest.
    pub policy: GuestPolicy,
}

/// What the two sides of one device's voice session share: the answer side
/// ([`ConversationVoiceAssistant`]) and the check side ([`SummonerCheck`]).
pub struct SessionLink {
    device: DeviceId,
    summoner: Arc<Mutex<Summoner>>,
    state_sink: Arc<DeviceStateSink>,
    /// Holds the listening time of each assistant, read when the listen timer starts.
    database: Database,
    /// The assistant of the session, whose time counts when the summoner names none.
    session_assistant: AssistantId,
    /// The person the device belongs to. `None` on a household device.
    owner: Option<PersonId>,
    /// The wait after a lone wake word, decided under this one lock. Never held while the
    /// summoner is locked.
    lone_wake: Mutex<LoneWakeWait>,
    /// The time the wait's milliseconds are counted from.
    wait_clock: std::time::Instant,
    /// The connection closed: the summoner has the device Idle and nothing may change it.
    closed: AtomicBool,
    /// The check took a talk-over before the device's stop report ended the cut answer.
    talked_over_early: AtomicBool,
    /// A stop word came while the summoner was still Thinking (waiting for the speaker
    /// match): the summoner ignored it, so the answer's end must end Idle, not Listening.
    stopped_while_thinking: AtomicBool,
    /// More was said while the answer was thought about: when it ends the device listens
    /// for that, as when the person talks over the answer.
    next_words_waiting: AtomicBool,
    /// The turn-taking numbers the session started with.
    turn_taking: OnceLock<TurnTaking>,
    /// The settings say other numbers by now.
    turn_taking_changed: AtomicBool,
    /// The conversation is muted. The voice session reads it to drop the device's sound;
    /// the summoner holds the state itself.
    muted: Arc<AtomicBool>,
    /// The utterance of a lone wake phrase, matched together with the request that
    /// follows, and on its own on a device of one person.
    wake_utterance: Mutex<Vec<AudioFrame>>,
    /// Some while the push-to-talk key is held: the assistant of the hold. A reply that
    /// ends during the hold clears the summoner's, so the hold keeps its own. While it is
    /// some, no listen timer runs. Memory only.
    push_to_talk_assistant: Mutex<Option<AssistantId>>,
    /// The chips of the household devices, and the connection that owns this session's
    /// chips. The device's chip is forgotten when the session closes.
    turns: OnceLock<(Arc<TurnSpeakers>, ConnectionId)>,
    /// The request whose answer runs with a known person's permissions, until it ends. A
    /// reported wrong match withdraws it. Set under the summoner lock, where the report
    /// takes the person away.
    matched_answer: Mutex<Option<String>>,
    /// The request whose answer was withdrawn last: no more sound of it goes out.
    withdrawn_answer: Mutex<Option<String>>,
    /// The notification the session says.
    announcing: Announcing,
    /// What the device can do, once it said so again during the session.
    changed_capabilities: Mutex<Option<Capabilities>>,
}

/// Whose rights kept speech gets.
#[derive(Clone, Debug, PartialEq, Eq)]
enum KeptRights {
    /// It is known to be this person's.
    Of(Speaker),
    /// Its voice is matched, and it speaks for itself only.
    Matched,
    /// The same, and only with the wake word in it: a voice was refused after it was said.
    NeedsWakeWord,
}

impl SessionLink {
    fn new(
        device: DeviceId,
        summoner: Arc<Mutex<Summoner>>,
        state_sink: Arc<DeviceStateSink>,
        database: Database,
        session_assistant: AssistantId,
        owner: Option<PersonId>,
    ) -> Self {
        Self {
            device,
            summoner,
            state_sink,
            database,
            session_assistant,
            owner,
            lone_wake: Mutex::new(LoneWakeWait::new()),
            wait_clock: std::time::Instant::now(),
            closed: AtomicBool::new(false),
            talked_over_early: AtomicBool::new(false),
            stopped_while_thinking: AtomicBool::new(false),
            next_words_waiting: AtomicBool::new(false),
            turn_taking: OnceLock::new(),
            turn_taking_changed: AtomicBool::new(false),
            muted: Arc::new(AtomicBool::new(false)),
            wake_utterance: Mutex::new(Vec::new()),
            push_to_talk_assistant: Mutex::new(None),
            turns: OnceLock::new(),
            matched_answer: Mutex::new(None),
            withdrawn_answer: Mutex::new(None),
            announcing: Announcing::default(),
            changed_capabilities: Mutex::new(None),
        }
    }

    fn set_matched_answer(&self, request_id: &str) {
        *self.matched_answer.lock().unwrap() = Some(request_id.to_string());
    }

    /// The request whose answer runs with a known person's permissions. Forgets it.
    fn take_matched_answer(&self) -> Option<String> {
        self.matched_answer.lock().unwrap().take()
    }

    /// Keep the utterance of a lone wake phrase for the request that follows.
    fn keep_wake_utterance(&self, utterance: &[AudioFrame]) {
        *self.wake_utterance.lock().unwrap() = utterance.to_vec();
    }

    /// The kept utterance of a lone wake phrase. Forgets it.
    fn take_wake_utterance(&self) -> Vec<AudioFrame> {
        std::mem::take(&mut *self.wake_utterance.lock().unwrap())
    }

    /// Start a call: the summoner listens at once, so the next speech goes to
    /// `take_request`, the way it does after a wake phrase alone. No listen timer runs: a
    /// call never ends for silence. During an answer the device is not told to listen: that
    /// would stop the answer. It is told when the answer is done.
    fn start_call(&self, assistant: AssistantId, person: Option<PersonId>) {
        let listens = self.summoner.lock().unwrap().on_call_started(
            &self.device,
            assistant,
            person.map(Speaker::Person),
        );
        self.cancel_listen_timer();
        if listens {
            self.state_sink.refresh();
        }
    }

    /// Mute or unmute the conversation and tell the device. A turn in progress keeps the
    /// state the device was told: only the mute changes.
    fn set_muted(&self, muted: bool) {
        self.summoner.lock().unwrap().set_muted(&self.device, muted);
        self.take_mute_of_summoner();
        self.state_sink.refresh_muted();
    }

    /// Drop the device's sound only while the summoner has its conversation muted.
    fn take_mute_of_summoner(&self) {
        // Stored under the summoner lock, so a mute pressed just now is not lost.
        let summoner = self.summoner.lock().unwrap();
        self.muted
            .store(summoner.muted(&self.device), Ordering::SeqCst);
    }

    /// End the call: the summoner closes the conversation and clears mute. Going Idle is
    /// what stops speech on the device; the close follows it, and nothing of this session
    /// is sent after it. The session is closed: the caller starts a fresh one.
    fn end_call(&self, call_start: Option<MessageId>) {
        self.cancel_listen_timer();
        {
            let mut summoner = self.summoner.lock().unwrap();
            summoner.on_call_ended(&self.device);
            // Set under the lock the checks read it under.
            self.closed.store(true, Ordering::SeqCst);
        }
        self.muted.store(false, Ordering::SeqCst);
        self.state_sink.refresh();
        self.state_sink.send_closed(call_start);
        self.close();
    }

    /// The flag that tells the voice session to drop the device's sound.
    fn muted_flag(&self) -> Arc<AtomicBool> {
        self.muted.clone()
    }

    /// The person said a stop word. While the summoner is Thinking it cannot take it, so
    /// the link remembers it for the end of the answer.
    fn stop_word(&self) {
        let mut summoner = self.summoner.lock().unwrap();
        if self.is_closed() {
            return;
        }
        if summoner.state(&self.device) == SummoningState::Thinking {
            self.stopped_while_thinking.store(true, Ordering::SeqCst);
        } else {
            summoner.on_stop_word(&self.device);
        }
    }

    /// Whether a stop word came while Thinking. Forgets it.
    fn take_stopped_while_thinking(&self) -> bool {
        self.stopped_while_thinking.swap(false, Ordering::SeqCst)
    }

    /// The session ends: no timer and no late answer end may move the device on.
    pub fn close(&self) {
        {
            // Set under the summoner lock, where the checks read it.
            let _summoner = self.summoner.lock().unwrap();
            self.closed.store(true, Ordering::SeqCst);
            // Under the same lock as the checks' publication: a closed session never
            // publishes a chip after this.
            if let Some((turns, connection)) = self.turns.get() {
                turns.forget(&self.device, *connection);
            }
            self.state_sink.end_refusal_answer();
        }
        self.cancel_listen_timer();
        self.take_wake_utterance();
    }

    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Whether the session is closed, read under the summoner lock where `close` sets it.
    /// Not for a caller that holds the lock.
    fn is_closed_locked(&self) -> bool {
        let _summoner = self.summoner.lock().unwrap();
        self.is_closed()
    }

    fn mark_talked_over_early(&self) {
        self.talked_over_early.store(true, Ordering::SeqCst);
    }

    /// Whether the check took the talk-over already. Forgets it.
    fn take_talked_over_early(&self) -> bool {
        self.talked_over_early.swap(false, Ordering::SeqCst)
    }

    /// Milliseconds since the link was made, for the lone-wake wait.
    fn wait_now_ms(&self) -> u64 {
        self.wait_clock.elapsed().as_millis() as u64
    }

    /// A request, or the end of the session, ends the wait.
    fn cancel_listen_timer(&self) {
        self.lone_wake.lock().unwrap().stop();
    }

    /// The recogniser heard speech start.
    fn speech_started(&self) {
        let now = self.wait_now_ms();
        self.lone_wake.lock().unwrap().speech_started(now);
        let mut summoner = self.summoner.lock().unwrap();
        if !self.is_closed() {
            summoner.on_speech_began(&self.device);
        }
    }

    /// How a conversation goes on and ends on this device, read now so a change of the
    /// settings counts at once.
    fn read_conversation_rules(&self) {
        let owner_voice_known = self.owner.as_ref().map(|owner| {
            // Without a matcher (then there are no chips either) no voice can be told.
            self.turns.get().is_some() && matches!(self.voice_recorded(owner), Ok(true))
        });
        let settings = SqliteSettingStore::new(self.database.clone());
        let rules = conversation_rules_of(
            &settings,
            &self.device,
            owner_voice_known,
            self.is_own_computer(),
        );
        self.summoner
            .lock()
            .unwrap()
            .set_conversation_rules(&self.device, rules);
    }

    /// Whether the reply to a card may still be said: its conversation was not ended, and the
    /// person it is for is still the recognised one.
    fn still_holds(&self, reply_for: &CardReplyFor, summoner: &Summoner) -> bool {
        let open_serial = summoner.open_conversation_serial(&self.device);
        let is_recognised = |person: &PersonId| {
            let (Some((turns, connection)), Some(serial)) = (self.turns.get(), open_serial) else {
                return false;
            };
            turns.person(&self.device, *connection, serial).as_ref() == Some(person)
        };
        summoner.ends_pressed(&self.device) == reply_for.ends_before
            && (reply_for.conversation_serial.is_none()
                || reply_for.conversation_serial == open_serial)
            && reply_for.recognised.as_ref().is_none_or(is_recognised)
    }

    /// Whether a voice of the person is recorded, so that it can be matched.
    fn voice_recorded(&self, person: &PersonId) -> Result<bool, PortError> {
        let voices = DatabaseVoiceStore::new(self.database.clone());
        Ok(voices.voiceprint(person)?.is_some())
    }

    /// The form the device said it has. `None` when it said none, or it cannot be read.
    fn device_form(&self) -> Option<DeviceForm> {
        form_of_device(&self.database, &self.device).unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the form of a device");
            None
        })
    }

    /// Whether this is a person's own computer.
    fn is_own_computer(&self) -> bool {
        self.owner.is_some() && self.device_form() == Some(DeviceForm::Desktop)
    }

    /// Whether every voice on this device is taken as its owner's: on a person's own
    /// computer (decision 2441) and in their own web app (decision 2587).
    fn takes_every_voice_as_owner(&self) -> bool {
        self.owner.is_some()
            && matches!(
                self.device_form(),
                Some(DeviceForm::Desktop | DeviceForm::WebApp)
            )
    }

    /// Whether the wake word of this person's own device works for their voice only: never
    /// where every voice is taken as theirs. On a phone or a tablet it holds once the voice
    /// is recorded (decision 2297). A device whose form is not known takes no chances.
    fn wake_is_for_owner_only(&self, owner: &PersonId) -> bool {
        match self.device_form() {
            Some(DeviceForm::Desktop | DeviceForm::WebApp) => false,
            Some(DeviceForm::Phone | DeviceForm::Tablet) => {
                !matches!(self.voice_recorded(owner), Ok(false))
            }
            Some(DeviceForm::AdminPanel) | None => true,
        }
    }

    /// Whose rights kept speech gets. The one place that decides it, from where the speech
    /// came from alone: not from who spoke before it, nor from what happened since.
    fn rights_of_kept(&self, origin: &SpeechOrigin) -> KeptRights {
        {
            let summoner = self.summoner.lock().unwrap();
            if let Some(caller) = summoner.caller_of(&self.device, origin) {
                return KeptRights::Of(caller);
            }
            // In a call no wake word is needed, also after a refusal.
            if !summoner.in_call(&self.device) && summoner.refused_since(&self.device, origin) {
                return KeptRights::NeedsWakeWord;
            }
        }
        match &self.owner {
            // Any voice counts as the owner's on their own computer (decision 2441) and in
            // their web app (decision 2587), and on their own phone or tablet as long as no
            // voice of them is recorded (decision 2297). Not one that was refused just
            // before: the recording can have been deleted since.
            Some(owner) if !origin.second_try && !self.wake_is_for_owner_only(owner) => {
                KeptRights::Of(Speaker::Person(owner.clone()))
            }
            _ => KeptRights::Matched,
        }
    }

    /// The device listens for kept speech, or for what is said now when that comes to
    /// nothing: neither speaks for the person whose answer just ended.
    fn next_voice_speaks_for_itself(&self) {
        let now = self.summoner.lock().unwrap().speech_origin(&self.device);
        let speaker = match self.rights_of_kept(&now) {
            KeptRights::Of(speaker) => Some(speaker),
            KeptRights::Matched | KeptRights::NeedsWakeWord => None,
        };
        let mut summoner = self.summoner.lock().unwrap();
        if !self.is_closed() {
            summoner.on_kept_words(&self.device, speaker);
        }
    }

    /// What a refused voice is told. On a device of one person it may well be its owner, who
    /// was not recognised or has no voice recorded yet.
    fn refusal_sentence(&self) -> &'static str {
        let Some(owner) = &self.owner else {
            return GUESTS_REFUSED_SENTENCE;
        };
        let woken = self
            .summoner
            .lock()
            .unwrap()
            .began_by_wake_word(&self.device);
        match self.voice_recorded(owner) {
            _ if !woken => GUESTS_REFUSED_SENTENCE,
            Ok(false) => VOICE_NOT_RECORDED_SENTENCE,
            // Without a matcher a second try could not be recognised either.
            _ if self.turns.get().is_some()
                && self.summoner.lock().unwrap().offer_second_try(&self.device) =>
            {
                SAY_IT_AGAIN_SENTENCE
            }
            _ => VOICE_NOT_RECOGNISED_SENTENCE,
        }
    }

    /// A turn ended with no request: no words, or a stop word said while the device
    /// listens. When the listen time is over already, nothing was said and the wake is false.
    fn turn_ended_without_request(&self) {
        let action = self.lone_wake.lock().unwrap().turn_ended_without_request();
        if action == WaitAction::EndLoneWake {
            self.end_lone_wake();
        }
    }

    /// Nothing was said after a lone wake word: the wake is false and the device goes Idle.
    fn end_lone_wake(&self) {
        {
            let mut summoner = self.summoner.lock().unwrap();
            if self.is_closed() {
                return;
            }
            // The key went down after the wait was judged over: the device listens for the
            // hold now. The press sets this under the same lock.
            if self.push_to_talk_assistant.lock().unwrap().is_some() {
                return;
            }
            summoner.tick();
            if summoner.state(&self.device) != SummoningState::Listening {
                return;
            }
            summoner.on_request_end(&self.device, false);
        }
        self.take_wake_utterance();
        self.state_sink.refresh();
    }

    /// The device listens and nothing is said yet: when the time is up and it still listens
    /// from this same start, nothing was said. The wake is false and the device goes Idle.
    fn start_listen_timer(self: &Arc<Self>) {
        // A call listens until it ends: no time is set.
        if self.summoner.lock().unwrap().in_call(&self.device) {
            return;
        }
        // A held key listens until it is let go: the late end of a cut answer must not
        // start the time that ends the hold.
        if self.push_to_talk_assistant.lock().unwrap().is_some() {
            return;
        }
        let generation = self.lone_wake.lock().unwrap().start();
        // The assistant that was woken sets the time, read now so a change by the admin counts.
        let woken = self
            .summoner
            .lock()
            .unwrap()
            .assistant(&self.device)
            .cloned()
            .unwrap_or_else(|| self.session_assistant.clone());
        let listen_wait = listen_after_wake_of(&self.database, &woken);
        let link = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(listen_wait).await;
            if link.is_closed() {
                return;
            }
            // Speech that has begun within the time is not "nothing": the wait ends at the
            // window or the longest utterance after the speech began, whichever is later.
            let now = link.wait_now_ms();
            let mut action = link.lone_wake.lock().unwrap().window_over(generation, now);
            if let WaitAction::CheckCapAt(at) = action {
                tokio::time::sleep(lone_wake::until(at, link.wait_now_ms())).await;
                if link.is_closed() {
                    return;
                }
                let now = link.wait_now_ms();
                action = link.lone_wake.lock().unwrap().cap_over(generation, now);
            }
            if action == WaitAction::EndLoneWake {
                link.end_lone_wake();
            }
        });
    }

    /// An answer ended while the summoner still waited for the speaker match. Wait until it
    /// has moved on, then end the turn the way the answer's end says.
    async fn end_turn_when_ready(self: &Arc<Self>, interrupted: bool, after: AfterAnswer) {
        for _ in 0..THINKING_POLLS {
            tokio::time::sleep(THINKING_POLL_EVERY).await;
            let mut summoner = self.summoner.lock().unwrap();
            summoner.tick();
            if summoner.state(&self.device) != SummoningState::Thinking {
                break;
            }
        }
        if self.is_closed() {
            return;
        }
        let stopped = self.take_stopped_while_thinking();
        let listening = {
            let mut summoner = self.summoner.lock().unwrap();
            if self.is_closed() {
                return;
            }
            match summoner.state(&self.device) {
                // A stop word came while the summoner still thought: the device ends Idle.
                SummoningState::Speaking if stopped => {
                    summoner.on_stop_word(&self.device);
                    false
                }
                SummoningState::Speaking if interrupted => {
                    summoner.on_talked_over(&self.device);
                    true
                }
                SummoningState::Speaking => {
                    speaking_done(&mut summoner, &self.device, after);
                    false
                }
                SummoningState::Refusing => {
                    summoner.on_refusal_spoken(&self.device);
                    false
                }
                // The wait ran out and nothing moved the turn on: it is over.
                SummoningState::Thinking => {
                    summoner.on_answer_failed(&self.device);
                    false
                }
                _ => false,
            }
        };
        if listening {
            self.start_listen_timer();
        }
        self.state_sink.refresh();
    }
}

/// What a household device is told once a request's speaker is accepted.
enum Announce {
    /// A recognised person: the chip to show.
    Recognised(SpeakerRecognised),
    /// A guest.
    Guest,
}

/// Says whether heard speech is for the assistant, and drives the summoner through the
/// request: the wake phrase, the choosing round, the speaker and the end of the request.
pub struct SummonerCheck {
    device: DeviceId,
    assistant: AssistantId,
    assistants: Arc<AssistantStore>,
    summoner: Arc<Mutex<Summoner>>,
    wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
    speaker: SpeakerOfRequest,
    state_sink: Arc<DeviceStateSink>,
    /// The listen timer and the flags shared with the answer side.
    link: Arc<SessionLink>,
    /// What a household device needs to tell who spoke. `None` without it.
    household: Option<HouseholdSpeakers>,
    /// Holds the guest switches of the device and the household.
    settings: SqliteSettingStore,
}

/// What the check needs to tell who spoke a request on a household device.
pub struct HouseholdSpeakers {
    /// Tells people apart by their voice.
    pub enrolment: Enrolment,
    /// The chip each device shows.
    pub turns: Arc<TurnSpeakers>,
    /// The connection the session belongs to. It owns the chips the session publishes.
    pub connection: ConnectionId,
    /// Holds the person's photo and settings.
    pub database: Database,
}

impl SummonerCheck {
    /// Let the check tell who speaks on a household device, and tell the device.
    pub fn with_household_speakers(mut self, household: HouseholdSpeakers) -> Self {
        let _ = self
            .link
            .turns
            .set((household.turns.clone(), household.connection));
        self.household = Some(household);
        self
    }

    /// A check for one device and one assistant.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: DeviceId,
        assistant: AssistantId,
        assistants: Arc<AssistantStore>,
        database: Database,
        summoner: Arc<Mutex<Summoner>>,
        wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
        speaker: SpeakerOfRequest,
        state_sink: Arc<DeviceStateSink>,
    ) -> Self {
        let settings = SqliteSettingStore::new(database.clone());
        let link = Arc::new(SessionLink::new(
            device.clone(),
            summoner.clone(),
            state_sink.clone(),
            database,
            assistant.clone(),
            speaker.owner.clone(),
        ));
        Self {
            settings,
            device,
            assistant,
            assistants,
            summoner,
            wake_sensitivity,
            speaker,
            state_sink,
            link,
            household: None,
        }
    }

    /// What this check shares with the answer side of its session.
    pub fn link(&self) -> Arc<SessionLink> {
        self.link.clone()
    }

    /// The assistant of a held key when no turn is open: the one the device's setting
    /// names, else the last picked one, else the first one assigned to the device, else the
    /// session's own. One that is no longer on the device is passed over.
    fn assistant_of_held_key(&self) -> AssistantId {
        let records = match self.assistants.for_device(&self.device) {
            Ok(records) => records,
            Err(error) => {
                tracing::warn!(%error, "cannot read the assistants of the device");
                return self.assistant.clone();
            }
        };
        let owner = SettingOwner::Device(self.device.clone());
        for setting_key in [PUSH_TO_TALK_ASSISTANT_ID, LAST_PICKED_ASSISTANT_ID] {
            match self.settings.value(&owner, setting_key) {
                Ok(value) => {
                    let named = value.as_ref().and_then(|value| value.as_str());
                    if let Some(record) = records
                        .iter()
                        .find(|record| Some(record.id.0.as_str()) == named)
                    {
                        return record.id.clone();
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, setting_key, "cannot read the chosen assistant");
                }
            }
        }
        records
            .into_iter()
            .next()
            .map_or_else(|| self.assistant.clone(), |record| record.id)
    }

    /// The known person who said this kept speech.
    async fn known_speaker_of(&self, speech: KeptSpeech<'_>) -> Option<PersonId> {
        match self.link.rights_of_kept(&speech.origin) {
            KeptRights::Of(Speaker::Person(person)) => return Some(person),
            KeptRights::Of(Speaker::Guest) | KeptRights::NeedsWakeWord => return None,
            KeptRights::Matched if speech.frames.is_empty() => return None,
            KeptRights::Matched => {}
        }
        let household = self.household.as_ref()?;
        let strictness = strictness_of(&household.database, &self.assistant);
        match household
            .enrolment
            .identify(speech.frames, strictness)
            .await
        {
            SpeakerMatch::Person(person) => Some(person),
            SpeakerMatch::Unrecognised => None,
        }
    }

    /// The summoner's state for the device, after it has done what is due.
    fn state_now(&self) -> SummoningState {
        let mut summoner = self.summoner.lock().unwrap();
        summoner.tick();
        summoner.state(&self.device)
    }

    /// Wait for the choosing round to end. Gives the state the device is in then.
    async fn wait_for_choice(&self) -> SummoningState {
        for _ in 0..CHOICE_TICKS {
            let state = self.state_now();
            if state != SummoningState::ChoosingDevice {
                return state;
            }
            tokio::time::sleep(TICK_EVERY).await;
        }
        self.state_now()
    }

    /// The device is Listening and the text is the request: identify the speaker and end
    /// the request.
    /// `calls_before` is how many calls had started when the words were taken up: a call that
    /// starts since is its caller's, and the words before it are dropped.
    /// `wake_share` is how much of the utterance is the wake word, from 0 to 1.
    async fn take_request(
        &self,
        request_text: String,
        utterance: &[AudioFrame],
        wake_share: f32,
        calls_before: u64,
    ) -> SummonVerdict {
        // A request ends the wait of a lone wake word or of a talk-over.
        self.link.cancel_listen_timer();
        // How the turn began says whose voice it can be, not the settings as they are now:
        // it is asked before those are read.
        let (voice_is_checked, began_by_wake_word, is_second_try) = {
            let summoner = self.summoner.lock().unwrap();
            (
                summoner.voice_is_checked(&self.device),
                summoner.began_by_wake_word(&self.device),
                summoner.is_second_try(&self.device),
            )
        };
        let owner_must_wake = began_by_wake_word
            && self
                .speaker
                .owner
                .as_ref()
                .is_some_and(|owner| is_second_try || self.link.wake_is_for_owner_only(owner));
        self.link.read_conversation_rules();
        // A lone wake phrase before the request is matched and reported with it: one second of
        // speech is too little to know a voice by.
        let wake_utterance = self.link.take_wake_utterance();
        // The guest switches of this request, read now, for the assistant of the turn.
        let turn_assistant = self
            .summoner
            .lock()
            .unwrap()
            .assistant(&self.device)
            .cloned()
            .unwrap_or_else(|| self.assistant.clone());
        let mut policy = current_guest_policy(
            &self.settings,
            &self.assistants,
            &turn_assistant,
            &self.device,
            self.speaker.policy,
        );
        // Only its owner wakes a device of one person: nobody else goes on as a guest.
        policy.guest_assistant &= !owner_must_wake;
        // A household device tells who spoke by the voice, before the summoner is locked.
        // Without the engines the summoner's time-out decides.
        // On a device of one person the voice is taken as theirs with the key and in a call,
        // and always on their own computer (decision 2441) and in their web app (decision
        // 2587). Otherwise anyone in the room can be the one who speaks, also after the wake
        // word (decision 724). A voice that cannot be matched is not taken as the owner's.
        let takes_every_voice = self.link.takes_every_voice_as_owner();
        let owner_is_checked = self.speaker.owner.is_some()
            && !takes_every_voice
            && voice_is_checked
            && (owner_must_wake || !began_by_wake_word);
        // There a voice is matched only to count the ones nobody recognises, where it
        // listens on: a television must not keep the conversation going.
        let is_only_counted = takes_every_voice
            && !began_by_wake_word
            && self.link.push_to_talk_assistant.lock().unwrap().is_none()
            && self.summoner.lock().unwrap().listens_on(&self.device);
        let mut voice_score = None;
        let mut voice_match = match (&self.speaker.owner, &self.household) {
            (Some(_), _) if !owner_is_checked && !is_only_counted => None,
            (owner, Some(household)) => {
                // The strictness of the assistant of the turn, read now.
                let strictness = strictness_of(&household.database, &turn_assistant);
                let scored = household
                    .enrolment
                    .identify_request(&wake_utterance, utterance, wake_share, strictness)
                    .await;
                // On somebody's own device only how alike they are counts.
                let score = match owner {
                    Some(owner) => scored.score_of(owner),
                    None => scored.closest_score(),
                };
                voice_score = score.map(|score| DecisionScore {
                    score,
                    needed: strictness,
                    heard_words: None,
                });
                // Another member is no better known on somebody's own device than a guest.
                Some(match (owner, scored.matched) {
                    (Some(owner), SpeakerMatch::Person(person)) if person != *owner => {
                        SpeakerMatch::Unrecognised
                    }
                    (_, matched) => matched,
                })
            }
            (Some(_), None) => Some(SpeakerMatch::Unrecognised),
            (None, None) => None,
        };
        let mut sounds_like_owner = true;
        if is_only_counted {
            // It decides nothing, so the log of decisions gets no score of it.
            voice_score = None;
            sounds_like_owner = matches!(voice_match.take(), Some(SpeakerMatch::Person(_)));
        }
        // The chips are for the devices of the household.
        let chips = self
            .household
            .as_ref()
            .filter(|_| self.speaker.owner.is_none());
        // A recognised person gets a chip and its message, made before the lock: the
        // message reads the database. It is sent only if the match is accepted.
        let prepared = match (&voice_match, chips) {
            (Some(SpeakerMatch::Person(person)), Some(household)) => {
                let chip = household.turns.next_chip();
                let message = speaker_message(
                    chip,
                    person,
                    &household.database,
                    &SqliteSettingStore::new(household.database.clone()),
                );
                Some((chip, person.clone(), message))
            }
            _ => None,
        };
        let mut announce = None;
        let thinking;
        {
            let mut summoner = self.summoner.lock().unwrap();
            // The call ended while this request waited: it moves nothing of a later call.
            if self.link.is_closed() {
                return SummonVerdict::NotForAssistant;
            }
            // A call began while the voice was matched: the turn is the caller's now, and
            // these words were said before it, maybe by somebody else.
            if summoner.calls_started(&self.device) != calls_before {
                return SummonVerdict::NotForAssistant;
            }
            if let Some(owner) = self.speaker.owner.as_ref().filter(|_| !owner_is_checked) {
                summoner.on_owner_speaks(&self.device, owner.clone(), &policy, sounds_like_owner);
            }
            summoner.on_request_end(&self.device, true);
            thinking = summoner.state(&self.device) == SummoningState::Thinking;
            let had_speaker = summoner.speaker(&self.device).is_some();
            // The voice of a household device is judged once the request is Thinking, so a
            // refused voice is refused as at the speaker time-out: the answer that follows
            // speaks the refusal, not a stuck device.
            if let Some(matched) = voice_match {
                if let Some(score) = voice_score {
                    summoner.note_score(&self.device, score);
                }
                summoner.on_speaker(&self.device, matched, &policy);
            }
            // The person may have been removed since their voice was matched. A removal is
            // stored before the summoner is told of it, so one of the two sees it.
            let is_removed = matches!(
                summoner.speaker(&self.device),
                Some(Speaker::Person(person))
                    if TableDirectory::new(self.link.database.clone()).person_is_removed(person)
            );
            if is_removed {
                summoner.close_for_removed_person(&self.device);
                if let Some(household) = chips {
                    household.turns.forget(&self.device, household.connection);
                }
                return SummonVerdict::NotForAssistant;
            }
            let refused = summoner.state(&self.device) == SummoningState::Refusing;
            if let Some(household) = chips {
                if refused {
                    // A refused voice gets no speaker message, and nothing to report.
                    household.turns.forget(&self.device, household.connection);
                } else if thinking && !had_speaker {
                    // A fresh acceptance: a chip and its recording bind to this one match.
                    // A follow-up or a talk-over that keeps the speaker touches nothing.
                    match (summoner.speaker(&self.device), prepared) {
                        (Some(Speaker::Person(person)), Some((chip, matched, message)))
                            if *person == matched =>
                        {
                            if let Some(conversation_serial) =
                                summoner.open_conversation_serial(&self.device)
                            {
                                household.turns.publish(
                                    self.device.clone(),
                                    TurnSpeaker {
                                        chip,
                                        connection: household.connection,
                                        conversation_serial,
                                        assistant: summoner
                                            .assistant(&self.device)
                                            .cloned()
                                            .unwrap_or_else(|| self.assistant.clone()),
                                        person: matched,
                                        matched_utterance: [&wake_utterance, utterance].concat(),
                                    },
                                );
                                announce = Some(Announce::Recognised(message));
                            }
                        }
                        (Some(Speaker::Guest), _) => {
                            household.turns.forget(&self.device, household.connection);
                            announce = Some(Announce::Guest);
                        }
                        _ => {}
                    }
                }
            }
        }
        match announce {
            Some(Announce::Recognised(message)) => self.state_sink.send_message(&message),
            Some(Announce::Guest) => self.state_sink.send_message(&SpeakerGuest {}),
            None => {}
        }
        // A request refused as a guest is still answered: the answer side speaks the
        // refusal and ends the turn.
        if thinking {
            SummonVerdict::ForAssistant { request_text }
        } else {
            SummonVerdict::NotForAssistant
        }
    }

    /// The wake phrase in the text, when there is one.
    fn wake_phrase_in(&self, heard_text: &str) -> Option<WakeMatch> {
        let sensitivity = self.sensitivity();
        best_match(heard_text, &self.wake_phrases()).filter(|found| found.score >= sensitivity)
    }

    /// How much of the text is the wake phrase and what came before it. 0 without one.
    fn wake_share(&self, heard_text: &str) -> f32 {
        self.wake_phrase_in(heard_text)
            .map_or(0.0, |found| share_up_to(heard_text, found.heard_at.end))
    }

    /// The lowest score that wakes this device.
    fn sensitivity(&self) -> f32 {
        self.wake_sensitivity
            .read()
            .unwrap()
            .for_device(&self.device)
    }

    /// How close the words were to the wake phrase, for the log. Only those few words, never
    /// what was said around them.
    fn wake_score(&self, found: &WakeMatch, heard_text: &str) -> DecisionScore {
        DecisionScore {
            score: found.score,
            needed: self.sensitivity(),
            heard_words: heard_text.get(found.heard_at.clone()).map(|heard| {
                let words: Vec<&str> = heard.split_whitespace().take(MOST_WORDS_LOGGED).collect();
                words.join(" ")
            }),
        }
    }

    /// Nobody called the device. When it was close, that is written down, so an admin can see
    /// why the device did not react.
    fn note_nearly_heard(&self, heard_text: &str) {
        let limit = (self.sensitivity() - NEARLY_HEARD_MARGIN).max(LOWEST_NEARLY_HEARD);
        let Some(found) =
            best_match(heard_text, &self.wake_phrases()).filter(|found| found.score >= limit)
        else {
            return;
        };
        let score = self.wake_score(&found, heard_text);
        self.summoner.lock().unwrap().on_wake_word_nearly_heard(
            &self.device,
            found.assistant,
            score,
        );
    }

    /// Words over an answer speak for the person who started, but not when the wake phrase is
    /// in them: that voice is matched, as after any wake word (decision 2298).
    /// Words of a held key are its holder's, also when the press came before the summoner
    /// heard that the answer was cut.
    fn match_wake_word_over_answer(&self, heard_text: &str) {
        if self.link.push_to_talk_assistant.lock().unwrap().is_some() {
            return;
        }
        if let Some(found) = self.wake_phrase_in(heard_text) {
            self.summoner
                .lock()
                .unwrap()
                .on_wake_word_over_answer(&self.device, found.score);
        }
    }

    /// The wake phrase is in the text: wake the device and see whether it answers.
    async fn wake(
        &self,
        found: WakeMatch,
        heard_text: &str,
        utterance: &[AudioFrame],
        calls_before: u64,
    ) -> SummonVerdict {
        let request_text = text_after(heard_text, found.heard_at.end);
        let wake_share = share_up_to(heard_text, found.heard_at.end);
        let score = self.wake_score(&found, heard_text);
        // A new wake drops what an earlier lone wake phrase left.
        self.link.take_wake_utterance();
        {
            let mut summoner = self.summoner.lock().unwrap();
            if self.link.is_closed() {
                return SummonVerdict::NotForAssistant;
            }
            summoner.note_score(&self.device, score);
            summoner.on_wake(
                &self.device,
                WakeDetection {
                    assistant: found.assistant,
                    phrase: found.spelling,
                    score: found.score,
                    at_sample: 0,
                },
            );
        }
        let state = self.wait_for_choice().await;
        if self.link.is_closed() {
            // The call ended during the round: the device belongs to a later session.
            return SummonVerdict::NotForAssistant;
        }
        if state != SummoningState::Listening
            || self.summoner.lock().unwrap().calls_started(&self.device) != calls_before
        {
            // Another device answers, or a call took over.
            return SummonVerdict::NotForAssistant;
        }
        // The device now listens, wherever the request comes from.
        self.state_sink.refresh();
        if request_text.is_empty() {
            // The wake phrase alone: the next thing said is the request, until the time is up.
            self.link.keep_wake_utterance(utterance);
            self.link.start_listen_timer();
            SummonVerdict::NotForAssistant
        } else {
            self.take_request(request_text, utterance, wake_share, calls_before)
                .await
        }
    }

    /// The wake phrases of every assistant on the device, as the matcher takes them. The
    /// session's own assistant stands in when the device lists none.
    fn wake_phrases(&self) -> Vec<WakePhrase> {
        let records = match self.assistants.for_device(&self.device) {
            Ok(records) if !records.is_empty() => records,
            Ok(_) => match self.assistants.get(&self.assistant) {
                Ok(record) => record.into_iter().collect(),
                Err(error) => {
                    tracing::warn!(%error, "cannot read the wake phrases");
                    Vec::new()
                }
            },
            Err(error) => {
                tracing::warn!(%error, "cannot read the wake phrases");
                Vec::new()
            }
        };
        records
            .into_iter()
            .flat_map(|record| {
                record
                    .wake_phrases
                    .into_iter()
                    .map(move |phrase| WakePhrase {
                        assistant: record.id.clone(),
                        spellings: phrase.spellings(),
                    })
            })
            .collect()
    }
}

#[async_trait::async_trait]
impl SummonCheck for SummonerCheck {
    async fn on_stop_word(&self) {
        // The loop cut the answer: the device goes Idle and is told so.
        self.link.stop_word();
        self.state_sink.refresh();
    }

    async fn on_speech_started(&self) {
        self.link.speech_started();
    }

    async fn on_turn_without_words(&self) {
        self.summoner
            .lock()
            .unwrap()
            .on_speech_without_words(&self.device);
        self.link.turn_ended_without_request();
    }

    fn speech_origin(&self) -> SpeechOrigin {
        self.summoner.lock().unwrap().speech_origin(&self.device)
    }

    fn is_spoken_to(&self) -> bool {
        matches!(
            self.state_now(),
            SummoningState::Listening | SummoningState::FollowUp
        )
    }

    fn is_answered(&self) -> bool {
        self.state_now() == SummoningState::Thinking
    }

    fn request_in(&self, heard_text: &str) -> String {
        match self.wake_phrase_in(heard_text) {
            Some(found) => text_after(heard_text, found.heard_at.end),
            None => heard_text.to_string(),
        }
    }

    async fn check_said(&self, heard_text: &str, speech: KeptSpeech<'_>) -> SummonVerdict {
        let calls_before = self.calls_started();
        if speech.origin.call != self.speech_origin().call {
            // A call began or ended since it was said: it has the rights of its own moment.
            return self.check_kept(heard_text, speech).await;
        }
        self.check_words(heard_text, speech.frames, calls_before)
            .await
    }

    async fn check_kept(&self, heard_text: &str, speech: KeptSpeech<'_>) -> SummonVerdict {
        let calls_before = self.calls_started();
        let speaker = match self.link.rights_of_kept(&speech.origin) {
            KeptRights::Of(speaker) => Some(speaker),
            KeptRights::Matched => None,
            KeptRights::NeedsWakeWord if self.wake_phrase_in(heard_text).is_none() => {
                return SummonVerdict::NotForAssistant;
            }
            KeptRights::NeedsWakeWord => None,
        };
        // Only its own frames are matched, not a wake phrase somebody said before it.
        self.link.take_wake_utterance();
        {
            let mut summoner = self.summoner.lock().unwrap();
            if self.link.is_closed() {
                return SummonVerdict::NotForAssistant;
            }
            summoner.on_kept_words(&self.device, speaker);
        }
        self.check_words(heard_text, speech.frames, calls_before)
            .await
    }

    async fn kept_after_stop(&self, stop: KeptSpeech<'_>, turns: &[KeptSpeech<'_>]) -> Vec<bool> {
        let stopped_by = self.known_speaker_of(stop).await;
        let mut stays = Vec::new();
        for turn in turns {
            let speaker = self.known_speaker_of(*turn).await;
            stays.push(speaker.is_some() && speaker != stopped_by);
        }
        stays
    }

    async fn kept_turns_together(&self, turns: &[KeptSpeech<'_>]) -> usize {
        let rights: Vec<KeptRights> = turns
            .iter()
            .map(|turn| self.link.rights_of_kept(&turn.origin))
            .collect();
        let same = rights
            .iter()
            .take_while(|other| **other == rights[0])
            .count();
        match rights.first() {
            Some(KeptRights::Of(_)) => return same,
            Some(KeptRights::Matched) => {}
            Some(KeptRights::NeedsWakeWord) | None => return 1,
        }
        let turns = &turns[..same];
        let Some(household) = &self.household else {
            return 1;
        };
        let assistant = self
            .summoner
            .lock()
            .unwrap()
            .assistant(&self.device)
            .cloned()
            .unwrap_or_else(|| self.assistant.clone());
        let strictness = strictness_of(&household.database, &assistant);
        let mut first_speaker = None;
        for (count, turn) in turns.iter().enumerate() {
            let matched = household.enrolment.identify(turn.frames, strictness).await;
            let SpeakerMatch::Person(person) = matched else {
                return count.max(1);
            };
            if *first_speaker.get_or_insert_with(|| person.clone()) != person {
                return count;
            }
        }
        turns.len()
    }

    async fn on_next_words_waiting(&self) {
        self.link.next_words_waiting.store(true, Ordering::SeqCst);
    }

    async fn on_push_to_talk_pressed(&self) -> bool {
        // The open turn's assistant, else the open conversation's, else the one the device
        // chose (decisions 1980 and 2242).
        let open = {
            let mut summoner = self.summoner.lock().unwrap();
            // A conversation that is due to close does not count as open.
            summoner.tick();
            summoner
                .assistant(&self.device)
                .or_else(|| summoner.open_conversation_assistant(&self.device))
                .cloned()
        };
        let assistant = open.unwrap_or_else(|| self.assistant_of_held_key());
        {
            let mut summoner = self.summoner.lock().unwrap();
            // Read under the summoner lock, where the close sets it.
            if self.link.is_closed() {
                return false;
            }
            if !summoner.on_push_to_talk_pressed(&self.device, assistant.clone()) {
                return false;
            }
            // Set before the lock is let go, so no late end of an answer starts a timer.
            *self.link.push_to_talk_assistant.lock().unwrap() = Some(assistant);
        }
        self.link.cancel_listen_timer();
        true
    }

    async fn on_push_to_talk_listening(&self, cut_answer_ends_later: bool) {
        let Some(assistant) = self.link.push_to_talk_assistant.lock().unwrap().clone() else {
            return;
        };
        // The device is not told here: frames of the reply may still be on their way to it,
        // and a stop that overtakes them would have them played after it.
        let mut summoner = self.summoner.lock().unwrap();
        if self.link.is_closed() {
            return;
        }
        // The cut answer's end, when it comes, leaves the new turn alone.
        if cut_answer_ends_later {
            self.link.mark_talked_over_early();
        }
        summoner.on_push_to_talk_listening(&self.device, assistant);
    }

    async fn on_push_to_talk_ended(&self, cancelled: bool) {
        *self.link.push_to_talk_assistant.lock().unwrap() = None;
        let stopped_listening = {
            let mut summoner = self.summoner.lock().unwrap();
            if self.link.is_closed() {
                return;
            }
            let was_listening = summoner.state(&self.device) == SummoningState::Listening;
            summoner.on_push_to_talk_ended(&self.device, cancelled);
            was_listening && summoner.state(&self.device) != SummoningState::Listening
        };
        if stopped_listening {
            self.link.take_wake_utterance();
        }
    }

    async fn check(&self, heard_text: &str, utterance: &[AudioFrame]) -> SummonVerdict {
        let calls_before = self.calls_started();
        self.check_words(heard_text, utterance, calls_before).await
    }
}

impl SummonerCheck {
    fn calls_started(&self) -> u64 {
        self.summoner.lock().unwrap().calls_started(&self.device)
    }

    /// See [`Self::take_request`] for `calls_before`.
    async fn check_words(
        &self,
        heard_text: &str,
        utterance: &[AudioFrame],
        calls_before: u64,
    ) -> SummonVerdict {
        // An old session after a reconnect: its late words must not wake or move the device.
        if self.link.is_closed_locked() {
            return SummonVerdict::NotForAssistant;
        }
        if is_stop_word(heard_text) {
            if self.state_now() == SummoningState::Listening {
                // The summoner ignores a stop word while it listens, so this turn is no
                // request: the wait goes on, and ends at once when its time is over.
                self.link.turn_ended_without_request();
            }
            self.link.stop_word();
            return SummonVerdict::NotForAssistant;
        }
        if self.state_now() == SummoningState::Listening {
            // A request was said: the lone-wake wait is over.
            self.link.cancel_listen_timer();
        }
        match self.state_now() {
            // Nobody called the device: only the wake phrase makes the speech a request.
            // In a follow-up it goes first too: the person may mean another assistant, or
            // another device that heard it better.
            SummoningState::Idle | SummoningState::FollowUp
                if let Some(found) = self.wake_phrase_in(heard_text) =>
            {
                self.wake(found, heard_text, utterance, calls_before).await
            }
            SummoningState::Idle => {
                self.note_nearly_heard(heard_text);
                SummonVerdict::NotForAssistant
            }
            // The wake phrase came alone, or the person talked over the answer: the
            // whole text is the request.
            SummoningState::Listening => {
                self.match_wake_word_over_answer(heard_text);
                self.take_request(
                    heard_text.to_string(),
                    utterance,
                    self.wake_share(heard_text),
                    calls_before,
                )
                .await
            }
            // Speech in a follow-up window is a request without the wake phrase.
            SummoningState::FollowUp => {
                self.summoner.lock().unwrap().on_speech(&self.device);
                if self.state_now() == SummoningState::Listening {
                    self.take_request(
                        heard_text.to_string(),
                        utterance,
                        self.wake_share(heard_text),
                        calls_before,
                    )
                    .await
                } else {
                    SummonVerdict::NotForAssistant
                }
            }
            // The loop heard a request over the answer, but the device's stop report is not
            // in yet, so the summoner still speaks: this is the talk-over, then the request.
            SummoningState::Speaking => {
                self.summoner.lock().unwrap().on_talked_over(&self.device);
                self.link.mark_talked_over_early();
                self.match_wake_word_over_answer(heard_text);
                self.take_request(
                    heard_text.to_string(),
                    utterance,
                    self.wake_share(heard_text),
                    calls_before,
                )
                .await
            }
            // Busy with another turn, or choosing, refusing or ringing.
            _ => SummonVerdict::NotForAssistant,
        }
    }
}

/// How often the summoner is looked at while something waits for it.
const TICK_EVERY: Duration = Duration::from_millis(20);

/// How many looks make up the longest wait for the choosing round, about 500 ms.
const CHOICE_TICKS: u32 = 25;

/// How many looks make up the longest wait for the speaker match: the summoner's 2 s
/// time-out and a margin.
const SPEAKER_WAIT_TICKS: u32 = 150;

/// How often an answer that ended during the speaker match looks at the summoner.
const THINKING_POLL_EVERY: Duration = Duration::from_millis(50);

/// How many looks make up the longest wait: the speaker wait of 2 s and a second.
const THINKING_POLLS: u32 = 60;

/// The sink of one device. It tells the summoner's state to the device in place of the
/// voice loop's `Listening`, drops a state the device already has, and hears whether the
/// answer asked to keep listening.
pub struct DeviceStateSink {
    device: DeviceId,
    inner: Arc<dyn VoiceSink>,
    summoner: Arc<Mutex<Summoner>>,
    /// What the device was last told: the state and whether it is muted.
    last_sent: Mutex<(DeviceState, bool)>,
    /// The assistant that speaks the answer or announcement started last.
    answering: Mutex<Option<AssistantId>>,
    /// The line of the assistant's words sent last, and whose words they are: what is still
    /// to come of a cut answer keeps its name when the next answer has started.
    named_line: Mutex<Option<(u32, Option<AssistantId>)>>,
    /// The answer carried the `listen` tag.
    listen_heard: AtomicBool,
    /// The answer carried the `end` tag.
    end_heard: AtomicBool,
    /// The answer carried the `converse` tag.
    converse_heard: AtomicBool,
    /// The answer in the loop is the fixed refusal. The loop does not finish an answer
    /// when its speech fails, but it does go back to listening: that ends the refusal.
    refusal_answering: AtomicBool,
    /// The call ended and `voice.closed` went out: nothing is sent after it. It is never
    /// cleared, and it is held while a message is sent, so nothing passes after the close.
    closed: Mutex<bool>,
    /// The sink the session sends through, set once the tags are attached.
    upper: OnceLock<Arc<dyn VoiceSink>>,
}

impl DeviceStateSink {
    /// Wrap the device's sink. The device starts Idle, so Idle is not sent again.
    pub fn new(
        device: DeviceId,
        inner: Arc<dyn VoiceSink>,
        summoner: Arc<Mutex<Summoner>>,
    ) -> Self {
        Self {
            device,
            inner,
            summoner,
            last_sent: Mutex::new((DeviceState::Idle, false)),
            answering: Mutex::new(None),
            named_line: Mutex::new(None),
            listen_heard: AtomicBool::new(false),
            end_heard: AtomicBool::new(false),
            converse_heard: AtomicBool::new(false),
            refusal_answering: AtomicBool::new(false),
            closed: Mutex::new(false),
            upper: OnceLock::new(),
        }
    }

    /// The words that follow are this assistant's.
    fn begin_answer_of(&self, assistant: &AssistantId) {
        *self.answering.lock().unwrap() = Some(assistant.clone());
    }

    /// The assistant a spoken line belongs to: the one that was spoken to, or that speaks.
    fn assistant_of_line(&self, text: &VoiceText) -> Option<AssistantId> {
        if text.from != LineSpeaker::Assistant {
            let summoner = self.summoner.lock().unwrap();
            return summoner.assistant(&self.device).cloned();
        }
        let mut named = self.named_line.lock().unwrap();
        match &*named {
            Some((line, assistant)) if *line == text.line => assistant.clone(),
            _ => {
                let assistant = self.answering.lock().unwrap().clone();
                *named = Some((text.line, assistant.clone()));
                assistant
            }
        }
    }

    /// The loop was handed the fixed refusal as the answer, and has not finished it.
    fn begin_refusal_answer(&self) {
        self.refusal_answering.store(true, Ordering::SeqCst);
    }

    /// The refusal answer is over, or there is none.
    fn end_refusal_answer(&self) {
        self.refusal_answering.store(false, Ordering::SeqCst);
    }

    /// Whether the loop's answer is the refusal. Forgets it.
    fn take_refusal_answer(&self) -> bool {
        self.refusal_answering.swap(false, Ordering::SeqCst)
    }
    /// The sink that sends through this one, used to say where the device is now.
    fn set_upper(&self, upper: Arc<dyn VoiceSink>) {
        let _ = self.upper.set(upper);
    }

    /// What the answer asked for with its tags. Forgets it. An answer that ends the
    /// conversation asks nothing.
    fn take_after_answer(&self) -> AfterAnswer {
        let listen = self.listen_heard.swap(false, Ordering::SeqCst);
        if self.end_heard.swap(false, Ordering::SeqCst) {
            AfterAnswer::EndConversation
        } else if listen {
            AfterAnswer::KeepListening
        } else {
            AfterAnswer::AsSet
        }
    }

    /// Whether the person asked for a conversation that listens on. Forgets it.
    fn take_converse_heard(&self) -> bool {
        self.converse_heard.swap(false, Ordering::SeqCst)
    }

    /// Tell the device the summoner's state, when the device does not have it yet.
    fn refresh(&self) {
        let Some(upper) = self.upper.get() else {
            return;
        };
        let message = VoiceState {
            state: DeviceState::Listening,
            muted: false, // the real flag is set in `send`
            notification_arrived: false,
        };
        // The id is given by the sink the tags made.
        if let Ok(envelope) = Envelope::new(MessageId(0), &message) {
            upper.send(envelope);
        }
    }

    /// Tell the device something, through the sink the tags made. Nothing is sent after
    /// the close.
    fn send_message<M: Message>(&self, message: &M) {
        let Some(upper) = self.upper.get() else {
            return;
        };
        if let Ok(envelope) = Envelope::new(MessageId(0), message) {
            upper.send(envelope);
        }
    }

    /// Tell the device the mute, with the state it was last told.
    fn refresh_muted(&self) {
        let Some(upper) = self.upper.get() else {
            return;
        };
        let (state, _) = *self.last_sent.lock().unwrap();
        let message = VoiceState {
            state,
            muted: false, // the real flag is set in `send`
            notification_arrived: false,
        };
        if let Ok(envelope) = Envelope::new(MessageId(0), &message) {
            upper.send(envelope);
        }
    }

    /// Tell the device the conversation has closed. The session goes on: it listens for the
    /// next wake word. A device that was woken meanwhile is told so again after it.
    fn tell_conversation_closed(&self) {
        self.refresh();
        {
            let closed = self.closed.lock().unwrap();
            if *closed {
                return;
            }
            if let Ok(envelope) = Envelope::new(MessageId(0), &Closed {}) {
                self.inner.send(envelope);
            }
        }
        if self.device_state() != DeviceState::Idle {
            self.last_sent.lock().unwrap().0 = DeviceState::Idle;
            self.refresh();
        }
    }

    /// Tell the device the call was ended. Nothing is sent after it, by this
    /// session's loop or by anything else. It answers the `call.start` of a call it ends.
    fn send_closed(&self, call_start: Option<MessageId>) {
        let mut closed = self.closed.lock().unwrap();
        if *closed {
            return;
        }
        if let Ok(mut envelope) = Envelope::new(MessageId(0), &Closed {}) {
            envelope.re = call_start;
            self.inner.send(envelope);
        }
        *closed = true;
    }

    /// The state the device shows for the summoner's state.
    fn device_state(&self) -> DeviceState {
        shown_state(self.summoner.lock().unwrap().state(&self.device))
    }
}

/// The state a device shows for a state of the summoner.
fn shown_state(state: SummoningState) -> DeviceState {
    match state {
        // Before the round ends the device is not yet called.
        SummoningState::Idle | SummoningState::ChoosingDevice => DeviceState::Idle,
        SummoningState::Listening => DeviceState::Listening,
        SummoningState::Refusing => DeviceState::Refusing,
        SummoningState::Thinking => DeviceState::Thinking,
        SummoningState::Speaking => DeviceState::Speaking,
        SummoningState::FollowUp => DeviceState::FollowUp,
        SummoningState::Ringing => DeviceState::Ringing,
    }
}

impl VoiceSink for DeviceStateSink {
    fn send_binary(&self, bytes: Vec<u8>) {
        let closed = self.closed.lock().unwrap();
        if !*closed {
            self.inner.send_binary(bytes);
        }
    }

    fn send(&self, mut envelope: Envelope) {
        // Held to the end, so a send in progress is finished before the close goes out.
        let closed = self.closed.lock().unwrap();
        if *closed {
            return;
        }
        if envelope.kind == TagEvent::TYPE {
            if let Some(Ok(event)) = envelope.decode::<TagEvent>() {
                match event.tag.as_str() {
                    "listen" => self.listen_heard.store(true, Ordering::SeqCst),
                    "end" => self.end_heard.store(true, Ordering::SeqCst),
                    "converse" => self.converse_heard.store(true, Ordering::SeqCst),
                    _ => {}
                }
            }
        } else if envelope.kind == VoiceText::TYPE
            && let Some(Ok(mut text)) = envelope.decode::<VoiceText>()
        {
            text.assistant = self.assistant_of_line(&text);
            if let Ok(body) = serde_json::to_value(&text) {
                envelope.body = body;
            }
        } else if envelope.kind == VoiceState::TYPE
            && let Some(Ok(mut message)) = envelope.decode::<VoiceState>()
        {
            // The loop says Listening whenever it listens, also to speech that is not for
            // the assistant. The summoner knows what the device does.
            if message.state == DeviceState::Listening {
                // Back to listening with the refusal answer not finished: its speech
                // failed or it was cut. The refusal is over and the device goes Idle.
                if self.refusal_answering.swap(false, Ordering::SeqCst) {
                    let mut summoner = self.summoner.lock().unwrap();
                    summoner.on_refusal_spoken(&self.device);
                }
                // Speaking or Thinking here is only the summoner being behind: the loop
                // stops the speech (a talk-over) and the summoner learns it later. The
                // device must hear Listening, which is how it is told to stop speaking.
                message.state = match self.device_state() {
                    DeviceState::Speaking | DeviceState::Thinking => DeviceState::Listening,
                    other => other,
                };
            }
            message.muted = self.summoner.lock().unwrap().muted(&self.device);
            let mut last_sent = self.last_sent.lock().unwrap();
            let now = (message.state, message.muted);
            if *last_sent == now {
                return;
            }
            *last_sent = now;
            match serde_json::to_value(&message) {
                Ok(body) => envelope.body = body,
                Err(_) => return,
            }
        }
        self.inner.send(envelope);
    }
}

/// The words of a text, lowercase and without apostrophes as the wake matcher reads them,
/// each with the byte where it ends.
fn words_with_ends(text: &str) -> Vec<(String, usize)> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut end = 0;
    for (index, character) in text.char_indices() {
        if character.is_alphanumeric() {
            current.extend(character.to_lowercase());
            end = index + character.len_utf8();
        } else if character != '\'' && !current.is_empty() {
            words.push((std::mem::take(&mut current), end));
        }
    }
    if !current.is_empty() {
        words.push((current, end));
    }
    words
}

/// The text is only the word "stop", whatever its case and punctuation.
pub fn is_stop_word(text: &str) -> bool {
    let words = words_with_ends(text);
    words.len() == 1 && words[0].0 == "stop"
}

/// How much of what is spoken of a text comes before byte `end`, by its letters and digits.
fn share_up_to(text: &str, end: usize) -> f32 {
    let spoken = |part: &str| part.chars().filter(|c| c.is_alphanumeric()).count();
    let before = spoken(text.get(..end).unwrap_or_default());
    before as f32 / spoken(text).max(1) as f32
}

/// What follows the wake phrase that ends at byte `end`, without the punctuation and space
/// after it.
fn text_after(text: &str, end: usize) -> String {
    text.get(end..)
        .unwrap_or_default()
        .trim_start_matches(|character: char| !character.is_alphanumeric())
        .trim_end()
        .to_string()
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::Timestamp;

    use super::*;
    use crate::assistants::{AssistantWakePhrase, NewAssistant};
    use crate::summoning::{
        HeardBest, SummoningLog, SummoningLogEntry, SummoningReason, SummoningSettings,
    };

    struct NoLog;

    impl SummoningLog for NoLog {
        fn record(&self, _entry: SummoningLogEntry) {}
    }

    /// A clock that runs on its own, so the choosing round ends while the check waits.
    struct RunningClock(std::time::Instant);

    impl Clock for RunningClock {
        fn now(&self) -> Timestamp {
            Timestamp(1_000 + self.monotonic_ms() as i64)
        }

        fn monotonic_ms(&self) -> u64 {
            self.0.elapsed().as_millis() as u64
        }
    }

    /// What reached the device.
    #[derive(Default)]
    struct Sent(Mutex<Vec<Envelope>>);

    impl VoiceSink for Sent {
        fn send_binary(&self, _bytes: Vec<u8>) {}

        fn send(&self, envelope: Envelope) {
            self.0.lock().unwrap().push(envelope);
        }
    }

    impl Sent {
        fn states(&self) -> Vec<DeviceState> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .filter_map(|envelope| envelope.decode::<VoiceState>())
                .map(|message| message.unwrap().state)
                .collect()
        }
    }

    fn state_message(state: DeviceState) -> Envelope {
        Envelope::new(
            MessageId(1),
            &VoiceState {
                state,
                muted: false,
                notification_arrived: false,
            },
        )
        .unwrap()
    }

    fn kitchen() -> DeviceId {
        DeviceId("kitchen".into())
    }

    fn rig() -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        Arc<DeviceStateSink>,
        Arc<Sent>,
    ) {
        rig_with_log(Arc::new(NoLog))
    }

    /// The check of Ian's own device, which recognises every voice as Ian's.
    fn rig_with_log(
        log: Arc<dyn SummoningLog>,
    ) -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        Arc<DeviceStateSink>,
        Arc<Sent>,
    ) {
        let (check, summoner, state_sink, sent) =
            rig_without_voices(Some(PersonId("ian".into())), log);
        enrol_voiceprint(&check, "ian");
        let database = check.link().database.clone();
        let check = check.with_household_speakers(HouseholdSpeakers {
            enrolment: Enrolment::new(
                Arc::new(DatabaseVoiceStore::new(database.clone())),
                Arc::new(heem_core::fakes::FakeSpeakerMatcher::of_first_enrolled()),
            ),
            turns: Arc::new(TurnSpeakers::new()),
            connection: CONNECTION,
            database,
        });
        (check, summoner, state_sink, sent)
    }

    fn check_for_assistant_with_wake_phrase() -> (SummonerCheck, Arc<Mutex<Summoner>>) {
        let (check, summoner, _, _) = rig();
        (check, summoner)
    }

    fn rig_with_owner(
        owner: Option<PersonId>,
    ) -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        Arc<DeviceStateSink>,
        Arc<Sent>,
    ) {
        rig_without_voices(owner, Arc::new(NoLog))
    }

    fn rig_without_voices(
        owner: Option<PersonId>,
        log: Arc<dyn SummoningLog>,
    ) -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        Arc<DeviceStateSink>,
        Arc<Sent>,
    ) {
        let clock = Arc::new(RunningClock(std::time::Instant::now()));
        let database = Database::open_in_memory().unwrap();
        let assistants = Arc::new(AssistantStore::new(database.clone(), clock.clone()));
        let mut new = NewAssistant::default_household("Jeff", "openrouter", "model");
        new.wake_phrases.push(AssistantWakePhrase {
            phrase: "hey jeff".into(),
            other_spellings: Vec::new(),
        });
        let made = assistants.create(new).unwrap();
        let summoner = Arc::new(Mutex::new(Summoner::new(
            SummoningSettings::default(),
            clock,
            log,
            Box::new(HeardBest),
        )));
        let sent = Arc::new(Sent::default());
        let state_sink = Arc::new(DeviceStateSink::new(
            kitchen(),
            sent.clone(),
            summoner.clone(),
        ));
        // The sink the session sends through is the state sink itself here.
        state_sink.set_upper(state_sink.clone());
        let check = SummonerCheck::new(
            kitchen(),
            made.id,
            assistants,
            database,
            summoner.clone(),
            Arc::new(RwLock::new(WakeSensitivity::new(0.8))),
            SpeakerOfRequest {
                owner,
                policy: GuestPolicy {
                    guest_assistant: true,
                    guests_allowed_on_device: true,
                    guests_allowed_in_household: true,
                },
            },
            state_sink.clone(),
        );
        (check, summoner, state_sink, sent)
    }

    /// Store the listening time of the check's own assistant.
    fn set_listening_window(check: &SummonerCheck, milliseconds: i64) {
        check
            .link()
            .database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO assistant_listening_windows (assistant_id, listen_after_wake_ms)
                     VALUES (?1, ?2)",
                    rusqlite::params![check.assistant.0, milliseconds],
                )
            })
            .unwrap();
    }

    fn for_assistant(text: &str) -> SummonVerdict {
        SummonVerdict::ForAssistant {
            request_text: text.into(),
        }
    }

    fn end_turn(summoner: &Mutex<Summoner>, outcome: AnswerOutcome, keep_listening: bool) {
        let after = if keep_listening {
            AfterAnswer::KeepListening
        } else {
            AfterAnswer::AsSet
        };
        end_turn_in_summoner(summoner, &kitchen(), &outcome, after, false);
    }

    fn completed() -> AnswerOutcome {
        AnswerOutcome::Completed {
            answer_text: "it is noon".into(),
        }
    }

    fn state_of(summoner: &Mutex<Summoner>) -> SummoningState {
        summoner.lock().unwrap().state(&kitchen())
    }

    fn answer_ready(summoner: &Mutex<Summoner>) {
        let policy = GuestPolicy {
            guest_assistant: true,
            guests_allowed_on_device: true,
            guests_allowed_in_household: true,
        };
        summoner
            .lock()
            .unwrap()
            .on_answer_ready(&kitchen(), &policy);
    }

    #[tokio::test]
    async fn the_wake_phrase_alone_makes_the_next_speech_the_request() {
        let (check, summoner, _, _) = rig();
        assert_eq!(
            check.check("Hey Jeff", &[]).await,
            SummonVerdict::NotForAssistant
        );
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        assert_eq!(
            check.check("what time is it", &[]).await,
            for_assistant("what time is it")
        );
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
    }

    #[tokio::test]
    async fn after_the_answer_the_device_is_idle_and_needs_the_wake_phrase_again() {
        let (check, summoner, _, _) = rig();
        assert_eq!(
            check.check("Hey Jeff what time is it", &[]).await,
            for_assistant("what time is it")
        );
        answer_ready(&summoner);
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        end_turn(&summoner, completed(), false);
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert_eq!(
            check.check("what time is it", &[]).await,
            SummonVerdict::NotForAssistant
        );
    }

    #[tokio::test]
    async fn talking_over_the_answer_makes_the_next_speech_the_request() {
        let (check, summoner, _, _) = rig();
        check.check("Hey Jeff what time is it", &[]).await;
        answer_ready(&summoner);
        end_turn(
            &summoner,
            AnswerOutcome::Interrupted {
                heard_text: "it is".into(),
            },
            false,
        );
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        assert_eq!(
            check.check("and tomorrow", &[]).await,
            for_assistant("and tomorrow")
        );
    }

    #[tokio::test]
    async fn an_answer_that_asks_to_keep_listening_opens_a_follow_up() {
        let (check, summoner, _, _) = rig();
        check.check("Hey Jeff what time is it", &[]).await;
        answer_ready(&summoner);
        end_turn(&summoner, completed(), true);
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        assert_eq!(check.check("yes", &[]).await, for_assistant("yes"));
    }

    #[test]
    fn the_first_listening_of_the_loop_sends_nothing_and_a_listen_tag_is_heard() {
        let (_, summoner, state_sink, sent) = rig();
        state_sink.send(state_message(DeviceState::Listening));
        assert!(sent.states().is_empty());
        // The summoner is in FollowUp: the loop's Listening shows that instead.
        summoner.lock().unwrap().on_typed(
            &kitchen(),
            AssistantId("jeff".into()),
            crate::summoning::Speaker::Guest,
        );
        answer_ready(&summoner);
        end_turn(&summoner, completed(), true);
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        state_sink.send(state_message(DeviceState::Listening));
        state_sink.send(state_message(DeviceState::Listening));
        assert_eq!(sent.states(), vec![DeviceState::FollowUp]);
        let listen = Envelope::new(
            MessageId(2),
            &TagEvent {
                tag: "listen".into(),
                value: None,
                moment: heem_protocol::character::TagMoment::AfterAnswer,
            },
        )
        .unwrap();
        state_sink.send(listen);
        assert_eq!(state_sink.take_after_answer(), AfterAnswer::KeepListening);
        assert_eq!(state_sink.take_after_answer(), AfterAnswer::AsSet);
    }

    #[tokio::test]
    async fn speech_without_the_wake_phrase_is_not_for_the_assistant() {
        let (check, _) = check_for_assistant_with_wake_phrase();
        assert_eq!(
            check.check("what time is it", &[]).await,
            SummonVerdict::NotForAssistant
        );
    }

    #[tokio::test]
    async fn the_wake_phrase_is_stripped_from_the_request() {
        let (check, _) = check_for_assistant_with_wake_phrase();
        assert_eq!(
            check.check("Hey Jeff, what time is it?", &[]).await,
            SummonVerdict::ForAssistant {
                request_text: "what time is it?".into()
            }
        );
    }

    #[derive(Default)]
    struct RecordingLog(Mutex<Vec<SummoningLogEntry>>);

    impl SummoningLog for RecordingLog {
        fn record(&self, entry: SummoningLogEntry) {
            self.0.lock().unwrap().push(entry);
        }
    }

    #[test]
    fn a_stored_figure_gives_its_tags_where_the_device_shows_it_live() {
        let figure = AssistantFigure {
            figure_id: "bee".into(),
            choices: Default::default(),
        };
        let section = |figure: Option<&AssistantFigure>, character: Option<CharacterView>| {
            let capabilities = Capabilities {
                character,
                ..Capabilities::default()
            };
            tag_offer_for(figure, &capabilities, true).prompt_section()
        };
        let live = section(Some(&figure), Some(CharacterView::Live));
        assert!(live.contains("[[buzz]]"));
        assert!(live.contains("small character"));
        // No figure, no character on the device, or a picture that cannot act: only the
        // tags that work without a figure.
        for without in [
            section(None, Some(CharacterView::Live)),
            section(Some(&figure), None),
            section(Some(&figure), Some(CharacterView::Still)),
        ] {
            assert!(!without.contains("[[buzz]]"));
            assert!(!without.contains("small character"));
            assert!(without.contains("[[listen]]"));
            assert!(without.contains("[[pause:ms]]"));
        }
    }

    #[tokio::test]
    async fn a_lone_wake_word_ends_idle_with_a_false_wake() {
        let log = Arc::new(RecordingLog::default());
        let (check, summoner, _, sent) = rig_with_log(log.clone());
        set_listening_window(&check, 30);
        assert_eq!(
            check.check("Hey Jeff", &[]).await,
            SummonVerdict::NotForAssistant
        );
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert!(
            log.0
                .lock()
                .unwrap()
                .iter()
                .any(|entry| entry.reason == SummoningReason::FalseWake)
        );
        assert_eq!(sent.states().last(), Some(&DeviceState::Idle));
    }

    #[tokio::test]
    async fn a_stop_word_while_listening_still_ends_the_lone_wake() {
        let log = Arc::new(RecordingLog::default());
        let (check, summoner, _, _) = rig_with_log(log.clone());
        set_listening_window(&check, 30);
        check.check("Hey Jeff", &[]).await;
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        assert_eq!(
            check.check("stop", &[]).await,
            SummonVerdict::NotForAssistant
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert!(
            log.0
                .lock()
                .unwrap()
                .iter()
                .any(|entry| entry.reason == SummoningReason::FalseWake)
        );
    }

    #[tokio::test]
    async fn a_request_still_being_said_outlives_the_listen_time() {
        let log = Arc::new(RecordingLog::default());
        let (check, summoner, _, _) = rig_with_log(log.clone());
        set_listening_window(&check, 30);
        assert_eq!(
            check.check("Hey Jeff", &[]).await,
            SummonVerdict::NotForAssistant
        );
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        check.on_speech_started().await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        assert!(
            !log.0
                .lock()
                .unwrap()
                .iter()
                .any(|entry| entry.reason == SummoningReason::FalseWake)
        );
        assert_eq!(
            check.check("what time", &[]).await,
            for_assistant("what time")
        );
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
    }

    #[tokio::test]
    async fn a_breath_after_the_listen_time_ends_as_a_false_wake() {
        let log = Arc::new(RecordingLog::default());
        let (check, summoner, _, _) = rig_with_log(log.clone());
        set_listening_window(&check, 30);
        check.check("Hey Jeff", &[]).await;
        check.on_speech_started().await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        check.on_turn_without_words().await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert!(
            log.0
                .lock()
                .unwrap()
                .iter()
                .any(|entry| entry.reason == SummoningReason::FalseWake)
        );
    }

    #[tokio::test]
    async fn endless_noise_after_a_lone_wake_ends_after_the_longest_utterance() {
        let log = Arc::new(RecordingLog::default());
        let (check, summoner, _, _) = rig_with_log(log.clone());
        set_listening_window(&check, 30);
        // The rig runs on real time, so the 30 s cap is shortened for the test.
        check
            .link()
            .lone_wake
            .lock()
            .unwrap()
            .set_longest_speech(Duration::from_millis(400));
        check.check("Hey Jeff", &[]).await;
        check.on_speech_started().await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert!(
            log.0
                .lock()
                .unwrap()
                .iter()
                .any(|entry| entry.reason == SummoningReason::FalseWake)
        );
    }

    #[tokio::test]
    async fn a_request_after_the_wake_word_is_not_cut_by_the_time_out() {
        let (check, summoner, _, _) = rig();
        set_listening_window(&check, 30);
        check.check("Hey Jeff", &[]).await;
        assert_eq!(
            check.check("what time", &[]).await,
            for_assistant("what time")
        );
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
    }

    #[tokio::test]
    async fn a_stop_word_while_speaking_ends_idle_not_listening() {
        let (check, summoner, _, sent) = rig();
        check.check("Hey Jeff what time is it", &[]).await;
        answer_ready(&summoner);
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        check.on_stop_word().await;
        // The loop then tells the assistant the answer was interrupted.
        end_turn(
            &summoner,
            AnswerOutcome::Interrupted {
                heard_text: "it is".into(),
            },
            false,
        );
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert_ne!(sent.states().last(), Some(&DeviceState::Listening));
    }

    #[tokio::test]
    async fn a_talk_over_listening_is_sent_while_the_summoner_still_speaks() {
        let (check, summoner, state_sink, sent) = rig();
        check.check("Hey Jeff what time is it", &[]).await;
        answer_ready(&summoner);
        state_sink.send(state_message(DeviceState::Speaking));
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        // The loop cut the speech and says Listening; the summoner is behind.
        state_sink.send(state_message(DeviceState::Listening));
        assert_eq!(sent.states().last(), Some(&DeviceState::Listening));
        assert!(!sent.states().contains(&DeviceState::Thinking));
    }

    #[tokio::test]
    async fn the_stop_word_is_never_for_the_assistant() {
        let (check, summoner) = check_for_assistant_with_wake_phrase();
        assert_eq!(
            check.check("Stop.", &[]).await,
            SummonVerdict::NotForAssistant
        );
        // The summoner heard it: the device is still idle, and nothing was answered.
        let state = summoner.lock().unwrap().state(&DeviceId("kitchen".into()));
        assert_eq!(state, SummoningState::Idle);
    }

    #[tokio::test]
    async fn an_answer_that_ends_while_the_speaker_is_matched_still_ends_idle() {
        // A household device: nobody is matched, so the answer waits.
        let (check, summoner, _, _) = rig_with_owner(None);
        summoner
            .lock()
            .unwrap()
            .set_speaker_wait(&kitchen(), Some(100));
        assert_eq!(
            check.check("Hey Jeff what time is it", &[]).await,
            for_assistant("what time is it")
        );
        answer_ready(&summoner);
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
        // The whole answer was spoken before the match came.
        check
            .link()
            .end_turn_when_ready(false, AfterAnswer::AsSet)
            .await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert_eq!(
            check.check("Hey Jeff and tomorrow", &[]).await,
            for_assistant("and tomorrow")
        );
    }

    /// A matcher that gives its matches one after the other.
    struct SequenceMatcher(Mutex<std::collections::VecDeque<SpeakerMatch>>);

    #[async_trait::async_trait]
    impl SpeakerMatcher for SequenceMatcher {
        async fn enrol(
            &self,
            _person: &PersonId,
            _recordings: Vec<Vec<AudioFrame>>,
        ) -> Result<heem_core::ports::speaker_match::Voiceprint, PortError> {
            Err(PortError::unavailable("not used"))
        }

        async fn identify(
            &self,
            _utterance: &[AudioFrame],
            _enrolled: &[heem_core::ports::speaker_match::Voiceprint],
            _strictness: f32,
        ) -> Result<SpeakerMatch, PortError> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(SpeakerMatch::Unrecognised))
        }
    }

    const CONNECTION: ConnectionId = 3;

    /// The check of a household device, with a matcher that gives `matches` in turn.
    #[allow(clippy::type_complexity)]
    fn household_rig(
        matches: Vec<SpeakerMatch>,
    ) -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        Arc<DeviceStateSink>,
        Arc<Sent>,
        Arc<TurnSpeakers>,
    ) {
        voices_rig(None, matches)
    }

    /// The same for a device of `owner`, or of the household.
    #[allow(clippy::type_complexity)]
    fn voices_rig(
        owner: Option<PersonId>,
        matches: Vec<SpeakerMatch>,
    ) -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        Arc<DeviceStateSink>,
        Arc<Sent>,
        Arc<TurnSpeakers>,
    ) {
        rig_with_matcher(owner, Arc::new(SequenceMatcher(Mutex::new(matches.into()))))
    }

    #[allow(clippy::type_complexity)]
    fn rig_with_matcher(
        owner: Option<PersonId>,
        matcher: Arc<dyn SpeakerMatcher>,
    ) -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        Arc<DeviceStateSink>,
        Arc<Sent>,
        Arc<TurnSpeakers>,
    ) {
        let (check, summoner, state_sink, sent) = rig_with_owner(owner);
        let database = check.link().database.clone();
        let turns = Arc::new(TurnSpeakers::new());
        let check = check.with_household_speakers(HouseholdSpeakers {
            enrolment: Enrolment::new(Arc::new(DatabaseVoiceStore::new(database.clone())), matcher),
            turns: turns.clone(),
            connection: CONNECTION,
            database,
        });
        (check, summoner, state_sink, sent, turns)
    }

    /// Store a voiceprint for a person, so a match of them is believed.
    fn enrol_voiceprint(check: &SummonerCheck, person: &str) {
        check
            .link()
            .database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO voiceprints (person_id, voiceprint_bytes) VALUES (?1, x'01')",
                    [person],
                )
            })
            .unwrap();
    }

    fn identity_of(database: &Database) -> Identity {
        Identity::new(
            database.clone(),
            Arc::new(RunningClock(std::time::Instant::now())),
        )
    }

    /// Ana lives here, and her voice is enrolled.
    fn ana_lives_here(check: &SummonerCheck, role: &str) {
        enrol_voiceprint(check, "ana");
        ana_is_a_member(check, role);
    }

    /// Ana lives here, and no voice of hers is recorded.
    fn ana_is_a_member(check: &SummonerCheck, role: &str) {
        check
            .link()
            .database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO people (person_id, email, role, invited_at)
                     VALUES ('ana', 'ana@example.org', ?1, 1)",
                    [role],
                )
            })
            .unwrap();
    }

    /// The check's assistant answers members only.
    fn members_only(check: &SummonerCheck) {
        check
            .link()
            .database
            .with(|connection| connection.execute("UPDATE assistants SET serves_guests = 0", []))
            .unwrap();
    }

    /// Whose conversations are stored, oldest first. `None` is the guests'.
    fn stored_speakers(check: &SummonerCheck) -> Vec<Option<String>> {
        check
            .link()
            .database
            .with(|connection| {
                connection
                    .prepare("SELECT person_id FROM conversations ORDER BY rowid")?
                    .query_map([], |row| row.get(0))?
                    .collect()
            })
            .unwrap()
    }

    /// A model that gives this many short answers.
    fn answering(count: usize) -> Arc<heem_core::fakes::ScriptedAiProvider> {
        use heem_core::ports::ai::{AiEvent, StopReason};
        let answer = vec![
            AiEvent::Text("It is noon.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ];
        Arc::new(heem_core::fakes::ScriptedAiProvider::new(vec![
            answer;
            count
        ]))
    }

    /// Say something to the assistant, and give the whole answer.
    async fn ask(check: &SummonerCheck, side: &ConversationVoiceAssistant, text: &str) -> String {
        let SummonVerdict::ForAssistant { request_text } = check.check(text, &[]).await else {
            panic!("{text} is for the assistant");
        };
        let start = side.answer(request_text).await.unwrap();
        let pieces: Vec<String> = futures::StreamExt::collect(start.pieces).await;
        let answer_text = pieces.concat();
        side.finish(AnswerOutcome::Completed {
            answer_text: answer_text.clone(),
        })
        .await;
        answer_text
    }

    fn ana() -> SpeakerMatch {
        SpeakerMatch::Person(PersonId("ana".into()))
    }

    #[tokio::test]
    async fn in_a_continuous_conversation_an_unknown_voice_gets_nothing_of_the_person_before() {
        let (check, summoner, state_sink, sent, turns) =
            household_rig(vec![ana(), SpeakerMatch::Unrecognised, ana()]);
        ana_lives_here(&check, "admin");
        check
            .settings
            .put_value(
                &SettingOwner::Household,
                CONVERSATION_MODE,
                &serde_json::json!(CONTINUOUS_CONVERSATION),
            )
            .unwrap();
        let (side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(3));
        let chip_of = || {
            let serial = summoner
                .lock()
                .unwrap()
                .open_conversation_serial(&kitchen())
                .unwrap();
            turns.person(&kitchen(), CONNECTION, serial)
        };
        let ana_id = PersonId("ana".into());

        ask(&check, &side, "Hey Jeff what time").await;
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        assert_eq!(chip_of(), Some(ana_id.clone()));

        // No wake word, another voice: a guest's own conversation, and her chip is gone, so
        // her cards cannot be answered either.
        ask(&check, &side, "and tomorrow").await;
        assert_eq!(chip_of(), None);
        // She speaks again: recognised afresh.
        ask(&check, &side, "and after that").await;
        assert_eq!(chip_of(), Some(ana_id));
        let mut speakers = stored_speakers(&check);
        speakers.sort();
        assert_eq!(speakers, vec![None, Some("ana".to_string())]);

        // The device is told the close, after its state.
        summoner.lock().unwrap().on_stop_word(&kitchen());
        state_sink.tell_conversation_closed();
        let sent = sent.0.lock().unwrap();
        assert!(sent.last().unwrap().decode::<Closed>().is_some());
    }

    #[test]
    fn a_devices_own_conversation_settings_win_over_the_households() {
        let (check, _, _, _) = rig();
        let settings = &check.settings;
        assert_eq!(
            conversation_rules_of(settings, &kitchen(), None, false),
            ConversationRules::default()
        );
        store_kitchen(&check);
        let put = |owner: &SettingOwner, key: &str, value: serde_json::Value| {
            settings.put_value(owner, key, &value).unwrap();
        };
        let device = SettingOwner::Device(kitchen());
        let household = SettingOwner::Household;
        put(&household, CONVERSATION_MODE, "continuous".into());
        put(&household, CONVERSATION_SILENCE_SECONDS, 60.into());
        // A device of one person follows the household's silence, never its mode.
        let mode_of =
            |voice_known| conversation_rules_of(settings, &kitchen(), voice_known, false).mode;
        assert_eq!(mode_of(None), ConversationMode::Continuous);
        assert_eq!(mode_of(Some(true)), ConversationMode::AssistantDecides);
        // Their own computer listens on until they turn it off there.
        let on_computer = || conversation_rules_of(settings, &kitchen(), Some(true), true);
        assert_eq!(on_computer().mode, ConversationMode::Continuous);
        assert!(on_computer().is_own_computer);
        // Its person turned it on: it holds only while their voice can be told.
        put(&device, CONVERSATION_MODE, "continuous".into());
        assert_eq!(mode_of(Some(true)), ConversationMode::Continuous);
        assert_eq!(mode_of(Some(false)), ConversationMode::AssistantDecides);

        put(&device, CONVERSATION_MODE, "assistant_decides".into());
        assert_eq!(on_computer().mode, ConversationMode::AssistantDecides);
        assert_eq!(
            conversation_rules_of(settings, &kitchen(), None, false),
            ConversationRules {
                silence_ms: 60_000,
                ..ConversationRules::default()
            }
        );
        put(&device, CONVERSATION_SILENCE_SECONDS, 10.into());
        assert_eq!(
            conversation_rules_of(settings, &kitchen(), None, false).silence_ms,
            10_000
        );
    }

    #[test]
    fn a_devices_own_turn_taking_numbers_win_over_the_households() {
        let (check, _, _, _) = rig();
        let settings = &check.settings;
        store_kitchen(&check);
        let now = || TurnTaking::of(settings, &kitchen());
        let numbers = |pause: u32| {
            serde_json::json!({
                "interruption_pause_after_ms": pause,
                "interruption_silence_reset_ms": 400,
                "interruption_resume_after_ms": 3000,
            })
        };
        assert_eq!(now().end_ms, 600);
        assert_eq!(now().interruption, InterruptionSettings::default());

        let put = |owner: &SettingOwner, key: &str, value: serde_json::Value| {
            settings.put_value(owner, key, &value).unwrap();
        };
        put(&SettingOwner::Household, TURN_END_SILENCE_MS, 1000.into());
        put(
            &SettingOwner::Household,
            INTERRUPTION_NUMBERS,
            numbers(1500),
        );
        assert_eq!(now().end_ms, 1000);
        assert_eq!(
            now().interruption,
            InterruptionSettings {
                interrupt_speech_ms: 1500,
                speech_gap_ms: 400,
                false_interruption_silence_ms: 3000,
            }
        );
        let device = SettingOwner::Device(kitchen());
        put(&device, TURN_END_SILENCE_MS, 800.into());
        put(&device, INTERRUPTION_NUMBERS, numbers(900));
        assert_eq!(now().end_ms, 800);
        assert_eq!(now().interruption.interrupt_speech_ms, 900);
    }

    /// The kitchen's device, for its own settings.
    fn store_kitchen(check: &SummonerCheck) {
        check
            .link()
            .database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO devices (device_id, device_kind, device_name, \
                     capabilities_json, credential_hash, registered_at) \
                     VALUES ('kitchen', 'household', 'kitchen', '{}', 'kitchen', 0)",
                    [],
                )
            })
            .unwrap();
    }

    #[tokio::test]
    async fn on_a_personal_device_that_listens_on_only_the_owners_voice_has_their_rights() {
        let bo = SpeakerMatch::Person(PersonId("bo".into()));
        let ana_id = PersonId("ana".into());
        let (check, summoner, state_sink, _, _) = voices_rig(
            Some(ana_id.clone()),
            vec![ana(), SpeakerMatch::Unrecognised, bo],
        );
        ana_lives_here(&check, "admin");
        store_kitchen(&check);
        check
            .settings
            .put_value(
                &SettingOwner::Device(kitchen()),
                CONVERSATION_MODE,
                &serde_json::json!(CONTINUOUS_CONVERSATION),
            )
            .unwrap();
        let (mut side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(3));
        side.origin.actor.person = Some(ana_id);

        ask(&check, &side, "Hey Jeff what time").await;
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        // A visitor, and another member: both are guests on Ana's phone.
        ask(&check, &side, "read my last email").await;
        ask(&check, &side, "and mine").await;
        let mut speakers = stored_speakers(&check);
        speakers.sort();
        assert_eq!(speakers, vec![None, Some("ana".to_string())]);
        let guest = side.origin_of(Some(&Speaker::Guest)).unwrap().actor;
        assert_eq!((guest.person, guest.role), (None, None));
    }

    #[tokio::test]
    async fn only_the_owners_voice_wakes_a_personal_device_and_others_are_no_guest() {
        let ana_id = PersonId("ana".into());
        let bo = SpeakerMatch::Person(PersonId("bo".into()));
        let (check, summoner, state_sink, _, _) = voices_rig(
            Some(ana_id.clone()),
            vec![SpeakerMatch::Unrecognised, bo, ana(), ana()],
        );
        ana_lives_here(&check, "admin");
        // The rig allows guests everywhere.
        let (mut side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(3));
        side.origin.actor.person = Some(ana_id.clone());

        // A visitor is asked to say it again, and then another member speaks. That is the
        // second miss: it is refused.
        assert_eq!(
            ask(&check, &side, "Hey Jeff read my last email").await,
            SAY_IT_AGAIN_SENTENCE
        );
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        assert_eq!(
            ask(&check, &side, "read my last email").await,
            VOICE_NOT_RECOGNISED_SENTENCE
        );
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert!(!summoner.lock().unwrap().conversation_open(&kitchen()));
        assert!(stored_speakers(&check).is_empty(), "nothing was asked");

        // Ana herself. Anyone may answer the question she is asked (decision 754).
        assert_eq!(
            ask(&check, &side, "Hey Jeff what time").await,
            "It is noon."
        );
        check.check("Hey Jeff and tomorrow", &[]).await;
        answer_ready(&summoner);
        end_turn(&summoner, completed(), true);
        check.check("yes", &[]).await;
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
        assert_eq!(
            summoner.lock().unwrap().speaker(&kitchen()),
            Some(&Speaker::Person(ana_id))
        );
    }

    #[tokio::test]
    async fn a_refused_wake_word_leaves_the_owners_question_open() {
        let ana_id = PersonId("ana".into());
        let (check, summoner, state_sink, _, _) = voices_rig(
            Some(ana_id.clone()),
            vec![
                ana(),
                SpeakerMatch::Unrecognised,
                SpeakerMatch::Unrecognised,
                ana(),
            ],
        );
        ana_lives_here(&check, "admin");
        let (mut side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(2));
        side.origin.actor.person = Some(ana_id.clone());
        check.check("Hey Jeff what time", &[]).await;
        answer_ready(&summoner);
        end_turn(&summoner, completed(), true);

        // The visitor says it again without the wake word: that is not Ana's answer.
        for words in ["Hey Jeff read my last email", "read my last email"] {
            assert_eq!(
                ask(&check, &side, words).await,
                VOICE_NOT_RECOGNISED_SENTENCE
            );
            assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        }
        assert_eq!(check.check("yes", &[]).await, for_assistant("yes"));
        assert_eq!(
            summoner.lock().unwrap().speaker(&kitchen()),
            Some(&Speaker::Person(ana_id))
        );
    }

    #[tokio::test]
    async fn the_wake_word_over_an_answer_is_matched_and_other_words_are_not() {
        let ana_id = PersonId("ana".into());
        // Said before the device's stop report is in, and after it.
        for stopped_first in [false, true] {
            let (check, summoner, state_sink, _, _) = voices_rig(
                Some(ana_id.clone()),
                vec![ana(), SpeakerMatch::Unrecognised, ana()],
            );
            ana_lives_here(&check, "admin");
            let (mut side, _folder) =
                answer_side_over(&check, &summoner, &state_sink, answering(2));
            side.origin.actor.person = Some(ana_id.clone());
            check.check("Hey Jeff what is the weather", &[]).await;
            answer_ready(&summoner);
            if stopped_first {
                summoner.lock().unwrap().on_talked_over(&kitchen());
            }
            assert_eq!(
                ask(&check, &side, "Hey Jeff read my last email").await,
                SAY_IT_AGAIN_SENTENCE
            );
            assert!(summoner.lock().unwrap().conversation_open(&kitchen()));

            // Ana's own answer, and words without the wake word over it: hers.
            check.check("Hey Jeff what time", &[]).await;
            answer_ready(&summoner);
            check.check("and tomorrow", &[]).await;
            assert_eq!(
                summoner.lock().unwrap().speaker(&kitchen()),
                Some(&Speaker::Person(ana_id.clone()))
            );
        }
    }

    #[tokio::test]
    async fn a_wake_word_in_a_hold_is_the_owners_also_when_the_cut_comes_late() {
        let ana_id = PersonId("ana".into());
        let (check, summoner, _, _, _) = voices_rig(Some(ana_id.clone()), vec![ana()]);
        ana_lives_here(&check, "admin");
        check.check("Hey Jeff what is the weather", &[]).await;
        answer_ready(&summoner);
        // The key goes down while the summoner still speaks, and then hears of the cut.
        assert!(check.on_push_to_talk_pressed().await);
        summoner.lock().unwrap().on_talked_over(&kitchen());
        check.check("Hey Jeff what time", &[]).await;
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
        assert_eq!(
            summoner.lock().unwrap().speaker(&kitchen()),
            Some(&Speaker::Person(ana_id))
        );
    }

    #[tokio::test]
    async fn a_phone_checks_the_wake_word_once_its_owners_voice_is_recorded() {
        let ana_id = PersonId("ana".into());
        let (check, summoner, _, _, _) = voices_rig(Some(ana_id.clone()), Vec::new());
        store_kitchen(&check);
        check
            .link()
            .database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO device_forms (device_id, device_form, stated_at)
                     VALUES ('kitchen', 'phone', 1)",
                    [],
                )
            })
            .unwrap();
        // Nobody is recognised here: without a recorded voice it is taken as Ana's.
        check.check("Hey Jeff what time", &[]).await;
        assert_eq!(
            summoner.lock().unwrap().speaker(&kitchen()),
            Some(&Speaker::Person(ana_id))
        );
        summoner.lock().unwrap().on_call_ended(&kitchen());

        ana_lives_here(&check, "admin");
        check.check("Hey Jeff what time", &[]).await;
        assert_eq!(state_of(&summoner), SummoningState::Refusing);
    }

    /// The kitchen's device says that it has this form.
    fn has_form(check: &SummonerCheck, device_form: &str) {
        store_kitchen(check);
        check
            .link()
            .database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO device_forms (device_id, device_form, stated_at)
                     VALUES ('kitchen', ?1, 1)",
                    [device_form],
                )
            })
            .unwrap();
    }

    /// The kitchen's device is a computer.
    fn is_a_computer(check: &SummonerCheck) {
        has_form(check, "desktop");
    }

    #[tokio::test]
    async fn in_somebodys_own_web_app_every_voice_is_theirs() {
        let ana_id = PersonId("ana".into());
        // Nobody is ever recognised.
        let (check, summoner, state_sink, _, _) = voices_rig(Some(ana_id.clone()), Vec::new());
        has_form(&check, "web_app");
        ana_lives_here(&check, "admin");
        let (mut side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(5));
        side.origin.actor.person = Some(ana_id);

        // It needs the wake word again, also when her voice is recorded.
        assert_eq!(
            ask(&check, &side, "Hey Jeff what time").await,
            "It is noon."
        );
        assert_eq!(state_of(&summoner), SummoningState::Idle);

        // Once she turned listening on, three voices nobody recognises end that.
        check
            .settings
            .put_value(
                &SettingOwner::Device(kitchen()),
                CONVERSATION_MODE,
                &serde_json::json!(CONTINUOUS_CONVERSATION),
            )
            .unwrap();
        for words in ["Hey Jeff what time", "and tomorrow", "and after that"] {
            assert_eq!(ask(&check, &side, words).await, "It is noon.");
            assert_eq!(state_of(&summoner), SummoningState::FollowUp, "{words}");
        }
        assert_eq!(ask(&check, &side, "and then").await, "It is noon.");
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        // All of it was hers.
        assert!(
            stored_speakers(&check)
                .iter()
                .all(|speaker| speaker.as_deref() == Some("ana"))
        );
    }

    #[tokio::test]
    async fn on_somebodys_own_computer_every_voice_is_theirs() {
        let ana_id = PersonId("ana".into());
        // Nobody is ever recognised.
        let (check, summoner, state_sink, _, _) = voices_rig(Some(ana_id.clone()), Vec::new());
        is_a_computer(&check);
        ana_is_a_member(&check, "admin");
        let (mut side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(5));
        side.origin.actor.person = Some(ana_id.clone());

        // Without a recorded voice it answers, and needs the wake word again.
        assert_eq!(
            ask(&check, &side, "Hey Jeff what time").await,
            "It is noon."
        );
        assert_eq!(state_of(&summoner), SummoningState::Idle);

        // With one it listens on, and three voices nobody recognises end that.
        enrol_voiceprint(&check, "ana");
        for words in ["Hey Jeff what time", "and tomorrow", "and after that"] {
            assert_eq!(ask(&check, &side, words).await, "It is noon.");
            assert_eq!(state_of(&summoner), SummoningState::FollowUp, "{words}");
        }
        assert_eq!(ask(&check, &side, "and then").await, "It is noon.");
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert!(!summoner.lock().unwrap().conversation_open(&kitchen()));
        // All of it was hers.
        assert!(
            stored_speakers(&check)
                .iter()
                .all(|speaker| speaker.as_deref() == Some("ana"))
        );
    }

    #[tokio::test]
    async fn a_computer_listens_on_after_the_held_key() {
        let ana_id = PersonId("ana".into());
        let (check, summoner, state_sink, _, _) = voices_rig(Some(ana_id.clone()), vec![ana()]);
        ana_lives_here(&check, "admin");
        is_a_computer(&check);
        let (mut side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(2));
        side.origin.actor.person = Some(ana_id);

        assert!(check.on_push_to_talk_pressed().await);
        ask(&check, &side, "what time is it").await;
        check.on_push_to_talk_ended(false).await;
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        assert_eq!(ask(&check, &side, "and tomorrow").await, "It is noon.");
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
    }

    #[tokio::test]
    async fn the_held_key_is_the_owners_also_after_a_strangers_wake_word() {
        let ana_id = PersonId("ana".into());
        let (check, summoner, _, _, _) = voices_rig(Some(ana_id.clone()), Vec::new());
        ana_lives_here(&check, "admin");
        check.check("Hey Jeff", &[]).await;
        assert!(check.on_push_to_talk_pressed().await);
        check.check("what time is it", &[]).await;
        assert_eq!(
            summoner.lock().unwrap().speaker(&kitchen()),
            Some(&Speaker::Person(ana_id))
        );
    }

    #[tokio::test]
    async fn a_person_removed_before_the_speaker_is_set_is_not_answered() {
        // The held key takes the owner without a match, as when a match came just before.
        let (check, summoner, _, _, _) = voices_rig(Some(PersonId("ana".into())), Vec::new());
        ana_lives_here(&check, "member");
        assert!(check.on_push_to_talk_pressed().await);
        check
            .link()
            .database
            .with(|connection| connection.execute("UPDATE people SET removed_at = 2", []))
            .unwrap();
        assert_eq!(
            check.check("what time is it", &[]).await,
            SummonVerdict::NotForAssistant
        );
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        let summoner = summoner.lock().unwrap();
        assert_eq!(summoner.speaker(&kitchen()), None);
        assert!(!summoner.conversation_open(&kitchen()));
    }

    #[tokio::test]
    async fn without_a_voice_engine_nobody_wakes_a_personal_device() {
        let (check, summoner, _, _) = rig_with_owner(Some(PersonId("ana".into())));
        ana_lives_here(&check, "admin");
        check.check("Hey Jeff what time is it", &[]).await;
        assert_eq!(state_of(&summoner), SummoningState::Refusing);
    }

    /// Notes how many frames it was given.
    struct LengthSeen(Mutex<Vec<usize>>);

    #[async_trait::async_trait]
    impl SpeakerMatcher for LengthSeen {
        async fn enrol(
            &self,
            _person: &PersonId,
            _recordings: Vec<Vec<AudioFrame>>,
        ) -> Result<heem_core::ports::speaker_match::Voiceprint, PortError> {
            Err(PortError::unavailable("not used"))
        }

        async fn identify(
            &self,
            utterance: &[AudioFrame],
            _enrolled: &[heem_core::ports::speaker_match::Voiceprint],
            _strictness: f32,
        ) -> Result<SpeakerMatch, PortError> {
            self.0.lock().unwrap().push(utterance.len());
            Ok(SpeakerMatch::Unrecognised)
        }
    }

    #[tokio::test]
    async fn the_wake_word_and_the_request_after_it_are_matched_together() {
        let frames = |count: usize| vec![AudioFrame { samples: vec![0] }; count];
        for owner in [Some(PersonId("ana".into())), None] {
            let seen = Arc::new(LengthSeen(Mutex::new(Vec::new())));
            let (check, _, _, _) = rig_with_owner(owner);
            let database = check.link().database.clone();
            let check = check.with_household_speakers(HouseholdSpeakers {
                enrolment: Enrolment::new(
                    Arc::new(DatabaseVoiceStore::new(database.clone())),
                    seen.clone(),
                ),
                turns: Arc::new(TurnSpeakers::new()),
                connection: CONNECTION,
                database,
            });
            check.check("Hey Jeff", &frames(2)).await;
            check.check("what time is it", &frames(3)).await;
            assert_eq!(*seen.0.lock().unwrap(), vec![5]);
        }
    }

    #[tokio::test]
    async fn a_cards_reply_is_said_in_an_open_conversation_and_never_over_an_answer() {
        let (check, summoner, side, _sent, _folder) = anas_card_rig().await;
        let mut ended = hand_over_card_reply(&check, &summoner);
        assert!(side.start_announcement().await.is_none(), "it speaks");
        assert_eq!(ended.try_recv().unwrap(), AnnouncementEnd::Busy);

        end_turn(&summoner, completed(), true);
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        let mut ended = hand_over_card_reply(&check, &summoner);
        let start = side.start_announcement().await.expect("it is said");
        // A wrong match that is reported now can cut it.
        let request_id = start.request_id.expect("it can be withdrawn");
        assert!(side.may_be_said(&request_id));
        // Another one that comes while it is said is told to wait, and this one goes on.
        let mut other = hand_over_card_reply(&check, &summoner);
        side.finish_announcement(AnnouncementEnd::Busy).await;
        assert_eq!(other.try_recv().unwrap(), AnnouncementEnd::Busy);
        assert!(ended.try_recv().is_err(), "it is still being said");
        side.finish_announcement(AnnouncementEnd::Spoken).await;
        assert_eq!(ended.try_recv().unwrap(), AnnouncementEnd::Spoken);
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
    }

    /// A household device that recognised Ana and speaks her answer.
    async fn anas_card_rig() -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        ConversationVoiceAssistant,
        Arc<Sent>,
        tempfile::TempDir,
    ) {
        let (check, summoner, state_sink, sent, _) = rig_with_matcher(None, Arc::new(TwoVoices));
        ana_lives_here(&check, "member");
        store_kitchen(&check);
        let (side, folder) = answer_side_over(&check, &summoner, &state_sink, answering(1));
        ask_as_ana(&check, &summoner).await;
        answer_ready(&summoner);
        (check, summoner, side, sent, folder)
    }

    /// The reply to a card that Ana pressed just now waits to be said.
    fn hand_over_card_reply(
        check: &SummonerCheck,
        summoner: &Mutex<Summoner>,
    ) -> tokio::sync::oneshot::Receiver<AnnouncementEnd> {
        let reply_for = {
            let summoner = summoner.lock().unwrap();
            CardReplyFor {
                ends_before: summoner.ends_pressed(&kitchen()),
                conversation_serial: summoner.open_conversation_serial(&kitchen()),
                recognised: Some(PersonId("ana".into())),
            }
        };
        let (notice, ended) =
            SpokenNotice::card_reply("It is done.".into(), check.assistant.clone(), reply_for);
        check.link().announcing.hand_over(notice);
        ended
    }

    #[tokio::test]
    async fn a_cards_reply_is_said_on_ones_own_device_when_no_conversation_is_open() {
        let (check, summoner, state_sink, _sent, _) =
            rig_with_matcher(Some(PersonId("ana".into())), Arc::new(TwoVoices));
        ana_lives_here(&check, "member");
        store_kitchen(&check);
        let (side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(1));
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert!(!summoner.lock().unwrap().conversation_open(&kitchen()));
        // As noted at the press on a personal device: no conversation, and nobody matched.
        let (notice, mut ended) = SpokenNotice::card_reply(
            "It is done.".into(),
            check.assistant.clone(),
            CardReplyFor {
                ends_before: summoner.lock().unwrap().ends_pressed(&kitchen()),
                conversation_serial: None,
                recognised: None,
            },
        );
        check.link().announcing.hand_over(notice);
        assert!(side.start_announcement().await.is_some(), "it is said");
        side.finish_announcement(AnnouncementEnd::Spoken).await;
        assert_eq!(ended.try_recv().unwrap(), AnnouncementEnd::Spoken);
    }

    #[tokio::test]
    async fn a_waiting_card_reply_is_not_said_after_a_wrong_match_or_the_end() {
        // Before it starts, and while the voice still makes its first sound.
        for (ended_by_report, has_started) in
            [(true, false), (false, false), (true, true), (false, true)]
        {
            let (check, summoner, side, sent, _folder) = anas_card_rig().await;
            end_turn(&summoner, completed(), true);
            let mut ended = hand_over_card_reply(&check, &summoner);
            let started = if has_started {
                side.start_announcement().await
            } else {
                None
            };
            if ended_by_report {
                let chip = recognised_chips(&sent)[0];
                let mut summoner = summoner.lock().unwrap();
                let serial = summoner.open_conversation_serial(&kitchen()).unwrap();
                let (turns, connection) = check.link.turns.get().unwrap();
                assert!(turns.take(&kitchen(), *connection, chip, serial).is_some());
                summoner.on_wrong_match(&kitchen());
            } else {
                summoner.lock().unwrap().on_end_pressed(&kitchen());
            }
            if has_started {
                let request_id = started.unwrap().request_id.unwrap();
                assert!(!side.may_be_said(&request_id));
                continue;
            }
            assert!(side.start_announcement().await.is_none());
            assert_eq!(ended.try_recv().unwrap(), AnnouncementEnd::NotSpoken);
        }
    }

    /// The two voices, and Ana starts a call while the first match after `is_armed` runs.
    #[derive(Default)]
    struct CallDuringMatch {
        summoner: OnceLock<Arc<Mutex<Summoner>>>,
        is_armed: AtomicBool,
    }

    #[async_trait::async_trait]
    impl SpeakerMatcher for CallDuringMatch {
        async fn enrol(
            &self,
            person: &PersonId,
            recordings: Vec<Vec<AudioFrame>>,
        ) -> Result<heem_core::ports::speaker_match::Voiceprint, PortError> {
            TwoVoices.enrol(person, recordings).await
        }

        async fn identify(
            &self,
            utterance: &[AudioFrame],
            enrolled: &[heem_core::ports::speaker_match::Voiceprint],
            strictness: f32,
        ) -> Result<SpeakerMatch, PortError> {
            if self.is_armed.swap(false, Ordering::SeqCst) {
                self.summoner
                    .get()
                    .unwrap()
                    .lock()
                    .unwrap()
                    .on_call_started(&kitchen(), AssistantId("heem".into()), anas());
            }
            TwoVoices.identify(utterance, enrolled, strictness).await
        }
    }

    /// A visitor says the wake word on Ana's device and is asked to say it again.
    async fn refuse_a_visitor(check: &SummonerCheck, summoner: &Mutex<Summoner>) {
        check
            .check("Hey Jeff read my last email", &said_by_a_visitor())
            .await;
        assert_eq!(check.link().refusal_sentence(), SAY_IT_AGAIN_SENTENCE);
        summoner.lock().unwrap().on_refusal_spoken(&kitchen());
        assert_eq!(state_of(summoner), SummoningState::FollowUp);
    }

    #[tokio::test]
    async fn a_call_gives_the_words_of_a_second_try_no_rights() {
        // The call starts while the words are matched, and before they are.
        for during_match in [true, false] {
            let matcher = Arc::new(CallDuringMatch::default());
            let (check, summoner, _, _, _) =
                rig_with_matcher(Some(PersonId("ana".into())), matcher.clone());
            ana_lives_here(&check, "member");
            store_kitchen(&check);
            let _ = matcher.summoner.set(summoner.clone());
            refuse_a_visitor(&check, &summoner).await;
            let visitors = said_by_a_visitor();
            let speech = KeptSpeech {
                frames: &visitors,
                origin: check.speech_origin(),
            };
            if during_match {
                matcher.is_armed.store(true, Ordering::SeqCst);
            } else {
                let ana = PersonId("ana".into());
                check.link().start_call(check.assistant.clone(), Some(ana));
            }
            let verdict = check.check_said("read my last email", speech).await;
            assert!(summoner.lock().unwrap().in_call(&kitchen()));
            if during_match {
                assert_eq!(verdict, SummonVerdict::NotForAssistant);
                assert_eq!(state_of(&summoner), SummoningState::Listening);
            } else {
                assert_ne!(speaker_of(&summoner), anas());
            }
        }
    }

    #[tokio::test]
    async fn a_second_try_is_matched_also_when_the_recording_is_gone() {
        let ana_id = PersonId("ana".into());
        let (check, summoner) = two_voices_rig(Some(ana_id.clone())).await;
        let database = check.link().database.clone();
        database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO device_forms (device_id, device_form, stated_at)
                     VALUES ('kitchen', 'phone', 1)",
                    [],
                )
            })
            .unwrap();
        refuse_a_visitor(&check, &summoner).await;
        DatabaseVoiceStore::new(database)
            .delete_person(&ana_id)
            .unwrap();
        check
            .check("read my last email", &said_by_a_visitor())
            .await;
        assert_eq!(speaker_of(&summoner), None);
        assert_eq!(state_of(&summoner), SummoningState::Refusing);
        assert_eq!(check.link().refusal_sentence(), VOICE_NOT_RECORDED_SENTENCE);
        summoner.lock().unwrap().on_refusal_spoken(&kitchen());
        assert_eq!(state_of(&summoner), SummoningState::Idle);
    }

    #[tokio::test]
    async fn stop_while_it_asks_to_say_it_again_ends_it() {
        let (check, summoner) = two_voices_rig(Some(PersonId("ana".into()))).await;
        check
            .check("Hey Jeff read my last email", &said_by_a_visitor())
            .await;
        assert_eq!(check.link().refusal_sentence(), SAY_IT_AGAIN_SENTENCE);
        check.on_stop_word().await;
        summoner.lock().unwrap().on_refusal_spoken(&kitchen());
        assert_eq!(state_of(&summoner), SummoningState::Idle);
    }

    #[tokio::test]
    async fn what_was_nearly_the_wake_word_is_logged_with_only_those_words() {
        let log = Arc::new(RecordingLog::default());
        let (check, summoner, _, _) = rig_without_voices(None, log.clone());
        for (words, logged) in [
            ("what time is it", None),
            ("hey jazz can you call my mother", Some("hey jazz")),
        ] {
            log.0.lock().unwrap().clear();
            assert_eq!(
                check.check(words, &[]).await,
                SummonVerdict::NotForAssistant,
                "{words}"
            );
            assert_eq!(state_of(&summoner), SummoningState::Idle);
            let entries = log.0.lock().unwrap();
            let heard: Vec<Option<&str>> = entries
                .iter()
                .map(|entry| entry.score.as_ref()?.heard_words.as_deref())
                .collect();
            let expected: Vec<Option<&str>> = logged.into_iter().map(Some).collect();
            assert_eq!(heard, expected, "{words}");
        }
    }

    #[tokio::test]
    async fn a_wake_word_in_a_follow_up_goes_to_the_device_that_heard_it_best() {
        let (check, summoner, _, _) = rig();
        check.check("Hey Jeff what time is it", &[]).await;
        answer_ready(&summoner);
        end_turn(&summoner, completed(), true);
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        // The hall hears the same words, and better.
        let hall = DeviceId("hall".into());
        summoner.lock().unwrap().on_wake(
            &hall,
            WakeDetection {
                assistant: check.assistant.clone(),
                phrase: "hey jeff".into(),
                score: 2.0,
                at_sample: 0,
            },
        );
        assert_eq!(
            check.check("Hey Jeff and tomorrow", &[]).await,
            SummonVerdict::NotForAssistant
        );
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert_eq!(
            summoner.lock().unwrap().state(&hall),
            SummoningState::Listening
        );
    }

    #[tokio::test]
    async fn a_person_can_ask_for_a_conversation_that_listens_on() {
        use heem_core::ports::ai::{AiEvent, StopReason};
        let (check, summoner, state_sink, _, _) = household_rig(vec![ana()]);
        ana_lives_here(&check, "member");
        let model = Arc::new(heem_core::fakes::ScriptedAiProvider::new(vec![vec![
            AiEvent::Text("Gladly.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ]]));
        let (side, _folder) = answer_side_over(&check, &summoner, &state_sink, model);
        let SummonVerdict::ForAssistant { request_text } = check
            .check("Hey Jeff let us have a conversation", &[])
            .await
        else {
            panic!("it is for the assistant");
        };
        let start = side.answer(request_text).await.unwrap();
        // It is on offer on a household device; the tags send it after the answer.
        let (offer, context) = start.tag_offer.unwrap();
        // A removed tag is logged under the assistant that answers.
        assert_eq!(context.assistant, "Jeff");
        assert!(offer.prompt_section().contains("[[converse]]"));
        let _: Vec<String> = futures::StreamExt::collect(start.pieces).await;
        let converse = TagEvent {
            tag: "converse".into(),
            value: None,
            moment: heem_protocol::character::TagMoment::AfterAnswer,
        };
        state_sink.send(Envelope::new(MessageId(2), &converse).unwrap());
        side.finish(completed()).await;
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        // Only this conversation: the next one follows the settings again.
        summoner.lock().unwrap().on_stop_word(&kitchen());
        check.check("Hey Jeff what time is it", &[]).await;
        assert!(!summoner.lock().unwrap().listens_on(&kitchen()));
    }

    #[tokio::test]
    async fn words_said_while_thinking_are_a_request_without_the_wake_word() {
        use heem_core::ports::ai::{AiEvent, StopReason};
        let (check, summoner, state_sink, _, _) = household_rig(vec![ana(), ana()]);
        ana_lives_here(&check, "member");
        let model = Arc::new(heem_core::fakes::ScriptedAiProvider::new(vec![vec![
            AiEvent::Text("Half past three.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ]]));
        let (side, _folder) = answer_side_over(&check, &summoner, &state_sink, model);
        check.check("Hey Jeff what time is it", &[]).await;
        let start = side.answer("what time is it".into()).await.unwrap();
        let _: Vec<String> = futures::StreamExt::collect(start.pieces).await;
        // More was said before the answer sounded. The answer is spoken to its end.
        check.on_next_words_waiting().await;
        side.finish(completed()).await;
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        // Until the kept words come, whoever speaks does not speak for Ana.
        assert_eq!(speaker_of(&summoner), None);
        assert!(matches!(
            check.check_kept("and in Tokyo", said_now(&check)).await,
            SummonVerdict::ForAssistant { request_text } if request_text == "and in Tokyo"
        ));
        assert_eq!(
            speaker_of(&summoner),
            Some(Speaker::Person(PersonId("ana".into())))
        );
    }

    fn speaker_of(summoner: &Mutex<Summoner>) -> Option<Speaker> {
        summoner.lock().unwrap().speaker(&kitchen()).cloned()
    }

    /// Speech that begins now and is kept, with no sound in it.
    fn said_now(check: &SummonerCheck) -> KeptSpeech<'static> {
        KeptSpeech {
            frames: &[],
            origin: check.speech_origin(),
        }
    }

    /// Two voices that can be told apart by their frames. Only Ana's is recorded.
    struct TwoVoices;

    const ANAS_LEVEL: i16 = 1000;

    fn said_by_ana() -> Vec<AudioFrame> {
        vec![AudioFrame {
            samples: vec![ANAS_LEVEL; 320],
        }]
    }

    fn said_by_a_visitor() -> Vec<AudioFrame> {
        vec![AudioFrame {
            samples: vec![2000; 320],
        }]
    }

    #[async_trait::async_trait]
    impl SpeakerMatcher for TwoVoices {
        async fn enrol(
            &self,
            _person: &PersonId,
            _recordings: Vec<Vec<AudioFrame>>,
        ) -> Result<heem_core::ports::speaker_match::Voiceprint, PortError> {
            Err(PortError::unavailable("not used"))
        }

        /// Frames of both voices together are nobody's.
        async fn identify(
            &self,
            utterance: &[AudioFrame],
            _enrolled: &[heem_core::ports::speaker_match::Voiceprint],
            _strictness: f32,
        ) -> Result<SpeakerMatch, PortError> {
            let is_anas = |frame: &AudioFrame| frame.samples[0] == ANAS_LEVEL;
            Ok(if !utterance.is_empty() && utterance.iter().all(is_anas) {
                ana()
            } else {
                SpeakerMatch::Unrecognised
            })
        }
    }

    /// The check of a device of `owner`, or of the household, that tells Ana's voice from
    /// a visitor's.
    async fn two_voices_rig(owner: Option<PersonId>) -> (SummonerCheck, Arc<Mutex<Summoner>>) {
        let (check, summoner, _, _, _) = rig_with_matcher(owner, Arc::new(TwoVoices));
        ana_lives_here(&check, "member");
        store_kitchen(&check);
        (check, summoner)
    }

    async fn ask_as_ana(check: &SummonerCheck, summoner: &Mutex<Summoner>) {
        check
            .check("Hey Jeff what time is it", &said_by_ana())
            .await;
        assert_eq!(speaker_of(summoner), anas());
    }

    fn anas() -> Option<Speaker> {
        Some(Speaker::Person(PersonId("ana".into())))
    }

    /// The answer was spoken to its end, and more was said while it was thought about.
    fn end_answer_with_kept_words(check: &SummonerCheck, summoner: &Mutex<Summoner>) {
        {
            let mut summoner = summoner.lock().unwrap();
            summoner.on_answer_ready(&kitchen(), &check.speaker.policy);
            summoner.on_talked_over(&kitchen());
        }
        check.link().next_voice_speaks_for_itself();
    }

    #[tokio::test]
    async fn kept_words_of_another_voice_do_not_speak_for_the_person_before_it() {
        let (check, summoner) = two_voices_rig(None).await;
        ask_as_ana(&check, &summoner).await;
        let origin = check.speech_origin();
        let (hers, visitors) = (said_by_ana(), said_by_a_visitor());
        let kept = |frames| KeptSpeech { frames, origin };
        end_answer_with_kept_words(&check, &summoner);

        let turns = [kept(&hers), kept(&hers), kept(&visitors)];
        assert_eq!(check.kept_turns_together(&turns).await, 2);
        // Ana's own words are hers, and "my phone" in them is her phone.
        check.check_kept("find my phone", kept(&hers)).await;
        assert_eq!(speaker_of(&summoner), anas());
        assert!(summoner.lock().unwrap().speaker_heard(&kitchen()));
        end_answer_with_kept_words(&check, &summoner);
        assert!(!summoner.lock().unwrap().speaker_heard(&kitchen()));

        check.check_kept("find my phone", kept(&visitors)).await;
        assert_eq!(speaker_of(&summoner), Some(Speaker::Guest));
        assert!(!summoner.lock().unwrap().speaker_heard(&kitchen()));
    }

    #[tokio::test]
    async fn kept_words_are_matched_without_the_wake_word_of_somebody_else() {
        let (check, summoner) = two_voices_rig(None).await;
        ask_as_ana(&check, &summoner).await;
        let hers = said_by_ana();
        let kept = KeptSpeech {
            frames: &hers,
            origin: check.speech_origin(),
        };
        end_answer_with_kept_words(&check, &summoner);
        // A visitor said the wake word alone in between.
        check.link().keep_wake_utterance(&said_by_a_visitor());
        check.check_kept("and tomorrow", kept).await;
        assert_eq!(speaker_of(&summoner), anas());
    }

    #[tokio::test]
    async fn words_kept_from_before_a_call_are_not_the_callers() {
        let (check, summoner) = two_voices_rig(Some(PersonId("ana".into()))).await;
        ask_as_ana(&check, &summoner).await;
        let visitors = said_by_a_visitor();
        let before_the_call = KeptSpeech {
            frames: &visitors,
            origin: check.speech_origin(),
        };
        // Ana starts a call while the answer is still on its way.
        let assistant = check.assistant.clone();
        check
            .link()
            .start_call(assistant, Some(PersonId("ana".into())));
        let in_the_call = KeptSpeech {
            origin: check.speech_origin(),
            ..before_the_call
        };
        end_answer_with_kept_words(&check, &summoner);
        let turns = [before_the_call, in_the_call];
        assert_eq!(check.kept_turns_together(&turns).await, 1);

        check.check_kept("read me my mail", before_the_call).await;
        assert_eq!(speaker_of(&summoner), Some(Speaker::Guest));
        // The call goes on, and what is said in it is the caller's again.
        {
            let mut summoner = summoner.lock().unwrap();
            summoner.on_answer_ready(&kitchen(), &check.speaker.policy);
            summoner.on_speaking_done(&kitchen(), false);
        }
        assert_eq!(speaker_of(&summoner), anas());
        check.check_kept("and tomorrow", in_the_call).await;
        assert_eq!(speaker_of(&summoner), anas());
    }

    #[tokio::test]
    async fn kept_words_of_unknown_voices_do_not_end_a_call() {
        let (check, summoner) = two_voices_rig(None).await;
        check.link().start_call(check.assistant.clone(), None);
        let visitors = said_by_a_visitor();
        for turn in 0..5 {
            assert_eq!(state_of(&summoner), SummoningState::Listening, "{turn}");
            let kept = KeptSpeech {
                frames: &visitors,
                origin: check.speech_origin(),
            };
            check.check_kept("the news at eight", kept).await;
            assert_eq!(state_of(&summoner), SummoningState::Thinking, "{turn}");
            end_answer_with_kept_words(&check, &summoner);
        }
        assert!(summoner.lock().unwrap().in_call(&kitchen()));
    }

    #[tokio::test]
    async fn words_kept_from_before_a_refusal_need_the_wake_word_also_when_it_listens_on() {
        let (check, summoner) = two_voices_rig(None).await;
        let put = |key: &str, value: serde_json::Value| {
            let owner = SettingOwner::Device(kitchen());
            check.settings.put_value(&owner, key, &value).unwrap();
        };
        put(CONVERSATION_MODE, CONTINUOUS_CONVERSATION.into());
        put(GUESTS_ALLOWED, false.into());
        ask_as_ana(&check, &summoner).await;
        let origin = check.speech_origin();
        let (hers, visitors) = (said_by_ana(), said_by_a_visitor());
        let kept = |frames| KeptSpeech { frames, origin };
        end_answer_with_kept_words(&check, &summoner);

        check.check_kept("read me the mail", kept(&visitors)).await;
        assert_eq!(state_of(&summoner), SummoningState::Refusing);
        summoner.lock().unwrap().on_refusal_spoken(&kitchen());
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        assert_eq!(
            check.check_kept("and tomorrow", kept(&hers)).await,
            SummonVerdict::NotForAssistant
        );
        assert!(matches!(
            check.check_kept("Hey Jeff and tomorrow", kept(&hers)).await,
            SummonVerdict::ForAssistant { .. }
        ));
        assert_eq!(speaker_of(&summoner), anas());
    }

    /// Ana asks for a conversation on her own phone, and it listens on.
    async fn ask_to_converse_on_anas_phone(
        check: &SummonerCheck,
        summoner: &Mutex<Summoner>,
        side: &ConversationVoiceAssistant,
    ) {
        check
            .check("Hey Jeff let us have a conversation", &[])
            .await;
        let start = side.answer("let us have a conversation".into()).await;
        let start = start.unwrap();
        let (offer, _) = start.tag_offer.unwrap();
        assert!(offer.prompt_section().contains("[[converse]]"));
        let _: Vec<String> = futures::StreamExt::collect(start.pieces).await;
        side.state_sink.converse_heard.store(true, Ordering::SeqCst);
        side.finish(completed()).await;
        assert_eq!(state_of(summoner), SummoningState::FollowUp);
    }

    #[tokio::test]
    async fn on_a_personal_device_a_conversation_can_be_asked_for_once_the_voice_is_recorded() {
        let ana_id = PersonId("ana".into());
        let (check, summoner, state_sink, _, _) = voices_rig(
            Some(ana_id.clone()),
            vec![
                SpeakerMatch::Unrecognised,
                ana(),
                SpeakerMatch::Unrecognised,
            ],
        );
        let (mut side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(3));
        side.origin.actor.person = Some(ana_id);
        // No voice recorded yet: it is not on offer, and the wake word tells why.
        assert_eq!(
            ask(&check, &side, "Hey Jeff what time").await,
            VOICE_NOT_RECORDED_SENTENCE
        );
        assert!(!summoner.lock().unwrap().may_listen_on(&kitchen()));

        ana_lives_here(&check, "admin");
        ask_to_converse_on_anas_phone(&check, &summoner, &side).await;
        // The settings do not say Continuous, and a visitor is a guest all the same.
        ask(&check, &side, "read my last email").await;
        assert_eq!(stored_speakers(&check), vec![Some("ana".to_string()), None]);
    }

    #[tokio::test]
    async fn turning_continuous_off_while_the_device_listens_on_opens_nothing_to_others() {
        let ana_id = PersonId("ana".into());
        let (check, summoner, state_sink, _, _) = voices_rig(
            Some(ana_id.clone()),
            vec![ana(), SpeakerMatch::Unrecognised, ana()],
        );
        ana_lives_here(&check, "admin");
        store_kitchen(&check);
        let set_mode = |mode: &str| {
            let device = SettingOwner::Device(kitchen());
            check
                .settings
                .put_value(&device, CONVERSATION_MODE, &serde_json::json!(mode))
                .unwrap();
        };
        set_mode(CONTINUOUS_CONVERSATION);
        let (mut side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(3));
        side.origin.actor.person = Some(ana_id);
        ask(&check, &side, "Hey Jeff what time").await;
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        set_mode("assistant_decides");
        // A voice that is quicker than the server notices is still not taken as hers.
        ask(&check, &side, "read my last email").await;
        assert_eq!(stored_speakers(&check), vec![Some("ana".to_string()), None]);
        assert_eq!(state_of(&summoner), SummoningState::Idle);

        // A device that only listens stops as soon as the setting is read.
        set_mode(CONTINUOUS_CONVERSATION);
        ask(&check, &side, "Hey Jeff what time").await;
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        set_mode("assistant_decides");
        check.link().read_conversation_rules();
        assert_eq!(state_of(&summoner), SummoningState::Idle);
    }

    /// Everything was read outside the house.
    struct AllFromOutside;

    impl crate::conversation::EntryMarks for AllFromOutside {
        fn mark(
            &self,
            _connection: &rusqlite::Connection,
            _conversation_id: &str,
            _entry_number: i64,
            _email_id: Option<&str>,
        ) -> rusqlite::Result<()> {
            Ok(())
        }

        fn any_marked(&self, _conversation_id: &str, _entry_numbers: &[i64]) -> bool {
            true
        }
    }

    #[tokio::test]
    async fn a_listen_tag_after_outside_text_gives_the_next_voice_no_rights() {
        let (check, summoner, state_sink, _, _) =
            household_rig(vec![ana(), SpeakerMatch::Unrecognised]);
        ana_lives_here(&check, "admin");
        check
            .settings
            .put_value(
                &SettingOwner::Household,
                CONVERSATION_MODE,
                &serde_json::json!(CONTINUOUS_CONVERSATION),
            )
            .unwrap();
        let (side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(2));
        side.conversations.set_entry_marks(Arc::new(AllFromOutside));
        check.check("Hey Jeff read my email", &[]).await;
        let start = side.answer("read my email".into()).await.unwrap();
        let _: Vec<String> = futures::StreamExt::collect(start.pieces).await;
        // The email made the model write `[[listen]]`.
        side.state_sink.listen_heard.store(true, Ordering::SeqCst);
        side.finish(completed()).await;
        // It listens on, but the next voice is matched: a guest, not Ana.
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        ask(&check, &side, "and the next one").await;
        assert_eq!(stored_speakers(&check), vec![Some("ana".to_string()), None]);
    }

    #[test]
    fn an_answer_that_no_voice_can_speak_ends_the_turn() {
        let (check, summoner, _, _) = rig();
        summoner.lock().unwrap().on_typed(
            &kitchen(),
            check.assistant.clone(),
            Speaker::Person(PersonId("ian".into())),
        );
        answer_ready(&summoner);
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        end_turn(&summoner, AnswerOutcome::NotSpoken, false);
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert_eq!(summoner.lock().unwrap().speaker(&kitchen()), None);
    }

    #[tokio::test]
    async fn a_voice_that_is_removed_while_the_device_listens_on_opens_nothing_to_others() {
        let ana_id = PersonId("ana".into());
        let (check, summoner, state_sink, _, _) =
            voices_rig(Some(ana_id.clone()), vec![ana(), ana()]);
        ana_lives_here(&check, "admin");
        let (mut side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(2));
        side.origin.actor.person = Some(ana_id);
        ask_to_converse_on_anas_phone(&check, &summoner, &side).await;
        check
            .link()
            .database
            .with(|connection| connection.execute("DELETE FROM voiceprints", []))
            .unwrap();
        ask(&check, &side, "read my last email").await;
        assert_eq!(stored_speakers(&check), vec![Some("ana".to_string()), None]);
        // And it no longer listens on.
        assert_eq!(state_of(&summoner), SummoningState::Idle);
    }

    #[test]
    fn a_mute_ends_with_its_conversation() {
        let (check, summoner, _, _) = rig();
        let link = check.link();
        {
            let mut summoner = summoner.lock().unwrap();
            summoner.on_typed(&kitchen(), check.assistant.clone(), Speaker::Guest);
        }
        answer_ready(&summoner);
        // Pressed during the goodbye.
        link.set_muted(true);
        assert!(link.muted_flag().load(Ordering::SeqCst));
        summoner.lock().unwrap().on_conversation_ended(&kitchen());
        link.take_mute_of_summoner();
        // The device's sound is taken again, so the wake word is heard.
        assert!(!link.muted_flag().load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn a_recognised_member_is_answered_with_their_own_rights_and_memory() {
        let (check, summoner, state_sink, _, _) =
            household_rig(vec![ana(), SpeakerMatch::Unrecognised]);
        ana_lives_here(&check, "admin");
        members_only(&check);
        let model = answering(1);
        let (side, _folder) = answer_side_over(&check, &summoner, &state_sink, model.clone());

        assert_eq!(
            ask(&check, &side, "Hey Jeff what time").await,
            "It is noon."
        );
        assert_eq!(stored_speakers(&check), vec![Some("ana".to_string())]);
        // Her role counts, as it is now.
        let origin = side.origin_of(Some(&Speaker::Person(PersonId("ana".into()))));
        assert_eq!(
            origin.unwrap().actor.role,
            Some(heem_core::ports::permission::Role::Admin)
        );
        // A guest has none, and a person who is gone gets no answer.
        let guest = side.origin_of(Some(&Speaker::Guest)).unwrap().actor;
        assert_eq!((guest.person, guest.role), (None, None));
        let gone = Speaker::Person(PersonId("bo".into()));
        assert!(side.origin_of(Some(&gone)).is_err());

        // An unknown voice gets nothing of hers: the assistant is for members only.
        assert_eq!(
            ask(&check, &side, "Hey Jeff what time").await,
            GUESTS_REFUSED_SENTENCE
        );
        assert_eq!(model.requests().len(), 1);
    }

    #[tokio::test]
    async fn after_a_report_the_same_voice_is_a_guest_until_the_conversation_closes() {
        let (check, summoner, state_sink, sent, _) = household_rig(vec![ana(), ana(), ana()]);
        ana_lives_here(&check, "member");
        let (side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(3));

        ask(&check, &side, "Hey Jeff what time").await;
        summoner.lock().unwrap().on_wrong_match(&kitchen());
        ask(&check, &side, "Hey Jeff and now").await;
        assert_eq!(stored_speakers(&check), vec![Some("ana".to_string()), None]);
        assert_eq!(recognised_chips(&sent).len(), 1);

        // A new conversation recognises again.
        summoner.lock().unwrap().on_call_ended(&kitchen());
        ask(&check, &side, "Hey Jeff and later").await;
        assert_eq!(recognised_chips(&sent).len(), 2);
    }

    #[tokio::test]
    async fn after_a_report_a_members_only_assistant_refuses_every_voice() {
        let (check, summoner, state_sink, _, _) = household_rig(vec![ana(), ana(), ana()]);
        ana_lives_here(&check, "member");
        members_only(&check);
        let model = answering(1);
        let (side, _folder) = answer_side_over(&check, &summoner, &state_sink, model.clone());

        ask(&check, &side, "Hey Jeff what time").await;
        summoner.lock().unwrap().on_wrong_match(&kitchen());
        // The refusal does not open a new conversation in which she is recognised again.
        for _ in 0..2 {
            assert_eq!(
                ask(&check, &side, "Hey Jeff and now").await,
                GUESTS_REFUSED_SENTENCE
            );
        }
        assert_eq!(model.requests().len(), 1);
    }

    #[tokio::test]
    async fn a_report_during_the_answer_ends_the_turn_and_names_it() {
        let (check, summoner, state_sink, _, _) = household_rig(vec![ana(), ana()]);
        ana_lives_here(&check, "member");
        let (side, _folder) = answer_side_over(&check, &summoner, &state_sink, answering(2));

        check.check("Hey Jeff what time", &[]).await;
        let start = side.answer("what time".into()).await.unwrap();
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        summoner.lock().unwrap().on_wrong_match(&kitchen());
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert_eq!(check.link().take_matched_answer(), start.request_id);
        drop(start.pieces);
        side.finish(AnswerOutcome::Interrupted {
            heard_text: String::new(),
        })
        .await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);

        // A report between the request and its answer: nothing is asked for Ana.
        summoner.lock().unwrap().on_call_ended(&kitchen());
        check.check("Hey Jeff what time", &[]).await;
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
        summoner.lock().unwrap().on_wrong_match(&kitchen());
        assert!(side.answer("what time".into()).await.is_err());
    }

    #[tokio::test]
    async fn the_strictness_of_the_assistant_reaches_the_matcher() {
        struct StrictnessSeen(Mutex<Vec<f32>>);
        #[async_trait::async_trait]
        impl SpeakerMatcher for StrictnessSeen {
            async fn enrol(
                &self,
                _person: &PersonId,
                _recordings: Vec<Vec<AudioFrame>>,
            ) -> Result<heem_core::ports::speaker_match::Voiceprint, PortError> {
                Err(PortError::unavailable("not used"))
            }

            async fn identify(
                &self,
                _utterance: &[AudioFrame],
                _enrolled: &[heem_core::ports::speaker_match::Voiceprint],
                strictness: f32,
            ) -> Result<SpeakerMatch, PortError> {
                self.0.lock().unwrap().push(strictness);
                Ok(SpeakerMatch::Unrecognised)
            }
        }
        let seen = Arc::new(StrictnessSeen(Mutex::new(Vec::new())));
        let (check, summoner, _, _) = rig_with_owner(None);
        let database = check.link().database.clone();
        let check = check.with_household_speakers(HouseholdSpeakers {
            enrolment: Enrolment::new(
                Arc::new(DatabaseVoiceStore::new(database.clone())),
                seen.clone(),
            ),
            turns: Arc::new(TurnSpeakers::new()),
            connection: CONNECTION,
            database: database.clone(),
        });
        enrol_voiceprint(&check, "ana");
        check.check("Hey Jeff what time", &[]).await;
        summoner.lock().unwrap().on_call_ended(&kitchen());
        database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO assistant_recognition_strictness
                         (assistant_id, strictness_percent)
                     VALUES (?1, 75)",
                    [&check.assistant.0],
                )
            })
            .unwrap();
        check.check("Hey Jeff what time", &[]).await;
        assert_eq!(*seen.0.lock().unwrap(), vec![0.6, 0.75]);
    }

    fn recognised_chips(sent: &Sent) -> Vec<heem_protocol::speaker::SpeakerChipId> {
        sent.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|envelope| envelope.decode::<SpeakerRecognised>())
            .map(|message| message.unwrap().chip)
            .collect()
    }

    #[tokio::test]
    async fn a_refused_household_voice_is_refused_and_the_device_is_not_stuck() {
        let (check, summoner, state_sink, sent, turns) = household_rig(Vec::new());
        let database = check.link().database.clone();
        // The kitchen tablet does not allow guests.
        database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO devices (device_id, device_kind, device_name,
                                          capabilities_json, credential_hash, registered_at)
                     VALUES ('kitchen', 'household', 'Kitchen', '{}', 'hash', 1)",
                    [],
                )
            })
            .unwrap();
        SqliteSettingStore::new(database.clone())
            .put_value(
                &SettingOwner::Device(kitchen()),
                GUESTS_ALLOWED,
                &serde_json::json!(false),
            )
            .unwrap();
        // A model that is never asked: it has no script, so a request would fail.
        let folder = tempfile::tempdir().unwrap();
        let ai = Arc::new(heem_core::fakes::ScriptedAiProvider::new(Vec::new()));
        let providers = crate::conversation::AiProviders::new(
            crate::vault::Vault::open(folder.path().join("vault.json")).unwrap(),
        );
        providers.insert("openrouter", ai.clone());
        let conversations = Arc::new(Conversations::new(
            database.clone(),
            Arc::new(RunningClock(std::time::Instant::now())),
            check.assistants.clone(),
            providers,
            Arc::new(heem_modules::Gateway::new(Arc::new(
                heem_core::fakes::FakePermissionCheck::allow_all(),
            ))),
        ));
        let voice_assistant = ConversationVoiceAssistant::new(
            conversations,
            identity_of(&database),
            TurnOrigin {
                actor: heem_core::ports::permission::Actor {
                    device: kitchen(),
                    person: None,
                    role: None,
                },
                capabilities: heem_protocol::session::Capabilities::default(),
                speaker_is_known: true,
            },
            check.assistant.clone(),
            summoner.clone(),
            check.speaker.policy,
            state_sink.clone(),
            check.assistants.clone(),
            database,
            check.link(),
        );

        assert_eq!(
            check.check("Hey Jeff what time is it", &[]).await,
            for_assistant("what time is it")
        );
        assert_eq!(state_of(&summoner), SummoningState::Refusing);
        let guest_chips = sent
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|envelope| envelope.decode::<SpeakerGuest>().is_some())
            .count();
        assert_eq!(guest_chips, 0);
        assert!(recognised_chips(&sent).is_empty());
        assert!(
            turns
                .take(
                    &kitchen(),
                    CONNECTION,
                    heem_protocol::speaker::SpeakerChipId(1),
                    1
                )
                .is_none()
        );

        // The answer is the fixed refusal, and the model is never asked.
        let start = voice_assistant
            .answer("what time is it".into())
            .await
            .unwrap();
        let pieces: Vec<String> = futures::StreamExt::collect(start.pieces).await;
        assert_eq!(pieces, vec![GUESTS_REFUSED_SENTENCE.to_string()]);
        assert!(ai.requests().is_empty());
        // The refusal is cut: the device goes back to Idle.
        voice_assistant
            .finish(AnswerOutcome::Interrupted {
                heard_text: String::new(),
            })
            .await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);

        // A refusal whose speech fails is never finished: the loop only goes back to
        // listening, and that ends the refusal.
        assert_eq!(
            check.check("Hey Jeff and again", &[]).await,
            for_assistant("and again")
        );
        assert_eq!(state_of(&summoner), SummoningState::Refusing);
        voice_assistant.answer("and again".into()).await.unwrap();
        state_sink.send(state_message(DeviceState::Listening));
        assert_eq!(state_of(&summoner), SummoningState::Idle);

        // A refusal that is spoken to the end ends as before.
        assert_eq!(
            check.check("Hey Jeff once more", &[]).await,
            for_assistant("once more")
        );
        assert_eq!(state_of(&summoner), SummoningState::Refusing);
        end_turn(&summoner, completed(), false);
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert!(ai.requests().is_empty());

        // The late end of an earlier, cut answer does not end a newer refusal, and a
        // request that is not being thought about never reaches the model.
        assert_eq!(
            check.check("Hey Jeff one last time", &[]).await,
            for_assistant("one last time")
        );
        assert_eq!(state_of(&summoner), SummoningState::Refusing);
        voice_assistant
            .finish(AnswerOutcome::Interrupted {
                heard_text: String::new(),
            })
            .await;
        assert_eq!(state_of(&summoner), SummoningState::Refusing);
        let start = voice_assistant
            .answer("one last time".into())
            .await
            .unwrap();
        let pieces: Vec<String> = futures::StreamExt::collect(start.pieces).await;
        assert_eq!(pieces, vec![GUESTS_REFUSED_SENTENCE.to_string()]);
        voice_assistant
            .finish(AnswerOutcome::Completed {
                answer_text: GUESTS_REFUSED_SENTENCE.to_string(),
            })
            .await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert!(voice_assistant.answer("late".into()).await.is_err());
        assert!(ai.requests().is_empty());
    }

    #[tokio::test]
    async fn a_follow_up_of_another_voice_sends_no_new_chip_and_keeps_the_first() {
        let (check, summoner, _, sent, turns) = household_rig(vec![
            SpeakerMatch::Person(PersonId("ana".into())),
            SpeakerMatch::Person(PersonId("bo".into())),
        ]);
        enrol_voiceprint(&check, "ana");
        enrol_voiceprint(&check, "bo");
        assert_eq!(
            check.check("Hey Jeff what time is it", &[]).await,
            for_assistant("what time is it")
        );
        assert_eq!(
            recognised_chips(&sent),
            vec![heem_protocol::speaker::SpeakerChipId(1)]
        );
        answer_ready(&summoner);
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        // Someone else talks over the answer: the summoner keeps the first speaker.
        assert_eq!(
            check.check("and tomorrow", &[]).await,
            for_assistant("and tomorrow")
        );
        assert_eq!(
            summoner.lock().unwrap().speaker(&kitchen()),
            Some(&Speaker::Person(PersonId("ana".into())))
        );
        assert_eq!(recognised_chips(&sent).len(), 1);
        // The first chip is still the device's, with the first person.
        let serial = summoner
            .lock()
            .unwrap()
            .open_conversation_serial(&kitchen())
            .unwrap();
        let kept = turns
            .take(
                &kitchen(),
                CONNECTION,
                heem_protocol::speaker::SpeakerChipId(1),
                serial,
            )
            .unwrap();
        assert_eq!(kept.person, PersonId("ana".into()));
    }

    #[tokio::test]
    async fn a_stop_word_while_thinking_ends_idle_when_the_speaker_wait_is_over() {
        let (check, summoner, _, _) = rig_with_owner(None);
        summoner
            .lock()
            .unwrap()
            .set_speaker_wait(&kitchen(), Some(100));
        check.check("Hey Jeff what time is it", &[]).await;
        answer_ready(&summoner);
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
        check.on_stop_word().await;
        // The summoner could not take it yet.
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
        // The loop's report that the answer was cut, then the speaker time-out.
        check
            .link()
            .end_turn_when_ready(true, AfterAnswer::AsSet)
            .await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);
    }

    #[tokio::test]
    async fn a_request_over_an_answer_the_device_has_not_reported_stopped_is_taken() {
        let (check, summoner, _, _) = rig();
        check.check("Hey Jeff what time is it", &[]).await;
        answer_ready(&summoner);
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        // The loop cut the answer, the stop report is not in, and the next words arrive.
        assert_eq!(
            check.check("and tomorrow", &[]).await,
            for_assistant("and tomorrow")
        );
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
        // The stop report then ends the cut answer: the request is not touched.
        assert!(check.link().take_talked_over_early());
    }

    #[tokio::test]
    async fn the_wake_phrase_of_a_second_assistant_goes_to_that_assistant() {
        let (check, summoner, _, _) = rig();
        let mut new = NewAssistant::default_household("Mia", "openrouter", "model");
        new.wake_phrases.push(AssistantWakePhrase {
            phrase: "hey mia".into(),
            other_spellings: Vec::new(),
        });
        let mia = check.assistants.create(new).unwrap();
        assert_eq!(
            check.check("Hey Mia what time is it", &[]).await,
            for_assistant("what time is it")
        );
        assert_eq!(
            summoner.lock().unwrap().assistant(&kitchen()),
            Some(&mia.id)
        );
    }

    #[test]
    fn listening_window_is_the_stored_row_or_eight_seconds() {
        let database = Database::open_in_memory().unwrap();
        let assistants = AssistantStore::new(
            database.clone(),
            Arc::new(RunningClock(std::time::Instant::now())),
        );
        let made = assistants
            .create(NewAssistant::default_household(
                "Jeff",
                "openrouter",
                "model",
            ))
            .unwrap();
        assert_eq!(
            listen_after_wake_of(&database, &made.id),
            Duration::from_secs(8)
        );
        database
            .with(|connection| {
                connection.execute(
                    "INSERT INTO assistant_listening_windows (assistant_id, listen_after_wake_ms)
                     VALUES (?1, 300)",
                    [&made.id.0],
                )
            })
            .unwrap();
        assert_eq!(
            listen_after_wake_of(&database, &made.id),
            Duration::from_millis(300)
        );
    }

    #[test]
    fn muting_tells_the_device_and_ending_the_call_sends_closed() {
        let (check, summoner, _, sent) = rig();
        let link = check.link();
        // With nothing open a late mute is ignored: the wake word must be heard.
        link.set_muted(true);
        assert!(!link.muted_flag().load(Ordering::SeqCst));
        // A typed request opens a conversation, and the device is not told of it here.
        summoner
            .lock()
            .unwrap()
            .on_typed(&kitchen(), check.assistant.clone(), Speaker::Guest);
        link.set_muted(true);
        assert!(summoner.lock().unwrap().muted(&kitchen()));
        assert!(link.muted_flag().load(Ordering::SeqCst));
        let muted_sent = |sent: &Sent| {
            sent.0
                .lock()
                .unwrap()
                .iter()
                .filter_map(|envelope| envelope.decode::<VoiceState>())
                .map(|message| message.unwrap().muted)
                .collect::<Vec<bool>>()
        };
        assert_eq!(muted_sent(&sent), vec![true]);

        link.end_call(None);
        assert!(!summoner.lock().unwrap().muted(&kitchen()));
        assert!(!link.muted_flag().load(Ordering::SeqCst));
        assert_eq!(muted_sent(&sent), vec![true, false]);
        let last = sent.0.lock().unwrap().last().cloned().unwrap();
        assert_eq!(last.kind, Closed::TYPE);
    }

    #[tokio::test]
    async fn nothing_of_an_ended_session_passes_or_moves_a_later_call() {
        let (check, summoner, sink, sent) = rig();
        let link = check.link();
        link.end_call(None);
        // Nothing follows voice.closed.
        let count = sent.0.lock().unwrap().len();
        sink.send_binary(vec![1, 2, 3]);
        sink.send(state_message(DeviceState::Speaking));
        sink.refresh();
        assert_eq!(sent.0.lock().unwrap().len(), count);
        // A later call starts on the same summoner (the new session).
        summoner.lock().unwrap().on_call_started(
            &kitchen(),
            check.assistant.clone(),
            Some(Speaker::Person(PersonId("ian".into()))),
        );
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        // A request of the ended session is not taken and moves nothing.
        assert_eq!(
            check.check("what time is it", &[]).await,
            SummonVerdict::NotForAssistant
        );
        assert_eq!(
            check.check("hey jeff", &[]).await,
            SummonVerdict::NotForAssistant
        );
        assert_eq!(state_of(&summoner), SummoningState::Listening);
    }

    /// The answer side of the check's session, over a model that is never asked.
    fn answer_side(
        check: &SummonerCheck,
        summoner: &Arc<Mutex<Summoner>>,
        state_sink: &Arc<DeviceStateSink>,
    ) -> (ConversationVoiceAssistant, tempfile::TempDir) {
        answer_side_over(
            check,
            summoner,
            state_sink,
            Arc::new(heem_core::fakes::ScriptedAiProvider::new(Vec::new())),
        )
    }

    /// The answer side of the check's session, over this model.
    fn answer_side_over(
        check: &SummonerCheck,
        summoner: &Arc<Mutex<Summoner>>,
        state_sink: &Arc<DeviceStateSink>,
        model: Arc<heem_core::fakes::ScriptedAiProvider>,
    ) -> (ConversationVoiceAssistant, tempfile::TempDir) {
        let database = check.link().database.clone();
        let folder = tempfile::tempdir().unwrap();
        let providers = crate::conversation::AiProviders::new(
            crate::vault::Vault::open(folder.path().join("vault.json")).unwrap(),
        );
        providers.insert("openrouter", model);
        let conversations = Arc::new(Conversations::new(
            database.clone(),
            Arc::new(RunningClock(std::time::Instant::now())),
            check.assistants.clone(),
            providers,
            Arc::new(heem_modules::Gateway::new(Arc::new(
                heem_core::fakes::FakePermissionCheck::allow_all(),
            ))),
        ));
        let answer_side = ConversationVoiceAssistant::new(
            conversations,
            identity_of(&database),
            TurnOrigin {
                actor: heem_core::ports::permission::Actor {
                    device: kitchen(),
                    person: None,
                    role: None,
                },
                capabilities: heem_protocol::session::Capabilities::default(),
                speaker_is_known: true,
            },
            check.assistant.clone(),
            summoner.clone(),
            check.speaker.policy,
            state_sink.clone(),
            check.assistants.clone(),
            database,
            check.link(),
        );
        (answer_side, folder)
    }

    /// The device speaks a reply, and has been told so.
    async fn speaking_device() -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        Arc<DeviceStateSink>,
        Arc<Sent>,
    ) {
        let (check, summoner, state_sink, sent) = rig();
        check.check("Hey Jeff what time is it", &[]).await;
        answer_ready(&summoner);
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        state_sink.send(state_message(DeviceState::Speaking));
        assert_eq!(sent.states().last(), Some(&DeviceState::Speaking));
        (check, summoner, state_sink, sent)
    }

    #[tokio::test]
    async fn a_tap_over_a_reply_tells_the_device_nothing() {
        let (check, summoner, _, sent) = speaking_device().await;
        let told = sent.states();

        assert!(check.on_push_to_talk_pressed().await);
        assert!(
            check
                .link()
                .push_to_talk_assistant
                .lock()
                .unwrap()
                .is_some()
        );
        assert_eq!(sent.states(), told);
        check.on_push_to_talk_ended(false).await;
        assert!(
            check
                .link()
                .push_to_talk_assistant
                .lock()
                .unwrap()
                .is_none()
        );
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        assert_eq!(sent.states(), told);
    }

    #[tokio::test]
    async fn words_over_a_reply_listen_and_the_late_end_of_the_cut_reply_leaves_the_hold() {
        let (check, summoner, state_sink, sent) = speaking_device().await;
        // A listen timer of 30 ms would end the hold at once.
        set_listening_window(&check, 30);
        let (answer_side, _folder) = answer_side(&check, &summoner, &check.state_sink);

        assert!(check.on_push_to_talk_pressed().await);
        // The loop heard words and cuts the reply: the device listens first.
        check.on_push_to_talk_listening(true).await;
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        // The check does not tell the device: that would overtake the reply's last frames.
        assert_eq!(sent.states().last(), Some(&DeviceState::Speaking));
        // The loop does, behind those frames.
        state_sink.send(state_message(DeviceState::Listening));
        assert_eq!(sent.states().last(), Some(&DeviceState::Listening));
        let told = sent.states();
        // A lone-wake wait that was judged over just before the press ends nothing now.
        check.link().end_lone_wake();

        // The device's stop report ends the cut reply: the new turn is left alone.
        answer_side
            .finish(AnswerOutcome::Interrupted {
                heard_text: "it is".into(),
            })
            .await;
        // An end that comes without the mark would start the timer: the hold has none.
        check.link().start_listen_timer();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        assert_eq!(sent.states(), told);

        // Let go with nothing said: the device goes Idle, and the loop's word says so.
        check.on_push_to_talk_ended(false).await;
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        state_sink.send(state_message(DeviceState::Listening));
        assert_eq!(sent.states().last(), Some(&DeviceState::Idle));
    }

    #[tokio::test]
    async fn a_press_between_the_turns_goes_to_the_assistant_of_the_open_conversation() {
        let (check, summoner, _, _) = rig();
        // The second assistant of the device was woken, and its reply is over.
        let mut second = NewAssistant::default_household("Ada", "openrouter", "model");
        second.wake_phrases.push(AssistantWakePhrase {
            phrase: "hello ada".into(),
            other_spellings: Vec::new(),
        });
        let ada = check.assistants.create(second).unwrap().id;
        check.check("Hello Ada what time is it", &[]).await;
        answer_ready(&summoner);
        summoner.lock().unwrap().on_speaking_done(&kitchen(), false);
        assert_eq!(state_of(&summoner), SummoningState::Idle);

        assert!(check.on_push_to_talk_pressed().await);
        assert_eq!(summoner.lock().unwrap().assistant(&kitchen()), Some(&ada));
        check.on_push_to_talk_ended(false).await;

        // With no conversation open it is the first assistant again.
        summoner.lock().unwrap().on_call_ended(&kitchen());
        assert!(check.on_push_to_talk_pressed().await);
        assert_eq!(
            summoner.lock().unwrap().assistant(&kitchen()),
            Some(&check.assistant)
        );
    }
}
