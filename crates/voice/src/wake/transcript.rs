//! A wake word found in the transcript of a speech-to-text model.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::StreamExt;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::wake_word::{WakeDetection, WakePhrase, WakeWord};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::AudioFrame;

use super::matcher::best_match;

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
    /// At most one detection per turn. The next turn may wake again.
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

        let mut woke_this_turn = false;
        let detections = events.filter_map(move |event| {
            let text = match event {
                SttEvent::SpeechStarted => {
                    woke_this_turn = false;
                    None
                }
                SttEvent::TurnResumed => None,
                SttEvent::Interim { text } | SttEvent::EarlyEndOfTurn { text } => {
                    Some((text, false))
                }
                SttEvent::EndOfTurn { text } => Some((text, true)),
            };
            let mut detection = None;
            if let Some((text, ends_turn)) = text {
                if !woke_this_turn
                    && let Some(found) = best_match(&text, &phrases)
                    && found.score >= sensitivity
                {
                    woke_this_turn = true;
                    detection = Some(WakeDetection {
                        assistant: found.assistant,
                        phrase: found.spelling,
                        score: found.score,
                        at_sample: samples_seen.load(Ordering::SeqCst),
                    });
                }
                if ends_turn {
                    woke_this_turn = false;
                }
            }
            std::future::ready(detection)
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
