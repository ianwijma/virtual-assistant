//! `LocalSpeechToText`: Silero finds the turns, Moonshine reads them.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

use futures::channel::mpsc::{UnboundedSender, unbounded};
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::AudioFrame;
use sherpa_onnx::{OfflineMoonshineModelConfig, OfflineRecognizer, OfflineRecognizerConfig};

use crate::audio::i16_to_f32;
use crate::cancel::{OutputDropped, watch};
use crate::vad::{SpeechDetector, TurnEvent, TurnTracker};

/// How many frames before the first detected speech are kept, because the
/// detector needs a moment to notice speech.
const PRE_ROLL_FRAMES: usize = 15;

const SAMPLE_RATE_HZ: i32 = 16_000;

/// Speech to text with Silero VAD and an offline Moonshine recogniser.
pub struct LocalSpeechToText {
    recogniser: Arc<OfflineRecognizer>,
    silero_model: std::path::PathBuf,
}

impl LocalSpeechToText {
    /// Load the models: the Moonshine (v1) directory and the Silero VAD file.
    pub fn new(moonshine_dir: &Path, silero_model: &Path) -> Result<Self, PortError> {
        let file = |name: &str| Some(moonshine_dir.join(name).to_string_lossy().into_owned());
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.moonshine = OfflineMoonshineModelConfig {
            preprocessor: file("preprocess.onnx"),
            encoder: file("encode.int8.onnx"),
            uncached_decoder: file("uncached_decode.int8.onnx"),
            cached_decoder: file("cached_decode.int8.onnx"),
            merged_decoder: None,
        };
        config.model_config.tokens = file("tokens.txt");
        config.model_config.num_threads = 2;
        let recogniser = OfflineRecognizer::create(&config).ok_or_else(|| {
            PortError::unavailable(format!(
                "cannot load the speech model in {}",
                moonshine_dir.display()
            ))
        })?;
        if !silero_model.is_file() {
            return Err(PortError::not_found(format!(
                "no voice activity model at {}",
                silero_model.display()
            )));
        }
        Ok(Self {
            recogniser: Arc::new(recogniser),
            silero_model: silero_model.to_path_buf(),
        })
    }
}

#[async_trait::async_trait]
impl SpeechToText for LocalSpeechToText {
    /// The work runs on a thread of its own. It stops when the returned stream
    /// is dropped, at the latest when the next frame arrives.
    async fn transcribe(
        &self,
        settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let detector = SpeechDetector::new(&self.silero_model)?;
        let recogniser = Arc::clone(&self.recogniser);
        let (events_tx, events_rx) = unbounded::<SttEvent>();
        let (events_rx, dropped) = watch(events_rx);
        std::thread::spawn(move || {
            futures::executor::block_on(listen(
                settings, audio, detector, recogniser, events_tx, dropped,
            ));
        });
        Ok(boxed(events_rx))
    }
}

/// Read the frames, track the turns and send events, until the audio ends or
/// nobody listens any more.
async fn listen(
    settings: SttSettings,
    mut audio: Stream<'static, AudioFrame>,
    mut detector: SpeechDetector,
    recogniser: Arc<OfflineRecognizer>,
    events: UnboundedSender<SttEvent>,
    mut dropped: OutputDropped,
) {
    let mut tracker = TurnTracker::new(settings.early_end_ms, settings.end_ms);
    let mut pre_roll: VecDeque<Vec<f32>> = VecDeque::new();
    let mut turn_audio: Vec<f32> = Vec::new();
    let send = |event: SttEvent| events.unbounded_send(event).is_ok();

    while let Some(frame) = dropped.next_of(&mut audio).await {
        if events.is_closed() {
            return;
        }
        let is_speech = detector.is_speech(&frame.samples);
        let samples = i16_to_f32(&frame.samples);
        let turn_event = tracker.push(is_speech);

        if turn_event == Some(TurnEvent::SpeechStarted) {
            turn_audio = pre_roll.drain(..).flatten().collect();
        }
        if tracker.in_turn() || turn_event == Some(TurnEvent::EndOfTurn) {
            turn_audio.extend_from_slice(&samples);
        } else {
            pre_roll.push_back(samples);
            if pre_roll.len() > PRE_ROLL_FRAMES {
                pre_roll.pop_front();
            }
        }

        let sent = match turn_event {
            Some(TurnEvent::SpeechStarted) => send(SttEvent::SpeechStarted),
            Some(TurnEvent::TurnResumed) => send(SttEvent::TurnResumed),
            Some(TurnEvent::EarlyEndOfTurn) => send(SttEvent::EarlyEndOfTurn {
                text: recognise(&recogniser, &turn_audio),
            }),
            Some(TurnEvent::EndOfTurn) => send(SttEvent::EndOfTurn {
                text: recognise(&recogniser, &turn_audio),
            }),
            None => true,
        };
        if !sent {
            return;
        }
    }
    if !events.is_closed() && tracker.finish().is_some() {
        send(SttEvent::EndOfTurn {
            text: recognise(&recogniser, &turn_audio),
        });
    }
}

/// Read the turn's audio so far.
fn recognise(recogniser: &OfflineRecognizer, samples: &[f32]) -> String {
    let stream = recogniser.create_stream();
    stream.accept_waveform(SAMPLE_RATE_HZ, samples);
    recogniser.decode(&stream);
    stream
        .get_result()
        .map(|result| result.text.trim().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use futures::StreamExt;
    use futures::executor::block_on;
    use futures::stream;
    use heem_protocol::audio::SAMPLE_RATE;

    use super::*;
    use crate::audio::{f32_to_i16, i16_to_f32, read_wav, resample, to_frames};
    use crate::test_support::models_dir;

    #[test]
    #[ignore = "needs models: see crates/voice/README.md"]
    fn a_recorded_sentence_becomes_text() {
        let models = models_dir();
        let moonshine = models.join("sherpa-onnx-moonshine-tiny-en-int8");
        let speech_to_text =
            LocalSpeechToText::new(&moonshine, &models.join("silero_vad.onnx")).unwrap();

        let wav = read_wav(&moonshine.join("test_wavs/0.wav")).unwrap();
        let samples = resample(&i16_to_f32(&wav.samples), wav.sample_rate, SAMPLE_RATE);
        let mut frames = to_frames(&f32_to_i16(&samples));
        // A second of silence after the sentence ends the turn.
        frames.extend(std::iter::repeat_n(AudioFrame::silence(), 50));

        let settings = SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 600,
        };
        let events: Vec<SttEvent> = block_on(async {
            let output = speech_to_text
                .transcribe(settings, boxed(stream::iter(frames)))
                .await
                .unwrap();
            output.collect().await
        });

        assert!(events.contains(&SttEvent::SpeechStarted));
        let end_text = events
            .iter()
            .find_map(|event| match event {
                SttEvent::EndOfTurn { text } => Some(text.to_lowercase()),
                _ => None,
            })
            .expect("an end of turn");
        assert!(end_text.contains("nightfall"), "got: {end_text}");
        assert!(end_text.contains("lamps"), "got: {end_text}");
    }
}
