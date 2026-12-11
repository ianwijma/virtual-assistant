//! Starting a device's voice loop: the engines the server holds, the assistant that answers
//! through the conversation, and the check that says whether heard speech is for the assistant.

use std::sync::{Arc, Mutex, RwLock};

use heem_core::character::TagOffer;
use heem_core::ports::clock::Clock;
use heem_core::ports::speaker_match::SpeakerMatcher;
use heem_core::ports::speech_to_text::{SpeechToText, SttSettings};
use heem_core::ports::text_to_speech::{TextToSpeech, Voice};
use heem_core::ports::wake_word::{WakeDetection, WakePhrase};
use heem_core::ports::{PortError, Stream};
use heem_core::settings::{SPEECH_LANGUAGE, SPEECH_VOICE, SettingOwner};
use heem_protocol::ids::{AssistantId, DeviceId};
use heem_voice::stream::{
    AnswerOutcome, InterruptionSettings, SpeechGate, SummonCheck, SummonVerdict, VoiceAssistant,
};
use heem_voice::wake::{WakeSensitivity, best_match};

use crate::assistants::{Assistant, AssistantStore};
use crate::conversation::{Conversations, SpokenEnding, TurnOrigin};
use crate::db::Database;
use crate::enrolment::{DatabaseVoiceStore, Enrolment};
use crate::settings::SqliteSettingStore;
use crate::summoning::Summoner;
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
        }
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
        let parts = VoiceParts {
            stt: engines.speech_to_text,
            tts: engines.text_to_speech,
            voice: self.voice_for(&record),
            stt_settings: SttSettings {
                language: self.household_text(SPEECH_LANGUAGE, DEFAULT_SPEECH_LANGUAGE),
                early_end_ms: EARLY_END_MS,
                end_ms: END_MS,
            },
            assistant: Arc::new(ConversationVoiceAssistant::new(
                self.conversations.clone(),
                origin,
                assistant.clone(),
                self.summoner.clone(),
            )),
            summon_check: Arc::new(SummonerCheck::new(
                device.clone(),
                assistant.clone(),
                self.assistants.clone(),
                self.summoner.clone(),
                self.wake_sensitivity.clone(),
            )),
            gate: (engines.speech_gate)(),
            clock: self.clock.clone(),
            interruption: InterruptionSettings::default(),
            timelines: VoiceTimelines::new(self.database.clone(), self.clock.clone())
                .with_origin(device, person),
        };
        // No server code builds an offer from an assistant's figure yet: the offer
        // allows the general tags only.
        let offer = TagOffer::new(true, None);
        let context = TagLogContext {
            assistant: record.name.clone(),
            figure: record
                .figure
                .as_ref()
                .map(|figure| figure.figure_id.clone()),
            model: record.model_name.clone(),
        };
        let (parts, tagged_sink) = attach(parts, sink, offer, context);
        Some(VoiceSession::start(parts, tagged_sink))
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

/// Answers the voice loop through the conversation, and tells the summoner how the
/// answer ended.
struct ConversationVoiceAssistant {
    conversations: Arc<Conversations>,
    origin: TurnOrigin,
    assistant: AssistantId,
    summoner: Arc<Mutex<Summoner>>,
    /// The spoken turn that waits to be finished.
    pending: Mutex<Option<SpokenEnding>>,
}

impl ConversationVoiceAssistant {
    fn new(
        conversations: Arc<Conversations>,
        origin: TurnOrigin,
        assistant: AssistantId,
        summoner: Arc<Mutex<Summoner>>,
    ) -> Self {
        Self {
            conversations,
            origin,
            assistant,
            summoner,
            pending: Mutex::new(None),
        }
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
        let turn = self
            .conversations
            .spoken(self.origin.clone(), self.assistant.clone(), request_text)
            .await?;
        *self.pending.lock().unwrap() = Some(turn.ending);
        Ok(turn.pieces)
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        let device = &self.origin.actor.device;
        {
            let mut summoner = self.summoner.lock().unwrap();
            match &outcome {
                // No "keep listening" tag is read here: the device goes idle.
                AnswerOutcome::Completed { .. } => summoner.on_speaking_done(device, false),
                AnswerOutcome::Interrupted { .. } => summoner.on_talked_over(device),
            }
        }
        let ending = self.pending.lock().unwrap().take();
        if let Some(ending) = ending {
            ending.finish(outcome).await;
        }
    }
}

/// Says whether heard speech is for the assistant: while a conversation is open on the
/// device, or when the text holds one of the assistant's wake phrases.
pub struct SummonerCheck {
    device: DeviceId,
    assistant: AssistantId,
    assistants: Arc<AssistantStore>,
    summoner: Arc<Mutex<Summoner>>,
    wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
}

impl SummonerCheck {
    /// A check for one device and one assistant.
    pub fn new(
        device: DeviceId,
        assistant: AssistantId,
        assistants: Arc<AssistantStore>,
        summoner: Arc<Mutex<Summoner>>,
        wake_sensitivity: Arc<RwLock<WakeSensitivity>>,
    ) -> Self {
        Self {
            device,
            assistant,
            assistants,
            summoner,
            wake_sensitivity,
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
    async fn check(&self, heard_text: &str) -> SummonVerdict {
        if is_stop_word(heard_text) {
            self.summoner.lock().unwrap().on_stop_word(&self.device);
            return SummonVerdict::NotForAssistant;
        }
        if self
            .summoner
            .lock()
            .unwrap()
            .conversation_open(&self.device)
        {
            return SummonVerdict::ForAssistant {
                request_text: heard_text.to_string(),
            };
        }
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
        // The wake phrase alone opens the conversation; the request comes next.
        if request_text.is_empty() {
            SummonVerdict::NotForAssistant
        } else {
            SummonVerdict::ForAssistant { request_text }
        }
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
    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;
    use crate::assistants::{AssistantWakePhrase, NewAssistant};
    use crate::summoning::{
        HeardBest, SummoningLog, SummoningLogEntry, SummoningSettings, SummoningState,
    };

    struct NoLog;

    impl SummoningLog for NoLog {
        fn record(&self, _entry: SummoningLogEntry) {}
    }

    fn check_for_assistant_with_wake_phrase() -> (SummonerCheck, Arc<Mutex<Summoner>>) {
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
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
            Arc::new(NoLog),
            Box::new(HeardBest),
        )));
        let check = SummonerCheck::new(
            DeviceId("kitchen".into()),
            made.id,
            assistants,
            summoner.clone(),
            Arc::new(RwLock::new(WakeSensitivity::new(0.8))),
        );
        (check, summoner)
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

    #[tokio::test]
    async fn the_stop_word_is_never_for_the_assistant() {
        let (check, summoner) = check_for_assistant_with_wake_phrase();
        assert_eq!(check.check("Stop.").await, SummonVerdict::NotForAssistant);
        // The summoner heard it: the device is still idle, and nothing was answered.
        let state = summoner.lock().unwrap().state(&DeviceId("kitchen".into()));
        assert_eq!(state, SummoningState::Idle);
    }
}
