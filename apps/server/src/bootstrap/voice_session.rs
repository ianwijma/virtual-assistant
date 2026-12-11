//! Starting a device's voice loop: the engines the server holds, the assistant that answers
//! through the conversation, and the check that says whether heard speech is for the assistant.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;

use heem_core::character::{TagOffer, figure_tags_from_manifest};
use heem_core::ports::clock::Clock;
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher};
use heem_core::ports::speech_to_text::{SpeechToText, SttSettings};
use heem_core::ports::text_to_speech::{TextToSpeech, Voice};
use heem_core::ports::wake_word::{WakeDetection, WakePhrase};
use heem_core::ports::{PortError, Stream};
use heem_core::settings::{GUESTS_ALLOWED, SPEECH_LANGUAGE, SPEECH_VOICE, SettingOwner};
use heem_protocol::character::TagEvent;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use heem_protocol::voice::{DeviceState, VoiceState};
use heem_protocol::{Envelope, Message, MessageId};
use heem_voice::stream::{
    AnswerOutcome, InterruptionSettings, SpeechGate, SummonCheck, SummonVerdict, VoiceAssistant,
};
use heem_voice::wake::{WakeSensitivity, best_match};

use crate::assistants::{Assistant, AssistantFigure, AssistantStore};
use crate::conversation::{Conversations, SpokenEnding, TurnOrigin};
use crate::db::Database;
use crate::enrolment::{DatabaseVoiceStore, Enrolment};
use crate::settings::SqliteSettingStore;
use crate::summoning::{GuestPolicy, Summoner, SummoningState};
use crate::tags::{TagLogContext, attach};
use crate::voice::{VoiceParts, VoiceSession, VoiceSink, VoiceTimelines};

/// The language heard when the household has not set one. The same as the admin speech test.
const DEFAULT_SPEECH_LANGUAGE: &str = "en";

/// The voice used when neither the assistant nor the household names one.
const DEFAULT_SPEECH_VOICE: &str = "amy";

/// Pause after which an early end of turn is reported. The same as the admin speech test.
const EARLY_END_MS: u32 = 300;

/// Pause after which the turn has ended. The same as the admin speech test.
const END_MS: u32 = 600;

/// The speech engines a voice loop runs on. Empty outside tests until the speech engines
/// are wired in the server.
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

/// What the server needs to start a voice loop for a device, and the engines it runs on.
pub struct VoiceWiring {
    engines: Mutex<Option<VoiceEngines>>,
    database: Database,
    clock: Arc<dyn Clock>,
    assistants: Arc<AssistantStore>,
    conversations: Arc<Conversations>,
    summoner: Arc<Mutex<Summoner>>,
    voice_store: Arc<DatabaseVoiceStore>,
    wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
    settings: SqliteSettingStore,
    listen_after_wake: Mutex<Duration>,
}

impl VoiceWiring {
    /// Wiring with no engines: no voice loop starts until [`Self::set_engines`].
    pub fn new(
        database: Database,
        clock: Arc<dyn Clock>,
        assistants: Arc<AssistantStore>,
        conversations: Arc<Conversations>,
        summoner: Arc<Mutex<Summoner>>,
        voice_store: Arc<DatabaseVoiceStore>,
        wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
    ) -> Self {
        Self {
            engines: Mutex::new(None),
            settings: SqliteSettingStore::new(database.clone()),
            database,
            clock,
            assistants,
            conversations,
            summoner,
            voice_store,
            wake_sensitivity,
            listen_after_wake: Mutex::new(LISTEN_AFTER_WAKE_DEFAULT),
        }
    }

    /// How long a device listens after a wake word with nothing after it, for the voice
    /// loops started from now on. Tests use a short time.
    pub fn set_listen_after_wake(&self, listen_after_wake: Duration) {
        *self.listen_after_wake.lock().unwrap() = listen_after_wake;
    }

