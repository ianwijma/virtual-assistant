//! The speech test messages of the admin panel. Admins only.
//!
//! The server holds one speech-to-text and one text-to-speech engine, given
//! to the admin handlers with [`Admin::set_speech_engines`]. Until then the
//! tests are refused with `service_failed`.

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use heem_core::ports::permission::Actor;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::{Clause, ElevenLabsSettings, TextToSpeech, Voice};
use heem_core::ports::wake_word::WakePhrase;
use heem_core::ports::{PortError, boxed};
use heem_core::settings::{SPEECH_VOICE, SettingOwner, TEXT_TO_SPEECH_PROVIDER};
use heem_protocol::Envelope;
use heem_protocol::admin::{
    AdminRefusedReason, ClosestWakePhrase, CloudTranscriptionProvider, ListVoices, ListedVoice,
    ParakeetState, TestTranscription, TestVoice, TestWakeWord, TranscriptionTested, TryWakePhrase,
    VoiceTested, VoicesListed, WakePhraseTried, WakeWordTested,
};
use heem_protocol::audio::{AudioFrame, FRAME_MS, FRAME_SAMPLES};
use heem_protocol::favourites::Favourite;
use heem_protocol::ids::AssistantId;
use heem_voice::audio::speech_as_heard;
use heem_voice::stream::{RequestSound, RequestWriter};
use heem_voice::wake::{DEFAULT_WAKE_SENSITIVITY, best_match};
use tokio::sync::OwnedSemaphorePermit;

use super::Admin;
use super::permit::admin_only;
use crate::assistants::AssistantWakePhrase;
use crate::assistants::cloud_voice_settings::are_valid;
use crate::voice::{
    CloudCompany, CloudWriter, WritingCompany, chosen_company, is_parakeet_chosen,
    names_in_the_house,
};

/// Parakeet on this server.
#[derive(Clone, Default)]
pub enum ParakeetEngine {
    /// Not chosen, not downloaded, or still loading.
    #[default]
    NotReady,
    /// In memory.
    Ready(Arc<dyn RequestWriter>),
    /// It cannot be loaded, for this reason, written for the admin.
    Failed(String),
}

/// The engines the speech tests run through. A side without a provider has
/// no engine.
#[derive(Clone, Default)]
pub struct SpeechEngines {
    /// Speaks the test sentence.
    pub text_to_speech: Option<Arc<dyn TextToSpeech>>,
    /// Hears the test clip.
    pub speech_to_text: Option<Arc<dyn SpeechToText>>,
    /// Parakeet, which writes down the requests while it is chosen.
    pub parakeet: ParakeetEngine,
    /// The voice the text to speech engine was loaded with.
    pub voice_id: Option<String>,
}

/// Loads a text to speech engine for a voice that is not saved yet.
pub type VoiceLoader = Arc<
    dyn Fn(String) -> futures::future::BoxFuture<'static, Result<Arc<dyn TextToSpeech>, String>>
        + Send
        + Sync,
>;

/// The most sound a test takes: 8 seconds, as long as the page listens
/// (apps/web-admin/src/pages/speech/microphone.ts).
const LONGEST_TEST_FRAMES: usize = 8 * 1000 / FRAME_MS as usize;

/// How long a test may take, with the wait for another test. The page waits a little longer.
const LONGEST_TEST: Duration = Duration::from_secs(20);

/// The sentence spoken when the admin gives none.
fn default_sentence(language: &str) -> &'static str {
    match language.split(['-', '_']).next().unwrap_or("") {
        "nl" => "Hallo, dit is je assistent.",
        "de" => "Hallo, das ist dein Assistent.",
        "fr" => "Bonjour, voici votre assistant.",
        "es" => "Hola, este es tu asistente.",
        _ => "Hello, this is your assistant.",
    }
}

impl Admin {
    /// Give the admin handlers the engines the speech tests run through.
    pub fn set_speech_engines(&self, engines: SpeechEngines) {
        *self.speech_engines.lock().unwrap() = Some(engines);
    }

    /// Give the admin handlers the voices an admin can choose. Until then the
    /// list is empty. `favourite` is filled in for the person who asks.
    pub fn set_voices(&self, voices: Vec<ListedVoice>) {
        *self.voices.lock().unwrap() = voices;
    }

