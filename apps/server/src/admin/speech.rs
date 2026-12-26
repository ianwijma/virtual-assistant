//! The speech test messages of the admin panel. Admins only.
//!
//! The server holds one speech-to-text and one text-to-speech engine, given
//! to the admin handlers with [`Admin::set_speech_engines`]. Until then the
//! tests are refused with `service_failed`.

use std::sync::Arc;

use futures::StreamExt;
use heem_core::ports::permission::Actor;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::{Clause, TextToSpeech, Voice};
use heem_core::ports::wake_word::WakePhrase;
use heem_core::ports::{PortError, boxed};
use heem_core::settings::{SPEECH_VOICE, SettingOwner, TEXT_TO_SPEECH_PROVIDER};
use heem_protocol::Envelope;
use heem_protocol::admin::{
    AdminRefusedReason, ListVoices, ListedVoice, TestTranscription, TestVoice, TranscriptionTested,
    TryWakePhrase, VoiceTested, VoicesListed, WakePhraseTried,
};
use heem_protocol::audio::AudioFrame;
use heem_protocol::favourites::Favourite;
use heem_protocol::ids::AssistantId;
use heem_voice::wake::{DEFAULT_WAKE_SENSITIVITY, best_match};

use super::Admin;
use super::permit::admin_only;
use crate::voice::CloudCompany;

/// The engines the speech tests run through. A side without a provider has
/// no engine.
#[derive(Clone, Default)]
pub struct SpeechEngines {
    /// Speaks the test sentence.
    pub text_to_speech: Option<Arc<dyn TextToSpeech>>,
    /// Hears the test clip.
    pub speech_to_text: Option<Arc<dyn SpeechToText>>,
    /// The voice the text to speech engine was loaded with.
    pub voice_id: Option<String>,
}

/// Loads a text to speech engine for a voice that is not saved yet.
pub type VoiceLoader = Arc<
    dyn Fn(String) -> futures::future::BoxFuture<'static, Result<Arc<dyn TextToSpeech>, String>>
        + Send
        + Sync,
>;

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
                let (Some(text_to_speech), Some(speech_to_text)) = engines
                    .map(|engines| (engines.text_to_speech, engines.speech_to_text))
                    .unwrap_or((None, None))
                else {
                    refuse_no_engines();
                    return Ok(true);
                };
                // No speech clip is bundled with the server, so the clip is
                // made with the household's voice. The server holds one
                // recogniser, so `provider_name` does not pick another.
                let voice = Voice {
                    id: self.household_voice()?,
                    language: message.language.clone(),
                };
                let sentence = default_sentence(&message.language).to_string();
                let reply = match speak(text_to_speech.as_ref(), voice, sentence).await {
                    Ok(frames) => {
                        match transcribe(speech_to_text, message.language, frames).await {
                            Ok(transcript) => TranscriptionTested {
                                works: !transcript.trim().is_empty(),
                                transcript,
                            },
                            Err(_) => TranscriptionTested {
                                works: false,
                                transcript: String::new(),
                            },
                        }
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
                };
                self.reply(actor, re, &reply);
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
                };
                let mut suggested_spellings = Vec::new();
                for ending in SAID_AFTER_WAKE_PHRASE {
                    let sentence = format!("{}{ending}", message.phrase.trim());
                    let heard = match speak(text_to_speech.as_ref(), voice.clone(), sentence).await
                    {
                        Ok(frames) => {
                            transcribe(speech_to_text.clone(), message.language.clone(), frames)
                                .await
                        }
                        Err(error) => Err(error),
                    };
                    match heard {
                        Ok(heard) => {
                            let spelling = suggested_spelling(&message.phrase, &heard);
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
    }]));
    let mut chunks = engine.speak(voice, clauses).await?;
    let mut frames = Vec::new();
    while let Some(chunk) = chunks.next().await {
        frames.extend(chunk.frames);
    }
    Ok(frames)
}

/// Run a clip through the recogniser and return what it heard.
async fn transcribe(
    engine: Arc<dyn SpeechToText>,
    language: String,
    frames: Vec<AudioFrame>,
) -> Result<String, PortError> {
    let settings = SttSettings {
        language,
        early_end_ms: 300,
        end_ms: 600,
    };
    // Starting loads the voice activity model, so it runs off the runtime.
    let mut events = tokio::task::spawn_blocking(move || {
        futures::executor::block_on(
            engine.transcribe(settings, boxed(futures::stream::iter(frames))),
        )
    })
    .await
    .map_err(|error| {
        PortError::unavailable(format!("the speech to text start failed: {error}"))
    })??;
    let mut transcript = String::new();
    while let Some(event) = events.next().await {
        if let SttEvent::EndOfTurn { text } = event {
            transcript = text;
            break;
        }
    }
    Ok(transcript)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_core::fakes::{FakeSpeechToText, FakeTextToSpeech};
    use heem_protocol::admin::{
        ListVoices, ListedVoice, TestTranscription, TestVoice, TryWakePhrase,
    };
    use serde_json::json;

    use super::super::testing::Harness;
    use super::SpeechEngines;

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
            voice_id: None,
        });
        let voice = || TestVoice {
            voice_id: "amy".into(),
            language: "en".into(),
            sentence: Some("one two three".into()),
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
                    provider_name: None,
                    language: "en".into(),
                },
            )
            .await;
        let heard = harness.next();
        assert_eq!(heard.body["works"], true);
        assert_eq!(heard.body["transcript"], "hello there");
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
                voice_id: None,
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