    /// Give the server its speech engines. They are kept in memory only.
    pub fn set_engines(&self, engines: VoiceEngines) {
        *self.engines.lock().unwrap() = Some(engines);
    }

    /// Enrolment over the voice store and the matcher. `None` when there are no engines.
    pub fn enrolment(&self) -> Option<Enrolment> {
        let engines = self.engines.lock().unwrap().clone()?;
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
        origin: TurnOrigin,
        assistant: AssistantId,
        sink: Arc<dyn VoiceSink>,
    ) -> Option<VoiceSession> {
        let engines = self.engines.lock().unwrap().clone()?;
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
        let offer = tag_offer_for(record.figure.as_ref());
        let voice_assistant = Arc::new(ConversationVoiceAssistant::new(
            self.conversations.clone(),
            origin,
            assistant.clone(),
            self.summoner.clone(),
            policy,
            state_sink.clone(),
            offer.prompt_section(),
        ));
        let parts = VoiceParts {
            stt: engines.speech_to_text,
            tts: engines.text_to_speech,
            voice: self.voice_for(&record),
            stt_settings: SttSettings {
                language: self.household_text(SPEECH_LANGUAGE, DEFAULT_SPEECH_LANGUAGE),
                early_end_ms: EARLY_END_MS,
                end_ms: END_MS,
            },
            assistant: voice_assistant,
            summon_check: Arc::new(
                SummonerCheck::new(
                    device.clone(),
                    assistant.clone(),
                    self.assistants.clone(),
                    self.summoner.clone(),
                    self.wake_sensitivity.clone(),
                    SpeakerOfRequest {
                        owner: person.clone(),
                        policy,
                    },
                    state_sink.clone(),
                )
                .with_listen_after_wake(*self.listen_after_wake.lock().unwrap()),
            ),
            gate: (engines.speech_gate)(),
            clock: self.clock.clone(),
            interruption: InterruptionSettings::default(),
            timelines: VoiceTimelines::new(self.database.clone(), self.clock.clone())
                .with_origin(device, person),
        };
        let context = TagLogContext {
            assistant: record.name.clone(),
            figure: record
                .figure
                .as_ref()
                .map(|figure| figure.figure_id.clone()),
            model: record.model_name.clone(),
        };
        // The tags send their messages through the state sink, which hears `listen` and
        // turns the loop's `Listening` into the summoner's state.
        let (parts, tagged_sink) = attach(parts, state_sink.clone(), offer, context);
        state_sink.set_upper(tagged_sink.clone());
        Some(VoiceSession::start(parts, tagged_sink))
    }

    /// Guests are allowed for this owner (the household or a device), unless its
    /// setting says no.
    fn guests_allowed(&self, owner: &SettingOwner) -> bool {
        match self.settings.value(owner, GUESTS_ALLOWED) {
            Ok(Some(value)) => value.as_bool().unwrap_or(true),
            Ok(None) => true,
            Err(error) => {
                tracing::warn!(%error, "cannot read the guest setting");
                true
            }
        }
    }

    /// The assistant's voice, else the household's, else the default.
    fn voice_for(&self, assistant: &Assistant) -> Voice {
        let id = assistant
            .voice_id
            .clone()
            .unwrap_or_else(|| self.household_text(SPEECH_VOICE, DEFAULT_SPEECH_VOICE));
        Voice {
            id,
            language: assistant.language.clone(),
        }
    }