    /// The engines the admin handlers hold now.
    pub fn speech_engines(&self) -> Option<SpeechEngines> {
        self.speech_engines.lock().unwrap().clone()
    }

    /// Set how a voice that is not saved yet is loaded for a voice test.
    pub fn set_voice_loader(&self, loader: VoiceLoader) {
        *self.voice_loader.lock().unwrap() = Some(loader);
    }

    pub(super) async fn handle_speech(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(
                actor,
                envelope.id,
                "only an admin may list voices and test speech",
            );
            return Ok(true);
        }
        let re = envelope.id;
        if envelope.kind == "speech.list_voices" {
            if self.decode::<ListVoices>(envelope).is_some() {
                let mut voices = self.voices.lock().unwrap().clone();
                let (cloud_voices, cloud_providers) = self.cloud_voices.list();
                voices.extend(cloud_voices);
                let favourites = self.favourites_of_actor(actor)?;
                for voice in &mut voices {
                    voice.favourite = favourites.contains(&Favourite::Voice {
                        voice_id: voice.voice_id.clone(),
                    });
                }
                self.reply(
                    actor,
                    re,
                    &VoicesListed {
                        voices,
                        cloud_providers,
                        transcription_providers: WritingCompany::ALL
                            .map(|company| CloudTranscriptionProvider {
                                provider_name: company.provider_name().to_string(),
                                key_secret_name: company.key_secret_name().to_string(),
                                has_key: company.key(&self.vault).is_some(),
                            })
                            .to_vec(),
                        parakeet: is_parakeet_chosen(self.settings.values()).then(|| {
                            match self.speech_engines().unwrap_or_default().parakeet {
                                ParakeetEngine::Ready(_) => ParakeetState::Ready,
                                ParakeetEngine::NotReady => ParakeetState::NotReady,
                                ParakeetEngine::Failed(reason) => ParakeetState::Failed { reason },
                            }
                        }),
                    },
                );
            }
            return Ok(true);
        }
        let engines = self.speech_engines.lock().unwrap().clone();
        let refuse_no_engines = || {
            self.refuse(
                actor,
                re,
                AdminRefusedReason::ServiceFailed,
                Some("this server has no speech engine".to_string()),
            )
        };
        match envelope.kind.as_str() {
            "speech.test_voice" => {
                let Some(message) = self.decode::<TestVoice>(envelope) else {
                    return Ok(true);
                };
                let elevenlabs = message.elevenlabs_voice.map(ElevenLabsSettings::from);
                if elevenlabs.as_ref().is_some_and(|one| !are_valid(one)) {
                    self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
                    return Ok(true);
                }
                let engines = engines.unwrap_or_default();
                let loader = self.voice_loader.lock().unwrap().clone();
                let is_cloud = CloudCompany::of_voice(&message.voice_id).is_some();
                let engine = match loader {
                    // The engine that is loaded speaks with another voice when the cloud
                    // fails, and a test must say so instead.
                    Some(loader) if is_cloud => match loader(message.voice_id.clone()).await {
                        Ok(engine) => engine,
                        Err(reason) => {
                            self.refuse(actor, re, AdminRefusedReason::ServiceFailed, Some(reason));
                            return Ok(true);
                        }
                    },
                    Some(loader)
                        if !message.voice_id.is_empty()
                            && (engines.text_to_speech.is_none()
                                || engines
                                    .voice_id
                                    .as_deref()
                                    .is_some_and(|loaded| loaded != message.voice_id)) =>
                    {
                        // A voice that is not saved yet: load it for this test.
                        let provider = self
                            .settings
                            .values()
                            .value(&SettingOwner::Household, TEXT_TO_SPEECH_PROVIDER)?
                            .and_then(|value| value.as_str().map(str::to_string));
                        if provider.is_none() {
                            refuse_no_engines();
                            return Ok(true);
                        }
                        match loader(message.voice_id.clone()).await {
                            Ok(engine) => engine,
                            Err(reason) => {
                                self.refuse(
                                    actor,
                                    re,
                                    AdminRefusedReason::ServiceFailed,
                                    Some(reason),
                                );
                                return Ok(true);
                            }
                        }
                    }
                    _ => {
                        let Some(engine) = engines.text_to_speech else {
                            refuse_no_engines();
                            return Ok(true);
                        };
                        engine
                    }
                };
                let sentence = message
                    .sentence
                    .filter(|sentence| !sentence.trim().is_empty())
                    .unwrap_or_else(|| default_sentence(&message.language).to_string());
                let voice = Voice {
                    id: message.voice_id,
                    language: message.language,
                    elevenlabs,
                };
                match speak(engine.as_ref(), voice, sentence).await {
                    Ok(frames) => self.reply(actor, re, &VoiceTested { frames }),
                    Err(error) => self.refuse(
                        actor,
                        re,
                        AdminRefusedReason::ServiceFailed,
                        Some(error.message),
                    ),
                }
            }
            "speech.test_transcription" => {
                let Some(message) = self.decode::<TestTranscription>(envelope) else {
                    return Ok(true);
                };
                // The model that writes down the requests is the one that is tested.
                if let Some(company) = chosen_company(self.settings.values()) {
                    let written = self.hear_in_cloud(company, message.language, message.frames);
                    match written.await {
                        Ok(transcript) => {
                            self.reply(actor, re, &TranscriptionTested { transcript });
                        }
                        Err((reason, detail)) => self.refuse(actor, re, reason, Some(detail)),
                    }
                    return Ok(true);
                }
                if is_parakeet_chosen(self.settings.values()) {
                    let parakeet = engines.unwrap_or_default().parakeet;
                    let written = self.hear_with_parakeet(parakeet, message);
                    match written.await {
                        Ok(transcript) => {
                            self.reply(actor, re, &TranscriptionTested { transcript });
                        }
                        Err((reason, detail)) => self.refuse(actor, re, reason, Some(detail)),
                    }
                    return Ok(true);
                }
                let Some(speech_to_text) = engines.and_then(|engines| engines.speech_to_text)
                else {
                    refuse_no_engines();
                    return Ok(true);
                };
                let heard = self.hear(speech_to_text, message.language, message.frames);
                match heard.await {
                    Ok(turns) => {
                        let transcript = turns.join(" ");
                        self.reply(actor, re, &TranscriptionTested { transcript });
                    }
                    Err((reason, detail)) => self.refuse(actor, re, reason, Some(detail)),
                }
            }
            "speech.test_wake_word" => {
                let Some(message) = self.decode::<TestWakeWord>(envelope) else {
                    return Ok(true);
                };
                let Some(speech_to_text) = engines.and_then(|engines| engines.speech_to_text)
                else {
                    refuse_no_engines();
                    return Ok(true);
                };
                let heard = self.hear(speech_to_text, message.language, message.frames);
                match heard.await {
                    Ok(turns) => {
                        let closest = self.closest_wake_phrase(&turns, message.needed_score)?;
                        self.reply(
                            actor,
                            re,
                            &WakeWordTested {
                                transcript: turns.join(" "),
                                closest,
                            },
                        );
                    }
                    Err((reason, detail)) => self.refuse(actor, re, reason, Some(detail)),
                }
            }
            "speech.try_wake_phrase" => {
                let Some(message) = self.decode::<TryWakePhrase>(envelope) else {
                    return Ok(true);
                };
                let (Some(text_to_speech), Some(speech_to_text)) = engines
                    .map(|engines| (engines.text_to_speech, engines.speech_to_text))
                    .unwrap_or((None, None))
                else {
                    refuse_no_engines();
                    return Ok(true);
                };
                let voice = Voice {
                    id: self.household_voice()?,
                    language: message.language.clone(),
                    ..Voice::default()
                };
                let mut suggested_spellings = Vec::new();
                for ending in SAID_AFTER_WAKE_PHRASE {
                    let sentence = format!("{}{ending}", message.phrase.trim());
                    let heard = match speak(text_to_speech.as_ref(), voice.clone(), sentence).await
                    {
                        Ok(frames) => {
                            transcribe(
                                speech_to_text.clone(),
                                message.language.clone(),
                                speech_as_heard(&frames),
                                None,
                            )
                            .await
                        }
                        Err(error) => Err(error),
                    };
                    match heard {
                        Ok(turns) => {
                            let spelling = turns
                                .iter()
                                .find_map(|turn| suggested_spelling(&message.phrase, turn));
                            suggested_spellings
                                .extend(spelling.filter(|one| !suggested_spellings.contains(one)));
                        }
                        Err(error) => {
                            self.refuse(
                                actor,
                                re,
                                AdminRefusedReason::ServiceFailed,
                                Some(error.message),
                            );
                            return Ok(true);
                        }
                    }
                }
                self.reply(
                    actor,
                    re,
                    &WakePhraseTried {
                        suggested_spellings,
                    },
                );
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Write down what an admin said for a test, turn by turn. One at a time: each takes a
    /// processor for a while. The error is the refusal: its reason, and words for the admin.
    async fn hear(
        &self,
        engine: Arc<dyn SpeechToText>,
        language: String,
        frames: Vec<AudioFrame>,
    ) -> Result<Vec<String>, (AdminRefusedReason, String)> {
        check_test_sound(&frames)?;
        let hearing = async {
            let permit = self.speech_tests.clone().acquire_owned().await.ok();
            transcribe(engine, language, frames, permit).await
        };
        match tokio::time::timeout(LONGEST_TEST, hearing).await {
            Ok(heard) => heard.map_err(|error| (AdminRefusedReason::ServiceFailed, error.message)),
            Err(_) => Err((
                AdminRefusedReason::ServiceFailed,
                "The speech to text took too long.".to_string(),
            )),
        }
    }

    /// Have a company write down what an admin said for a test. It never falls back to the
    /// server's own model: the test says why the company cannot do it.
    async fn hear_in_cloud(
        &self,
        company: WritingCompany,
        language: String,
        frames: Vec<AudioFrame>,
    ) -> Result<String, (AdminRefusedReason, String)> {
        check_test_sound(&frames)?;
        let (identity, assistants) = (self.identity.clone(), self.assistants.clone());
        let writer = CloudWriter::new(
            Arc::new(move || Some(company)),
            self.vault.clone(),
            Arc::new(move || names_in_the_house(&identity, &assistants)),
            self.make_writer.lock().unwrap().clone(),
        )
        .always_trying();
        writer
            .write_down(language, RequestSound::Whole(frames))
            .await
            .map_err(|error| (AdminRefusedReason::ServiceFailed, error.message))
    }

    /// Have Parakeet write down what an admin said for a test. It never falls back to the
    /// small model: the test says that Parakeet is not there.
    async fn hear_with_parakeet(
        &self,
        parakeet: ParakeetEngine,
        message: TestTranscription,
    ) -> Result<String, (AdminRefusedReason, String)> {
        check_test_sound(&message.frames)?;
        let failed = |detail: &str| (AdminRefusedReason::ServiceFailed, detail.to_string());
        let parakeet = match parakeet {
            ParakeetEngine::Ready(parakeet) => parakeet,
            ParakeetEngine::Failed(reason) => return Err(failed(&reason)),
            ParakeetEngine::NotReady => {
                return Err(failed(
                    "Parakeet is not ready on this server. Download it first, or wait until it is loaded.",
                ));
            }
        };
        let writing = async {
            let _permit = self.speech_tests.acquire().await.ok();
            parakeet
                .write_down(message.language, RequestSound::Whole(message.frames))
                .await
        };
        match tokio::time::timeout(LONGEST_TEST, writing).await {
            Ok(written) => written.map_err(|error| failed(&error.message)),
            Err(_) => Err(failed("The speech to text took too long.")),
        }
    }

    /// The wake phrase of any assistant that a turn comes closest to, matched as the voice
    /// loop does: each turn by itself.
    fn closest_wake_phrase(
        &self,
        turns: &[String],
        needed_score: f32,
    ) -> Result<Option<ClosestWakePhrase>, PortError> {
        // One entry for each phrase, so the phrase as typed can be told from its spellings.
        let phrases: Vec<AssistantWakePhrase> = self
            .assistants
            .list()?
            .into_iter()
            .flat_map(|assistant| assistant.wake_phrases)
            .collect();
        let wanted: Vec<WakePhrase> = phrases
            .iter()
            .enumerate()
            .map(|(number, phrase)| WakePhrase {
                assistant: AssistantId(number.to_string()),
                spellings: phrase.spellings(),
            })
            .collect();
        let best = turns
            .iter()
            .filter_map(|turn| best_match(turn, &wanted))
            .max_by(|one, other| one.score.total_cmp(&other.score));
        Ok(best.and_then(|found| {
            let number: usize = found.assistant.0.parse().ok()?;
            Some(ClosestWakePhrase {
                phrase: phrases[number].phrase.clone(),
                score: found.score,
                wakes: found.score > 0.0 && found.score >= needed_score,
            })
        }))
    }

    /// The household's voice. Empty when none is chosen: the engine speaks with its own.
    fn household_voice(&self) -> Result<String, PortError> {
        let stored = self
            .settings
            .values()
            .value(&SettingOwner::Household, SPEECH_VOICE)?;
        Ok(stored
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_default())
    }
}

/// The sound of a test is that of a microphone, and not too much. The error is the refusal.
fn check_test_sound(frames: &[AudioFrame]) -> Result<(), (AdminRefusedReason, String)> {
    let is_microphone_sound = frames
        .iter()
        .all(|frame| frame.samples.len() == FRAME_SAMPLES);
    if frames.len() > LONGEST_TEST_FRAMES || !is_microphone_sound {
        return Err((
            AdminRefusedReason::InvalidValue,
            "A test takes 8 seconds of sound at most.".to_string(),
        ));
    }
    Ok(())
}

/// What is said after a wake phrase that is tried: nothing, a question and an order. A short
/// name is written in another way in each.
const SAID_AFTER_WAKE_PHRASE: [&str; 3] = [".", ", what time is it?", ", turn on the lights."];

/// Words that sound less like the phrase than this are not it, such as when nothing was heard.
const SUGGESTED_FROM: f32 = 0.5;

/// How the phrase was written in this text, when it would not wake an assistant with the
/// default sensitivity.
fn suggested_spelling(phrase: &str, heard: &str) -> Option<String> {
    let wanted = [WakePhrase {
        assistant: AssistantId(String::new()),
        spellings: vec![phrase.to_string()],
    }];
    let found = best_match(heard, &wanted)?;
    (SUGGESTED_FROM..DEFAULT_WAKE_SENSITIVITY)
        .contains(&found.score)
        .then(|| heard[found.heard_at].to_lowercase())
}

/// Speak one sentence and collect the sound.
async fn speak(
    engine: &dyn TextToSpeech,
    voice: Voice,
    sentence: String,
) -> Result<Vec<AudioFrame>, PortError> {
    let clauses = boxed(futures::stream::iter(vec![Clause {
        id: 0,
        text: sentence,
        ..Clause::default()
    }]));
    let mut chunks = engine.speak(voice, clauses).await?;
    let mut frames = Vec::new();
    while let Some(chunk) = chunks.next().await {
        frames.extend(chunk.frames);
    }
    Ok(frames)
}

/// Run a clip through the recogniser and return the turns it heard: a pause ends a turn, and
/// what is said after it is a turn of its own. The permit is held until the engine is done,
/// also when nobody waits for it any more while it starts.
async fn transcribe(
    engine: Arc<dyn SpeechToText>,
    language: String,
    frames: Vec<AudioFrame>,
    permit: Option<OwnedSemaphorePermit>,
) -> Result<Vec<String>, PortError> {
    let settings = SttSettings {
        language,
        early_end_ms: 300,
        end_ms: 600,
    };
    // Starting loads the voice activity model, so it runs off the runtime.
    let (started, _permit) = tokio::task::spawn_blocking(move || {
        let started = futures::executor::block_on(
            engine.transcribe(settings, boxed(futures::stream::iter(frames))),
        );
        (started, permit)
    })
    .await
    .map_err(|error| PortError::unavailable(format!("the speech to text start failed: {error}")))?;
    let mut events = started?;
    let mut turns: Vec<String> = Vec::new();
    while let Some(event) = events.next().await {
        if let SttEvent::EndOfTurn { text } = event {
            turns.extend((!text.trim().is_empty()).then(|| text.trim().to_string()));
        }
    }
    Ok(turns)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use futures::StreamExt;
    use heem_core::fakes::{FakeSpeechToText, FakeTextToSpeech};
    use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
    use heem_core::ports::{PortError, Stream, boxed};
    use heem_core::settings::{SPEECH_TO_TEXT_PROVIDER, SettingOwner};
    use heem_protocol::admin::{
        ListVoices, ListedVoice, TestTranscription, TestVoice, TestWakeWord, TryWakePhrase,
    };
    use heem_protocol::audio::AudioFrame;
    use heem_voice::stream::{RequestSound, RequestWriter, WrittenRequest};
    use serde_json::json;

    use super::super::testing::Harness;
    use super::{ParakeetEngine, SpeechEngines};
    use crate::assistants::{AssistantWakePhrase, NewAssistant};

    #[tokio::test]
    async fn the_voices_the_server_has_are_listed() {
        let harness = Harness::new();
        harness.send(&harness.as_member, ListVoices {}).await;
        assert_eq!(harness.next().kind, "permission.denied");

        harness.send(&harness.as_admin, ListVoices {}).await;
        assert_eq!(
            harness.next().body,
            json!({
                "voices": [],
                "cloud_providers": [
                    {
                        "provider_name": "elevenlabs",
                        "key_secret_name": "elevenlabs_api_key",
                        "state": "not_set_up",
                    },
                    {
                        "provider_name": "cartesia",
                        "key_secret_name": "cartesia_api_key",
                        "state": "not_set_up",
                    },
                ],
                "transcription_providers": [
                    {
                        "provider_name": "elevenlabs",
                        "key_secret_name": "elevenlabs_api_key",
                        "has_key": false,
                    },
                    {
                        "provider_name": "deepgram",
                        "key_secret_name": "deepgram_api_key",
                        "has_key": false,
                    },
                ],
            })
        );

        harness.admin.set_voices(vec![ListedVoice {
            voice_id: "ljspeech".into(),
            name: "LJ Speech".into(),
            provider_name: "piper".into(),
            language: "en".into(),
            installed: false,
            download_bytes: Some(63_000_000),
            favourite: false,
        }]);
        harness.send(&harness.as_admin, ListVoices {}).await;
        let listed = harness.next();
        assert_eq!(listed.kind, "speech.voices_listed");
        assert_eq!(
            listed.body["voices"][0],
            json!({
                "voice_id": "ljspeech",
                "name": "LJ Speech",
                "provider_name": "piper",
                "language": "en",
                "installed": false,
                "download_bytes": 63_000_000,
                "favourite": false,
            })
        );
    }

    #[tokio::test]
    async fn the_voice_test_returns_frames_and_the_transcription_test_hears_the_clip() {
        let harness = Harness::new();
        harness.admin.set_speech_engines(SpeechEngines {
            text_to_speech: Some(Arc::new(FakeTextToSpeech::new())),
            speech_to_text: Some(Arc::new(FakeSpeechToText::new("hello there", 1))),
            ..SpeechEngines::default()
        });
        let voice = || TestVoice {
            voice_id: "amy".into(),
            language: "en".into(),
            sentence: Some("one two three".into()),
            elevenlabs_voice: None,
        };
        harness.send(&harness.as_member, voice()).await;
        assert_eq!(harness.next().kind, "permission.denied");

        harness.send(&harness.as_admin, voice()).await;
        let spoken = harness.next();
        assert_eq!(spoken.kind, "speech.voice_tested");
        // The fake speaks one frame per word.
        assert_eq!(spoken.body["frames"].as_array().unwrap().len(), 3);

        harness
            .send(
                &harness.as_admin,
                TestTranscription {
                    language: "en".into(),
                    frames: vec![AudioFrame::silence(); 3],
                },
            )
            .await;
        assert_eq!(harness.next().body["transcript"], "hello there");
    }

    /// Writes down what it was given: the hints and the number of frames.
    struct WritesHints(Vec<String>);

    impl RequestWriter for WritesHints {
        fn write_down(&self, _language: String, sound: RequestSound) -> WrittenRequest {
            let RequestSound::Whole(frames) = sound else {
                panic!("a test is over when it is sent");
            };
            let text = format!("{} {}", self.0.join(","), frames.len());
            Box::pin(futures::future::ready(Ok(text)))
        }
    }

    #[tokio::test]
    async fn the_transcription_test_goes_to_the_chosen_company_and_never_falls_back() {
        let harness = Harness::new();
        harness.admin.set_speech_engines(SpeechEngines {
            speech_to_text: Some(Arc::new(FakeSpeechToText::new("the own model", 1))),
            ..SpeechEngines::default()
        });
        *harness.admin.make_writer.lock().unwrap() =
            Arc::new(|_, _, hints| Box::new(WritesHints(hints)));
        harness
            .admin
            .assistants
            .create(NewAssistant::default_household("Jeff", "openrouter", "m"))
            .unwrap();
        harness
            .admin
            .settings
            .values()
            .put_value(
                &SettingOwner::Household,
                SPEECH_TO_TEXT_PROVIDER,
                &json!("elevenlabs"),
            )
            .unwrap();
        let test = || TestTranscription {
            language: "en".into(),
            frames: vec![AudioFrame::silence(); 3],
        };
        harness.send(&harness.as_admin, test()).await;
        assert_eq!(harness.next().body["detail"], "ElevenLabs has no key.");

        harness.admin.vault.set("elevenlabs_api_key", "k").unwrap();
        harness.send(&harness.as_admin, test()).await;
        assert_eq!(harness.next().body["transcript"], "Jeff 3");
    }

    #[tokio::test]
    async fn the_transcription_test_goes_to_parakeet_while_it_is_chosen() {
        let harness = Harness::new();
        let own_model = SpeechEngines {
            speech_to_text: Some(Arc::new(FakeSpeechToText::new("the small model", 1))),
            ..SpeechEngines::default()
        };
        harness.admin.set_speech_engines(own_model.clone());
        harness
            .admin
            .settings
            .values()
            .put_value(
                &SettingOwner::Household,
                SPEECH_TO_TEXT_PROVIDER,
                &json!("parakeet"),
            )
            .unwrap();
        let test = || TestTranscription {
            language: "en".into(),
            frames: vec![AudioFrame::silence(); 3],
        };
        harness.send(&harness.as_admin, test()).await;
        let refused = harness.next().body["detail"].to_string();
        assert!(refused.contains("Parakeet is not ready"), "{refused}");

        // One that cannot be loaded says why, here and in the list the page reads.
        let reason = "Parakeet needs more memory.";
        harness.admin.set_speech_engines(SpeechEngines {
            parakeet: ParakeetEngine::Failed(reason.into()),
            ..own_model.clone()
        });
        harness.send(&harness.as_admin, test()).await;
        assert_eq!(harness.next().body["detail"], reason);
        harness.send(&harness.as_admin, ListVoices {}).await;
        assert_eq!(
            harness.next().body["parakeet"],
            json!({ "type": "failed", "reason": reason })
        );

        harness.admin.set_speech_engines(SpeechEngines {
            parakeet: ParakeetEngine::Ready(Arc::new(WritesHints(vec!["parakeet".into()]))),
            ..own_model
        });
        harness.send(&harness.as_admin, test()).await;
        assert_eq!(harness.next().body["transcript"], "parakeet 3");
    }

    /// Hears a turn, a pause and another turn, or never comes to an end.
    struct TwoTurns {
        turns: [&'static str; 2],
        ends: bool,
    }

    #[async_trait::async_trait]
    impl SpeechToText for TwoTurns {
        async fn transcribe(
            &self,
            _settings: SttSettings,
            _audio: Stream<'static, AudioFrame>,
        ) -> Result<Stream<'static, SttEvent>, PortError> {
            let [first, second] = self.turns;
            let turns = [first, "", second].map(|text| SttEvent::EndOfTurn { text: text.into() });
            let turns = futures::stream::iter(turns);
            Ok(if self.ends {
                boxed(turns)
            } else {
                boxed(turns.chain(futures::stream::pending()))
            })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_test_gives_all_that_was_said_and_has_limits() {
        let harness = Harness::new();
        let test = |frame_count: usize, samples: usize| TestTranscription {
            language: "en".into(),
            frames: vec![
                AudioFrame {
                    samples: vec![0; samples]
                };
                frame_count
            ],
        };
        let hears = |ends| {
            harness.admin.set_speech_engines(SpeechEngines {
                speech_to_text: Some(Arc::new(TwoTurns {
                    turns: ["Good morning.", "How are you?"],
                    ends,
                })),
                ..SpeechEngines::default()
            });
        };
        hears(true);
        harness.send(&harness.as_admin, test(400, 320)).await;
        assert_eq!(
            harness.next().body["transcript"],
            "Good morning. How are you?"
        );
        for too_much in [test(401, 320), test(1, 480), test(1, 319)] {
            harness.send(&harness.as_admin, too_much).await;
            assert_eq!(harness.next().body["reason"], "invalid_value");
        }
        hears(false);
        harness.send(&harness.as_admin, test(1, 320)).await;
        let refused = harness.next();
        assert_eq!(refused.body["reason"], "service_failed");
        assert_eq!(refused.body["detail"], "The speech to text took too long.");
    }

    #[tokio::test]
    async fn the_wake_word_test_names_the_closest_phrase_and_whether_it_wakes() {
        let harness = Harness::new();
        for name in ["Jeff", "Cheese"] {
            let mut assistant = NewAssistant::default_household(name, "openrouter", "model");
            assistant.wake_phrases = vec![AssistantWakePhrase {
                phrase: format!("Hey {name}"),
                other_spellings: vec![format!("Hello {name}")],
            }];
            harness.admin.assistants.create(assistant).unwrap();
        }
        for (heard, needed_score, wakes) in [
            ("Hello, Cheese!", 0.8, true),
            ("Hey, chef.", 0.99, false),
            ("Hey, chef.", 0.3, true),
        ] {
            harness.admin.set_speech_engines(SpeechEngines {
                speech_to_text: Some(Arc::new(FakeSpeechToText::new(heard, 1))),
                ..SpeechEngines::default()
            });
            let said = TestWakeWord {
                language: "en".into(),
                frames: vec![AudioFrame::silence(); 3],
                needed_score,
            };
            harness.send(&harness.as_admin, said).await;
            let answer = harness.next();
            assert_eq!(answer.kind, "speech.wake_word_tested", "{heard}");
            assert_eq!(answer.body["transcript"], heard);
            assert_eq!(answer.body["closest"]["wakes"], wakes, "{heard}");
            if heard.starts_with("Hello") {
                // The phrase as typed, also when another spelling matched.
                assert_eq!(answer.body["closest"]["phrase"], "Hey Cheese");
            }
        }

        // With a pause in it the real loop hears two turns, and neither of them is the phrase.
        for (turns, wakes) in [
            (["Hey", "Jeff."], false),
            (["Good morning.", "Hey Jeff."], true),
        ] {
            harness.admin.set_speech_engines(SpeechEngines {
                speech_to_text: Some(Arc::new(TwoTurns { turns, ends: true })),
                ..SpeechEngines::default()
            });
            let said = TestWakeWord {
                language: "en".into(),
                frames: vec![AudioFrame::silence(); 3],
                needed_score: 0.95,
            };
            harness.send(&harness.as_admin, said).await;
            let answer = harness.next();
            assert_eq!(answer.body["transcript"], turns.join(" "));
            let woke = answer.body["closest"]["wakes"] == true;
            assert_eq!(woke, wakes, "{turns:?}");
        }
    }

    #[tokio::test]
    async fn a_tried_wake_phrase_suggests_only_what_would_not_wake() {
        for (heard, suggested) in [
            // It wakes already.
            ("Hey, Cheese!", json!([])),
            ("H. E. S.", json!([])),
            // Nearly, and written the same each time: one suggestion.
            ("Hey, chef. What time is it?", json!(["hey, chef"])),
            // Something else.
            ("Thank you.", json!([])),
        ] {
            let harness = Harness::new();
            harness.admin.set_speech_engines(SpeechEngines {
                text_to_speech: Some(Arc::new(FakeTextToSpeech::new())),
                speech_to_text: Some(Arc::new(FakeSpeechToText::new(heard, 1))),
                ..SpeechEngines::default()
            });
            let tried = TryWakePhrase {
                phrase: "Hey Cheese".into(),
                language: "en".into(),
            };
            harness.send(&harness.as_admin, tried).await;
            let answer = harness.next();
            assert_eq!(answer.kind, "speech.wake_phrase_tried", "{heard}");
            assert_eq!(answer.body["suggested_spellings"], suggested, "{heard}");
        }
    }
}
