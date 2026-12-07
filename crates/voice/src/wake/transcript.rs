//! A wake word found in the transcript of a speech-to-text model.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::StreamExt;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::wake_word::{WakeDetection, WakePhrase, WakeWord};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::AudioFrame;

use super::matcher::{all_matches, normalise, similarity};

/// How alike the words before a phrase must read, from 0 to 1, in a new text
/// and in the text where it was reported, for it to be the same phrase.
const SAME_PHRASE_BEFORE: f32 = 0.6;

/// A [`WakeWord`] that listens with a speech-to-text model and looks for the
/// phrases in the text.
///
/// Give it a small, fast model chosen for speed, which may differ from the
/// model used for the request.
pub struct TranscriptWakeWord {
    speech_to_text: Arc<dyn SpeechToText>,
    settings: SttSettings,
}

impl TranscriptWakeWord {
    /// Listen with this model and these settings.
    pub fn new(speech_to_text: Arc<dyn SpeechToText>, settings: SttSettings) -> Self {
        Self {
            speech_to_text,
            settings,
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl WakeWord for TranscriptWakeWord {
    /// A detection each time a phrase is heard, also twice in one turn.
    ///
    /// `at_sample` is approximate. The speech-to-text port reports no timing
    /// for words or for the start of speech, so it is the number of samples
    /// the recogniser had taken in when the `SpeechStarted` event is read.
    /// A recogniser that queues events and goes on reading audio, such as
    /// the local one, makes that later than the real start when the reader
    /// is slow, up to the end of the audio read so far. Only a position in
    /// `SttEvent::SpeechStarted` would fix it, which is a change to the
    /// speech-to-text port.
    async fn watch(
        &self,
        phrases: Vec<WakePhrase>,
        sensitivity: f32,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, WakeDetection>, PortError> {
        let samples_seen = Arc::new(AtomicU64::new(0));
        let counter = Arc::clone(&samples_seen);
        let counted = audio.inspect(move |frame| {
            counter.fetch_add(frame.samples.len() as u64, Ordering::SeqCst);
        });
        let events = self
            .speech_to_text
            .transcribe(self.settings.clone(), boxed(counted))
            .await?;

        // The words before each phrase of this turn that was already
        // reported, and the sample where the turn's speech started.
        let mut reported: Vec<String> = Vec::new();
        let mut turn_started_at = 0;
        let detections = events.flat_map(move |event| {
            let text = match event {
                SttEvent::SpeechStarted => {
                    reported.clear();
                    turn_started_at = samples_seen.load(Ordering::SeqCst);
                    None
                }
                SttEvent::TurnResumed => None,
                SttEvent::Interim { text } | SttEvent::EarlyEndOfTurn { text } => {
                    Some((text, false))
                }
                SttEvent::EndOfTurn { text } => Some((text, true)),
            };
            let mut detections = Vec::new();
            if let Some((text, ends_turn)) = text {
                let found = all_matches(&text, &phrases, sensitivity);
                // The text grows and is revised during a turn, and a
                // revision can shift the word positions. A phrase is the
                // same one as an earlier detection when the words before it
                // still read about the same. Each earlier detection is
                // matched once per text. A phrase after other words is new.
                //
                // Limit: a revision that adds several words before an
                // already reported phrase reads as a new phrase.
                let words = normalise(&text);
                let mut matched = vec![false; reported.len()];
                for hit in found {
                    let before = words[..hit.words.start].join(" ");
                    let earlier = reported.iter().enumerate().position(|(index, done)| {
                        !matched[index] && similarity(done, &before) >= SAME_PHRASE_BEFORE
                    });
                    if let Some(index) = earlier {
                        matched[index] = true;
                        reported[index] = before;
                        continue;
                    }
                    reported.push(before);
                    matched.push(true);
                    detections.push(WakeDetection {
                        assistant: hit.assistant,
                        phrase: hit.spelling,
                        score: hit.score,
                        at_sample: turn_started_at,
                    });
                }
                if ends_turn {
                    reported.clear();
                }
            }
            futures::stream::iter(detections)
        });
        Ok(boxed(detections))
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use futures::stream;
    use heem_core::fakes::FakeSpeechToText;
    use heem_protocol::audio::FRAME_SAMPLES;
    use heem_protocol::ids::AssistantId;

    use super::*;

    fn settings() -> SttSettings {
        SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 600,
        }
    }

    fn phrases(assistant: &str, spelling: &str) -> Vec<WakePhrase> {
        vec![WakePhrase {
            assistant: AssistantId(assistant.into()),
            spellings: vec![spelling.into()],
        }]
    }

    fn listen(text: &str, phrases: Vec<WakePhrase>, sensitivity: f32) -> Vec<WakeDetection> {
        let wake_word =
            TranscriptWakeWord::new(Arc::new(FakeSpeechToText::new(text, 5)), settings());
        let audio = stream::iter(vec![AudioFrame::silence(); 10]);
        block_on(async {
            let detections = wake_word
                .watch(phrases, sensitivity, boxed(audio))
                .await
                .unwrap();
            detections.collect().await
        })
    }

    #[test]
    fn a_clip_with_the_wake_word_starts_a_request() {
        let detections = listen("hey jeff what time is it", phrases("a", "hey jeff"), 0.8);
        assert_eq!(detections.len(), 1);
        assert_eq!(detections[0].assistant, AssistantId("a".into()));
        assert_eq!(detections[0].score, 1.0);
        assert_eq!(detections[0].at_sample, 5 * FRAME_SAMPLES as u64);
    }

    #[test]
    fn a_clip_without_the_wake_word_does_not() {
        assert!(listen("what time is it", phrases("a", "hey jeff"), 0.8).is_empty());
    }

    #[test]
    fn sensitivity_decides_a_near_miss() {
        let text = "hey jef what time is it";
        assert!(listen(text, phrases("a", "hey jeff"), 0.99).is_empty());
        assert_eq!(listen(text, phrases("a", "hey jeff"), 0.8).len(), 1);
    }

    #[test]
    fn a_score_of_zero_never_wakes() {
        assert!(listen("zzzz", phrases("a", "jeff"), 0.0).is_empty());
    }

    #[test]
    fn a_phrase_heard_twice_in_a_turn_wakes_twice() {
        let text = "hey jeff stop hey jeff go";
        assert_eq!(listen(text, phrases("a", "hey jeff"), 0.8).len(), 2);
    }

    /// Reports the scripted events once the audio has started.
    struct ScriptedSpeechToText(Vec<SttEvent>);

    #[async_trait::async_trait]
    impl SpeechToText for ScriptedSpeechToText {
        async fn transcribe(
            &self,
            _settings: SttSettings,
            _audio: Stream<'static, AudioFrame>,
        ) -> Result<Stream<'static, SttEvent>, PortError> {
            Ok(boxed(stream::iter(self.0.clone())))
        }
    }

    #[test]
    fn a_revised_phrase_is_one_wake_and_a_later_phrase_is_another() {
        let events = vec![
            SttEvent::SpeechStarted,
            SttEvent::Interim {
                text: "hey jef".into(),
            },
            SttEvent::Interim {
                text: "hey jeff".into(),
            },
            SttEvent::EndOfTurn {
                text: "hey jess and hey jeff".into(),
            },
        ];
        let wake_word = TranscriptWakeWord::new(Arc::new(ScriptedSpeechToText(events)), settings());
        let audio = stream::iter(vec![AudioFrame::silence(); 10]);
        let detections: Vec<WakeDetection> = block_on(async {
            let detections = wake_word
                .watch(phrases("a", "hey jeff"), 0.8, boxed(audio))
                .await
                .unwrap();
            detections.collect().await
        });
        // "hey jef" and "hey jeff" are the same phrase. The one after "and" is new.
        assert_eq!(detections.len(), 2);
    }

    #[test]
    fn a_wake_after_a_longer_revised_start_is_not_hidden() {
        // The words before "hey jeff" go from "all right" to "alright hey jess".
        let events = vec![
            SttEvent::SpeechStarted,
            SttEvent::Interim {
                text: "all right hey jeff".into(),
            },
            SttEvent::EndOfTurn {
                text: "alright hey jess hey jeff".into(),
            },
        ];
        let wake_word = TranscriptWakeWord::new(Arc::new(ScriptedSpeechToText(events)), settings());
        let audio = stream::iter(vec![AudioFrame::silence(); 10]);
        let detections: Vec<WakeDetection> = block_on(async {
            let detections = wake_word
                .watch(phrases("a", "hey jeff"), 0.8, boxed(audio))
                .await
                .unwrap();
            detections.collect().await
        });
        assert_eq!(detections.len(), 2);
    }

    #[test]
    #[ignore = "needs models: see crates/voice/README.md"]
    fn a_recorded_clip_wakes_on_its_word() {
        use crate::audio::{f32_to_i16, i16_to_f32, read_wav, resample, to_frames};
        use crate::stt::LocalSpeechToText;
        use crate::test_support::models_dir;
        use heem_protocol::audio::SAMPLE_RATE;

        let models = models_dir();
        let moonshine = models.join("sherpa-onnx-moonshine-tiny-en-int8");
        let speech_to_text: Arc<dyn SpeechToText> =
            Arc::new(LocalSpeechToText::new(&moonshine, &models.join("silero_vad.onnx")).unwrap());
        let wav = read_wav(&moonshine.join("test_wavs/0.wav")).unwrap();
        let samples = resample(&i16_to_f32(&wav.samples), wav.sample_rate, SAMPLE_RATE);
        let mut frames = to_frames(&f32_to_i16(&samples));
        frames.extend(std::iter::repeat_n(AudioFrame::silence(), 50));

        let wake_word = TranscriptWakeWord::new(speech_to_text, settings());
        let run = |phrases: Vec<WakePhrase>| -> Vec<WakeDetection> {
            block_on(async {
                let detections = wake_word
                    .watch(phrases, 0.8, boxed(stream::iter(frames.clone())))
                    .await
                    .unwrap();
                detections.collect().await
            })
        };
        let woken = run(phrases("a", "nightfall"));
        assert!(!woken.is_empty());
        assert_eq!(woken[0].assistant, AssistantId("a".into()));
        assert!(run(phrases("b", "hey jeff")).is_empty());
    }
}