    /// A text setting of the household, or `fallback` when it is not set.
    fn household_text(&self, setting_key: &str, fallback: &str) -> String {
        match self.settings.value(&SettingOwner::Household, setting_key) {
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
}

// Interim value (decision 1386 in docs/decisions.md): how long a device listens after a
// wake word with nothing after it. Its storage is open question 34.
const LISTEN_AFTER_WAKE_DEFAULT: Duration = Duration::from_secs(8);

// The `figure.toml` of the figures that ship with the project. A stored figure is only a
// name and its choices; no table holds a manifest yet (reported as a question).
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
fn tag_offer_for(figure: Option<&AssistantFigure>) -> TagOffer {
    let tags = figure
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
    TagOffer::new(true, tags)
}

/// Answers the voice loop through the conversation, and tells the summoner how the
/// answer ended.
struct ConversationVoiceAssistant {
    conversations: Arc<Conversations>,
    origin: TurnOrigin,
    assistant: AssistantId,
    summoner: Arc<Mutex<Summoner>>,
    /// The switches that decide whether an unrecognised voice may carry on as a guest.
    policy: GuestPolicy,
    /// Hears whether the answer asked to keep listening.
    state_sink: Arc<DeviceStateSink>,
    /// The spoken turn that waits to be finished.
    pending: Mutex<Option<SpokenEnding>>,
    /// The tags the model may write, added to the instructions of every spoken turn.
    tag_section: String,
}

impl ConversationVoiceAssistant {
    fn new(
        conversations: Arc<Conversations>,
        origin: TurnOrigin,
        assistant: AssistantId,
        summoner: Arc<Mutex<Summoner>>,
        policy: GuestPolicy,
        state_sink: Arc<DeviceStateSink>,
        tag_section: String,
    ) -> Self {
        Self {
            conversations,
            origin,
            assistant,
            summoner,
            policy,
            state_sink,
            pending: Mutex::new(None),
            tag_section,
        }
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

/// How the summoner learns that an answer ended, and how the device is told.
fn end_turn_in_summoner(
    summoner: &Mutex<Summoner>,
    device: &DeviceId,
    outcome: &AnswerOutcome,
    keep_listening: bool,
) {
    let mut summoner = summoner.lock().unwrap();
    let state = summoner.state(device);
    match outcome {
        AnswerOutcome::Completed { .. } if state == SummoningState::Refusing => {
            summoner.on_refusal_spoken(device);
        }
        AnswerOutcome::Completed { .. } => summoner.on_speaking_done(device, keep_listening),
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
    async fn answer(&self, request_text: String) -> Result<Stream<'static, String>, PortError> {
        // An earlier answer that was never finished ended without being heard.
        let earlier = self.pending.lock().unwrap().take();
        if let Some(earlier) = earlier {
            earlier
                .finish(AnswerOutcome::Interrupted {
                    heard_text: String::new(),
                })
                .await;
        }
        // A `listen` tag left from an earlier answer does not count for this one.
        self.state_sink.take_listen_heard();
        let device = &self.origin.actor.device;
        let turn = match self
            .conversations
            // The tag section comes from the startup's tag offer (decision 1385).
            .spoken(
                self.origin.clone(),
                self.assistant.clone(),
                request_text,
                self.tag_section.clone(),
            )
            .await
        {
            Ok(turn) => turn,
            Err(error) => {
                self.summoner.lock().unwrap().on_answer_failed(device);
                self.state_sink.refresh();
                return Err(error);
            }
        };
        *self.pending.lock().unwrap() = Some(turn.ending);
        let still_thinking = {
            let mut summoner = self.summoner.lock().unwrap();
            summoner.on_answer_ready(device, &self.policy);
            summoner.state(device) == SummoningState::Thinking
        };
        if still_thinking {
            self.tick_while_thinking();
        }
        Ok(turn.pieces)
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        let device = &self.origin.actor.device;
        // The tags send `listen` before the loop calls `finish`.
        let keep_listening = self.state_sink.take_listen_heard();
        end_turn_in_summoner(&self.summoner, device, &outcome, keep_listening);
        if matches!(outcome, AnswerOutcome::Interrupted { .. }) {
            // The loop's own state message came before this: say where the device is now.
            self.state_sink.refresh();
        }
        let ending = self.pending.lock().unwrap().take();
        if let Some(ending) = ending {
            ending.finish(outcome).await;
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
    /// How long the device listens after a wake word with nothing after it.
    listen_after_wake: Duration,
    /// Counts the wake words and the requests, so a timer knows whether it is still the
    /// same wake that waits.
    wake_count: Arc<AtomicU64>,
}

impl SummonerCheck {
    /// A check for one device and one assistant.
    pub fn new(
        device: DeviceId,
        assistant: AssistantId,
        assistants: Arc<AssistantStore>,
        summoner: Arc<Mutex<Summoner>>,
        wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
        speaker: SpeakerOfRequest,
        state_sink: Arc<DeviceStateSink>,
    ) -> Self {
        Self {
            device,
            assistant,
            assistants,
            summoner,
            wake_sensitivity,
            speaker,
            state_sink,
            listen_after_wake: LISTEN_AFTER_WAKE_DEFAULT,
            wake_count: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Change how long the device listens after a wake word with nothing after it.
    pub fn with_listen_after_wake(mut self, listen_after_wake: Duration) -> Self {
        self.listen_after_wake = listen_after_wake;
        self
    }

    /// After a lone wake word: when the time is up and the device still listens from that
    /// same wake, nothing was said. The wake is false and the device goes Idle.
    fn end_lone_wake_later(&self) {
        let wake = self.wake_count.fetch_add(1, Ordering::SeqCst) + 1;
        let wake_count = self.wake_count.clone();
        let summoner = self.summoner.clone();
        let state_sink = self.state_sink.clone();
        let device = self.device.clone();
        let wait = self.listen_after_wake;
        tokio::spawn(async move {
            tokio::time::sleep(wait).await;
            if wake_count.load(Ordering::SeqCst) != wake {
                return;
            }
            {
                let mut summoner = summoner.lock().unwrap();
                summoner.tick();
                if summoner.state(&device) != SummoningState::Listening {
                    return;
                }
                summoner.on_request_end(&device, false);
            }
            state_sink.refresh();
        });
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
    fn take_request(&self, request_text: String) -> SummonVerdict {
        // A request ends the wait of a lone wake word.
        self.wake_count.fetch_add(1, Ordering::SeqCst);
        let mut summoner = self.summoner.lock().unwrap();
        // A household device has no match yet: the summoner's time-out decides.
        if let Some(owner) = &self.speaker.owner {
            summoner.on_speaker(
                &self.device,
                SpeakerMatch::Person(owner.clone()),
                &self.speaker.policy,
            );
        }
        summoner.on_request_end(&self.device, true);
        if summoner.state(&self.device) == SummoningState::Thinking {
            SummonVerdict::ForAssistant { request_text }
        } else {
            SummonVerdict::NotForAssistant
        }
    }

    /// The wake phrase is in the text: wake the device and see whether it answers.
    async fn wake(&self, heard_text: &str) -> SummonVerdict {
        let phrases = self.wake_phrases();
        let sensitivity = self
            .wake_sensitivity
            .read()
            .unwrap()
            .for_device(&self.device);
        let Some(found) =
            best_match(heard_text, &phrases).filter(|found| found.score >= sensitivity)
        else {
            return SummonVerdict::NotForAssistant;
        };
        let request_text = strip_wake_phrase(heard_text, &found.spelling);
        self.summoner.lock().unwrap().on_wake(
            &self.device,
            WakeDetection {
                assistant: found.assistant,
                phrase: found.spelling,
                score: found.score,
                at_sample: 0,
            },
        );
        if self.wait_for_choice().await != SummoningState::Listening {
            // Another device answers.
            return SummonVerdict::NotForAssistant;
        }
        // The device now listens, wherever the request comes from.
        self.state_sink.refresh();
        if request_text.is_empty() {
            // The wake phrase alone: the next thing said is the request, until the time is up.
            self.end_lone_wake_later();
            SummonVerdict::NotForAssistant
        } else {
            self.take_request(request_text)
        }
    }

    /// The assistant's wake phrases, as the matcher takes them.
    fn wake_phrases(&self) -> Vec<WakePhrase> {
        match self.assistants.get(&self.assistant) {
            Ok(Some(record)) => record
                .wake_phrases
                .iter()
                .map(|phrase| WakePhrase {
                    assistant: self.assistant.clone(),
                    spellings: phrase.spellings(),
                })
                .collect(),
            Ok(None) => Vec::new(),
            Err(error) => {
                tracing::warn!(%error, "cannot read the wake phrases");
                Vec::new()
            }
        }
    }
}

#[async_trait::async_trait]
impl SummonCheck for SummonerCheck {
    async fn on_stop_word(&self) {
        // The loop cut the answer: the device goes Idle and is told so.
        self.summoner.lock().unwrap().on_stop_word(&self.device);
        self.state_sink.refresh();
    }

    async fn check(&self, heard_text: &str) -> SummonVerdict {
        if is_stop_word(heard_text) {
            self.summoner.lock().unwrap().on_stop_word(&self.device);
            return SummonVerdict::NotForAssistant;
        }
        match self.state_now() {
            // Nobody called the device: only the wake phrase makes the speech a request.
            SummoningState::Idle => self.wake(heard_text).await,
            // The wake phrase came alone, or the person talked over the answer: the
            // whole text is the request.
            SummoningState::Listening => self.take_request(heard_text.to_string()),
            // Speech in a follow-up window is a request without the wake phrase.
            SummoningState::FollowUp => {
                self.summoner.lock().unwrap().on_speech(&self.device);
                if self.state_now() == SummoningState::Listening {
                    self.take_request(heard_text.to_string())
                } else {
                    SummonVerdict::NotForAssistant
                }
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

/// The sink of one device. It tells the summoner's state to the device in place of the
/// voice loop's `Listening`, drops a state the device already has, and hears whether the
/// answer asked to keep listening.
pub struct DeviceStateSink {
    device: DeviceId,
    inner: Arc<dyn VoiceSink>,
    summoner: Arc<Mutex<Summoner>>,
    /// What the device was last told: the state and whether it winds down.
    last_sent: Mutex<(DeviceState, bool)>,
    /// The answer carried the `listen` tag.
    listen_heard: AtomicBool,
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
            listen_heard: AtomicBool::new(false),
            upper: OnceLock::new(),
        }
    }

    /// The sink that sends through this one, used to say where the device is now.
    fn set_upper(&self, upper: Arc<dyn VoiceSink>) {
        let _ = self.upper.set(upper);
    }

    /// Whether the answer asked to keep listening. Forgets it.
    fn take_listen_heard(&self) -> bool {
        self.listen_heard.swap(false, Ordering::SeqCst)
    }

    /// Tell the device the summoner's state, when the device does not have it yet.
    fn refresh(&self) {
        let Some(upper) = self.upper.get() else {
            return;
        };
        let message = VoiceState {
            state: DeviceState::Listening,
            muted: false,
            winding_down: false,
            notification_arrived: false,
        };
        // The id is given by the sink the tags made.
        if let Ok(envelope) = Envelope::new(MessageId(0), &message) {
            upper.send(envelope);
        }
    }

    /// The state the device shows for the summoner's state.
    fn device_state(&self) -> (DeviceState, bool) {
        let summoner = self.summoner.lock().unwrap();
        let state = match summoner.state(&self.device) {
            // Before the round ends the device is not yet called.
            SummoningState::Idle | SummoningState::ChoosingDevice => DeviceState::Idle,
            SummoningState::Listening => DeviceState::Listening,
            SummoningState::Refusing => DeviceState::Refusing,
            SummoningState::Thinking => DeviceState::Thinking,
            SummoningState::Speaking => DeviceState::Speaking,
            SummoningState::FollowUp => DeviceState::FollowUp,
            SummoningState::Ringing => DeviceState::Ringing,
        };
        (state, summoner.winding_down(&self.device))
    }
}

impl VoiceSink for DeviceStateSink {
    fn send_binary(&self, bytes: Vec<u8>) {
        self.inner.send_binary(bytes);
    }

    fn send(&self, mut envelope: Envelope) {
        if envelope.kind == TagEvent::TYPE {
            if let Some(Ok(event)) = envelope.decode::<TagEvent>()
                && event.tag == "listen"
            {
                self.listen_heard.store(true, Ordering::SeqCst);
            }
        } else if envelope.kind == VoiceState::TYPE
            && let Some(Ok(mut message)) = envelope.decode::<VoiceState>()
        {
            // The loop says Listening whenever it listens, also to speech that is not for
            // the assistant. The summoner knows what the device does.
            if message.state == DeviceState::Listening {
                let (state, winding_down) = self.device_state();
                // Speaking or Thinking here is only the summoner being behind: the loop
                // stops the speech (a talk-over) and the summoner learns it later. The
                // device must hear Listening, which is how it is told to stop speaking.
                message.state = match state {
                    DeviceState::Speaking | DeviceState::Thinking => DeviceState::Listening,
                    other => other,
                };
                message.winding_down = winding_down;
            }
            let mut last_sent = self.last_sent.lock().unwrap();
            let now = (message.state, message.winding_down);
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
fn is_stop_word(text: &str) -> bool {
    let words = words_with_ends(text);
    words.len() == 1 && words[0].0 == "stop"
}

/// What follows the wake phrase, without the punctuation and space after it. The phrase is
/// found where its words appear exactly; a looser match is taken to be at the start.
fn strip_wake_phrase(text: &str, spelling: &str) -> String {
    let words = words_with_ends(text);
    let wanted: Vec<String> = words_with_ends(spelling)
        .into_iter()
        .map(|(word, _)| word)
        .collect();
    let count = wanted.len();
    if count == 0 || words.len() < count {
        return text.trim().to_string();
    }
    let start = words
        .windows(count)
        .position(|window| window.iter().map(|(word, _)| word).eq(wanted.iter()))
        .unwrap_or(0);
    let end = words[start + count - 1].1;
    text[end..]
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
                winding_down: false,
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
        rig_with_owner(Some(PersonId("ian".into())))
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
        rig_with_log(owner, Arc::new(NoLog))
    }

    fn rig_with_log(
        owner: Option<PersonId>,
        log: Arc<dyn SummoningLog>,
    ) -> (
        SummonerCheck,
        Arc<Mutex<Summoner>>,
        Arc<DeviceStateSink>,
        Arc<Sent>,
    ) {
        let clock = Arc::new(RunningClock(std::time::Instant::now()));
        let assistants = Arc::new(AssistantStore::new(
            Database::open_in_memory().unwrap(),
            clock.clone(),
        ));
        let mut new = NewAssistant::default_household("Jeff", "openrouter", "model");
        new.wake_phrases.push(AssistantWakePhrase {
            phrase: "hey jeff".into(),
            other_spellings: Vec::new(),
        });
        let made = assistants.create(new).unwrap();
        let summoner = Arc::new(Mutex::new(Summoner::new(
            SummoningSettings::new(5_000),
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

    fn for_assistant(text: &str) -> SummonVerdict {
        SummonVerdict::ForAssistant {
            request_text: text.into(),
        }
    }

    fn end_turn(summoner: &Mutex<Summoner>, outcome: AnswerOutcome, keep_listening: bool) {
        end_turn_in_summoner(summoner, &kitchen(), &outcome, keep_listening);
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
            check.check("Hey Jeff").await,
            SummonVerdict::NotForAssistant
        );
        assert_eq!(state_of(&summoner), SummoningState::Listening);
        assert_eq!(
            check.check("what time is it").await,
            for_assistant("what time is it")
        );
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
    }

    #[tokio::test]
    async fn after_the_answer_the_device_is_idle_and_needs_the_wake_phrase_again() {
        let (check, summoner, _, _) = rig();
        assert_eq!(
            check.check("Hey Jeff what time is it").await,
            for_assistant("what time is it")
        );
        answer_ready(&summoner);
        assert_eq!(state_of(&summoner), SummoningState::Speaking);
        end_turn(&summoner, completed(), false);
        assert_eq!(state_of(&summoner), SummoningState::Idle);
        assert_eq!(
            check.check("what time is it").await,
            SummonVerdict::NotForAssistant
        );
    }

    #[tokio::test]
    async fn talking_over_the_answer_makes_the_next_speech_the_request() {
        let (check, summoner, _, _) = rig();
        check.check("Hey Jeff what time is it").await;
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
            check.check("and tomorrow").await,
            for_assistant("and tomorrow")
        );
    }

    #[tokio::test]
    async fn an_answer_that_asks_to_keep_listening_opens_a_follow_up() {
        let (check, summoner, _, _) = rig();
        check.check("Hey Jeff what time is it").await;
        answer_ready(&summoner);
        end_turn(&summoner, completed(), true);
        assert_eq!(state_of(&summoner), SummoningState::FollowUp);
        assert_eq!(check.check("yes").await, for_assistant("yes"));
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
        assert!(state_sink.take_listen_heard());
        assert!(!state_sink.take_listen_heard());
    }

    #[tokio::test]
    async fn speech_without_the_wake_phrase_is_not_for_the_assistant() {
        let (check, _) = check_for_assistant_with_wake_phrase();
        assert_eq!(
            check.check("what time is it").await,
            SummonVerdict::NotForAssistant
        );
    }

    #[tokio::test]
    async fn the_wake_phrase_is_stripped_from_the_request() {
        let (check, _) = check_for_assistant_with_wake_phrase();
        assert_eq!(
            check.check("Hey Jeff, what time is it?").await,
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
    fn a_stored_figure_gives_its_tags_to_the_offer() {
        let figure = AssistantFigure {
            figure_id: "bee".into(),
            choices: Default::default(),
        };
        let with_figure = tag_offer_for(Some(&figure)).prompt_section();
        assert!(with_figure.contains("[[buzz]]"));
        assert!(with_figure.contains("[[listen]]"));
        let without = tag_offer_for(None).prompt_section();
        assert!(!without.contains("[[buzz]]"));
        assert!(without.contains("[[listen]]"));
    }

    #[tokio::test]
    async fn a_lone_wake_word_ends_idle_with_a_false_wake() {
        let log = Arc::new(RecordingLog::default());
        let (check, summoner, _, sent) = rig_with_log(Some(PersonId("ian".into())), log.clone());
        let check = check.with_listen_after_wake(Duration::from_millis(30));
        assert_eq!(
            check.check("Hey Jeff").await,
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
    async fn a_request_after_the_wake_word_is_not_cut_by_the_time_out() {
        let (check, summoner, _, _) = rig();
        let check = check.with_listen_after_wake(Duration::from_millis(30));
        check.check("Hey Jeff").await;
        assert_eq!(check.check("what time").await, for_assistant("what time"));
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(state_of(&summoner), SummoningState::Thinking);
    }

    #[tokio::test]
    async fn a_stop_word_while_speaking_ends_idle_not_listening() {
        let (check, summoner, _, sent) = rig();
        check.check("Hey Jeff what time is it").await;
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
        check.check("Hey Jeff what time is it").await;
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
        assert_eq!(check.check("Stop.").await, SummonVerdict::NotForAssistant);
        // The summoner heard it: the device is still idle, and nothing was answered.
        let state = summoner.lock().unwrap().state(&DeviceId("kitchen".into()));
        assert_eq!(state, SummoningState::Idle);
    }
}
