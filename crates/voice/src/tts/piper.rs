//! Piper voices, run directly with ONNX Runtime, and `LocalTextToSpeech`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use futures::channel::mpsc::unbounded;
use heem_core::ports::PortError;
use heem_core::ports::text_to_speech::{
    Clause, ClauseTimings, SpeechChunk, TextToSpeech, TimingSource, Voice,
};
use heem_core::ports::{Stream, boxed};
use heem_protocol::audio::SPEECH_SAMPLE_RATE;
use ort::environment::Environment;
use ort::session::Session;
use ort::value::{Tensor, TensorElementType};
use serde::Deserialize;

use super::espeak::{phonemize, phonemize_words};
use super::kokoro::KokoroVoice;
use super::timings::{align_words, estimate_timings, no_timings};
use super::voice_file::expose_inner_output;
use crate::audio::{f32_to_i16, resample, to_speech_frames};
use crate::cancel::watch;

/// The inner value of a Piper voice that holds how long each phoneme lasts.
const DURATIONS_VALUE: &str = "/Ceil_output_0";
/// The audio samples one duration step stands for.
const SAMPLES_PER_DURATION_STEP: u32 = 256;

/// A sentence spoken: its audio and how long each phoneme lasted.
#[derive(Clone, Debug, PartialEq)]
pub struct SpokenClause {
    /// The audio, mono, at `sample_rate`.
    pub samples: Vec<f32>,
    /// The audio's sample rate.
    pub sample_rate: u32,
    /// The length in audio samples of each id the voice was given. The ids
    /// run `^`, then each phoneme followed by a `_`, then `$`, so the first
    /// phoneme is at index 1 and phoneme number `n` (from 0) at `1 + 2 * n`.
    pub phoneme_durations_samples: Vec<u32>,
    /// When each word starts, and whether that is from the voice or a guess.
    pub timings: ClauseTimings,
}

#[derive(Deserialize)]
struct VoiceConfig {
    audio: AudioConfig,
    espeak: EspeakConfig,
    inference: InferenceConfig,
    #[serde(default = "one")]
    num_speakers: u32,
    phoneme_id_map: HashMap<String, Vec<i64>>,
}

#[derive(Deserialize)]
struct AudioConfig {
    sample_rate: u32,
}

#[derive(Deserialize)]
struct EspeakConfig {
    voice: String,
}

#[derive(Deserialize)]
struct InferenceConfig {
    noise_scale: f32,
    length_scale: f32,
    noise_w: f32,
}

fn one() -> u32 {
    1
}

/// The ONNX Runtime environment. A process may have only one, so every voice
/// shares this one.
pub(super) fn environment() -> Result<&'static Environment, PortError> {
    static ENVIRONMENT: OnceLock<Result<Environment, String>> = OnceLock::new();
    ENVIRONMENT
        .get_or_init(|| {
            ort::init()
                .with_name("heem")
                .with_telemetry(false)
                .build()
                .map_err(|error| error.to_string())
        })
        .as_ref()
        .map_err(|error| PortError::unavailable(format!("voice: {error}")))
}

/// An ONNX Runtime session over a voice file held in memory.
pub(super) fn session_from_bytes(bytes: &[u8]) -> Result<Session, PortError> {
    let unavailable =
        |error: &dyn std::fmt::Display| PortError::unavailable(format!("voice: {error}"));
    Session::builder(environment()?)
        .map_err(|error| unavailable(&error))?
        .with_intra_threads(2)
        .map_err(|error| unavailable(&error))?
        .commit_from_memory(bytes)
        .map_err(|error| unavailable(&error))
}

/// A session over a voice file that also outputs its durations. When the file
/// cannot be changed for that, the voice still works, without durations: its
/// word times are then estimated.
pub(super) fn session_with_durations(
    bytes: &[u8],
    durations_value: &str,
) -> Result<Session, PortError> {
    if let Ok(changed_bytes) = expose_inner_output(bytes, durations_value)
        && let Ok(session) = session_from_bytes(&changed_bytes)
    {
        return Ok(session);
    }
    session_from_bytes(bytes)
}

/// The duration steps of a run, or none when the voice gave none or they
/// cannot be read.
pub(super) fn duration_steps_or_none(value: Option<&ort::value::DynValue>) -> Vec<u32> {
    value
        .and_then(|value| read_duration_steps(value).ok())
        .unwrap_or_default()
}

/// The whole numbers in a duration output, whether the voice gives them as
/// integers or as floats.
pub(super) fn read_duration_steps(value: &ort::value::DynValue) -> Result<Vec<u32>, PortError> {
    let failed = |error: ort::Error| PortError::other(format!("the voice failed: {error}"));
    match value.dtype().tensor_type() {
        Some(TensorElementType::Int64) => Ok(value
            .try_extract_tensor::<i64>()
            .map_err(failed)?
            .1
            .iter()
            .map(|&steps| steps.max(0) as u32)
            .collect()),
        Some(TensorElementType::Float32) => Ok(value
            .try_extract_tensor::<f32>()
            .map_err(failed)?
            .1
            .iter()
            .map(|&steps| steps.max(0.0).round() as u32)
            .collect()),
        other => Err(PortError::other(format!(
            "the voice's durations have an unexpected type: {other:?}"
        ))),
    }
}

/// Word start times from the length in audio samples of each id the voice was
/// given. `id_positions` says, for each phoneme kept, where its first id is.
pub(super) fn align_from_durations(
    text: &str,
    espeak_voice: &str,
    id_positions: &[(char, usize)],
    durations_samples: &[u32],
    sample_rate: u32,
) -> Option<ClauseTimings> {
    let mut starts = Vec::with_capacity(durations_samples.len());
    let mut elapsed = 0u32;
    for duration in durations_samples {
        starts.push(elapsed);
        elapsed = elapsed.saturating_add(*duration);
    }
    let sentence: Vec<(char, u32)> = id_positions
        .iter()
        .filter(|(phoneme, _)| !phoneme.is_whitespace())
        .filter_map(|(phoneme, position)| Some((*phoneme, *starts.get(*position)?)))
        .collect();
    let words = phonemize_words(text, espeak_voice).ok()?;
    align_words(&words, &sentence, sample_rate)
}

/// A loaded Piper voice.
pub struct PiperVoice {
    session: Mutex<Session>,
    config: VoiceConfig,
}

impl PiperVoice {
    /// Load a voice from its `.onnx` file. Its settings are in the `.json` file
    /// next to it (the same name with `.json` added).
    pub fn load(onnx_path: &Path) -> Result<Self, PortError> {
        let mut config_path = onnx_path.as_os_str().to_owned();
        config_path.push(".json");
        let config_bytes = std::fs::read(&config_path).map_err(|error| {
            PortError::not_found(format!("no voice settings at {config_path:?}: {error}"))
        })?;
        let config: VoiceConfig = serde_json::from_slice(&config_bytes)
            .map_err(|error| PortError::other(format!("bad voice settings: {error}")))?;

        let voice_bytes = std::fs::read(onnx_path).map_err(|error| {
            PortError::not_found(format!("no voice file at {}: {error}", onnx_path.display()))
        })?;

        Ok(Self {
            session: Mutex::new(session_with_durations(&voice_bytes, DURATIONS_VALUE)?),
            config,
        })
    }

    /// Speak a text.
    pub fn speak(&self, text: &str) -> Result<SpokenClause, PortError> {
        let phonemes = phonemize(text, &self.config.espeak.voice)?;
        let (ids, id_positions) = self.phoneme_ids(&phonemes);
        if ids.len() <= 2 {
            return Ok(SpokenClause {
                samples: Vec::new(),
                sample_rate: self.config.audio.sample_rate,
                phoneme_durations_samples: Vec::new(),
                timings: no_timings(TimingSource::Estimate),
            });
        }
        let mut spoken = self.run(ids)?;
        let aligned = self.align(text, &id_positions, &spoken);
        spoken.timings =
            aligned.unwrap_or_else(|| estimate_timings(text, &spoken.samples, spoken.sample_rate));
        Ok(spoken)
    }

    /// The words' start times from the voice's durations, or `None` when the
    /// words cannot be lined up with the sentence.
    fn align(
        &self,
        text: &str,
        id_positions: &[(char, usize)],
        spoken: &SpokenClause,
    ) -> Option<ClauseTimings> {
        if spoken.phoneme_durations_samples.is_empty() {
            return None;
        }
        align_from_durations(
            text,
            &self.config.espeak.voice,
            id_positions,
            &spoken.phoneme_durations_samples,
            spoken.sample_rate,
        )
    }

    /// Piper's ids: `^`, each phoneme followed by `_`, and `$`. Phonemes the
    /// voice does not know are left out. Also gives, for each phoneme that is
    /// kept, where its first id is in the ids.
    fn phoneme_ids(&self, phonemes: &str) -> (Vec<i64>, Vec<(char, usize)>) {
        let map = &self.config.phoneme_id_map;
        let symbol = |name: &str| map.get(name).cloned().unwrap_or_default();
        let mut ids = symbol("^");
        let pad = symbol("_");
        let mut positions = Vec::new();
        for phoneme in phonemes.chars() {
            if let Some(phoneme_ids) = map.get(phoneme.to_string().as_str()) {
                positions.push((phoneme, ids.len()));
                ids.extend_from_slice(phoneme_ids);
                ids.extend_from_slice(&pad);
            }
        }
        ids.extend(symbol("$"));
        (ids, positions)
    }

    fn run(&self, ids: Vec<i64>) -> Result<SpokenClause, PortError> {
        let failed = |error: ort::Error| PortError::other(format!("the voice failed: {error}"));
        let length = ids.len();
        let inference = &self.config.inference;
        let mut inputs = vec![
            (
                "input",
                Tensor::from_array(([1, length], ids))
                    .map_err(failed)?
                    .upcast(),
            ),
            (
                "input_lengths",
                Tensor::from_array(([1], vec![length as i64]))
                    .map_err(failed)?
                    .upcast(),
            ),
            (
                "scales",
                Tensor::from_array((
                    [3],
                    vec![
                        inference.noise_scale,
                        inference.length_scale,
                        inference.noise_w,
                    ],
                ))
                .map_err(failed)?
                .upcast(),
            ),
        ];
        if self.config.num_speakers > 1 {
            inputs.push((
                "sid",
                Tensor::from_array(([1], vec![0_i64]))
                    .map_err(failed)?
                    .upcast(),
            ));
        }

        let mut session = self
            .session
            .lock()
            .map_err(|_| PortError::unavailable("the voice stopped working"))?;
        let audio_name = session
            .outputs()
            .first()
            .map(|output| output.name().to_string())
            .ok_or_else(|| PortError::other("the voice has no output"))?;
        let outputs = session.run(inputs).map_err(failed)?;

        let (_, audio) = outputs[audio_name.as_str()]
            .try_extract_tensor::<f32>()
            .map_err(failed)?;
        let steps = duration_steps_or_none(outputs.get(DURATIONS_VALUE));
        Ok(SpokenClause {
            samples: audio.to_vec(),
            sample_rate: self.config.audio.sample_rate,
            phoneme_durations_samples: steps
                .into_iter()
                .map(|steps| steps * SAMPLES_PER_DURATION_STEP)
                .collect(),
            timings: no_timings(TimingSource::Estimate),
        })
    }
}

/// The engine behind `LocalTextToSpeech`.
enum Engine {
    Piper(PiperVoice),
    Kokoro(KokoroVoice),
}

impl Engine {
    fn speak(&self, text: &str) -> Result<SpokenClause, PortError> {
        match self {
            Self::Piper(voice) => voice.speak(text),
            Self::Kokoro(voice) => voice.speak(text),
        }
    }
}

/// Text to speech with one Piper or Kokoro voice.
pub struct LocalTextToSpeech {
    voice: Arc<Engine>,
}

impl LocalTextToSpeech {
    /// Speak with the Piper voice in `onnx_path` (its `.json` next to it).
    pub fn new(onnx_path: &Path) -> Result<Self, PortError> {
        Ok(Self {
            voice: Arc::new(Engine::Piper(PiperVoice::load(onnx_path)?)),
        })
    }

    /// Speak with a Kokoro voice.
    pub fn with_kokoro(voice: KokoroVoice) -> Self {
        Self {
            voice: Arc::new(Engine::Kokoro(voice)),
        }
    }
}

#[async_trait::async_trait]
impl TextToSpeech for LocalTextToSpeech {
    /// Each clause is spoken on a thread of its own, one after the other. The
    /// work stops when the returned stream is dropped, at the latest when the
    /// clause that is being spoken is done. The voice is the one loaded, so the
    /// `voice` argument is not used.
    async fn speak(
        &self,
        _voice: Voice,
        mut clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let piper = Arc::clone(&self.voice);
        let (chunks_tx, chunks_rx) = unbounded::<SpeechChunk>();
        let (chunks_rx, mut dropped) = watch(chunks_rx);
        std::thread::spawn(move || {
            futures::executor::block_on(async {
                while let Some(clause) = dropped.next_of(&mut clauses).await {
                    if chunks_tx.is_closed() {
                        return;
                    }
                    // A clause that fails to speak becomes an empty chunk, so
                    // the listener still hears the next ones.
                    let (frames, timings) = piper
                        .speak(&clause.text)
                        .map(|spoken| {
                            let samples =
                                resample(&spoken.samples, spoken.sample_rate, SPEECH_SAMPLE_RATE);
                            (
                                to_speech_frames(&f32_to_i16(&samples)),
                                Some(spoken.timings),
                            )
                        })
                        .unwrap_or_default();
                    // The clause is one chunk, so it is the last one and
                    // carries the word times.
                    let chunk = SpeechChunk {
                        clause: clause.id,
                        frames,
                        last: true,
                        restarts: false,
                        timings,
                    };
                    if chunks_tx.unbounded_send(chunk).is_err() {
                        return;
                    }
                }
            });
        });
        Ok(boxed(chunks_rx))
    }
}

#[cfg(test)]
mod tests {
    use futures::StreamExt;
    use futures::executor::block_on;
    use futures::stream;

    use super::*;
    use crate::audio::{join_frames, speech_as_heard};
    use crate::stt::LocalSpeechToText;
    use crate::test_support::models_dir;
    use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
    use heem_protocol::audio::AudioFrame;

    fn voice_path() -> std::path::PathBuf {
        models_dir().join("piper/en_US-ljspeech-medium.onnx")
    }

    fn speak_sentence(text: &str) -> Vec<AudioFrame> {
        speak_chunks(text)[0].frames.clone()
    }

    fn speak_chunks(text: &str) -> Vec<SpeechChunk> {
        let speech = LocalTextToSpeech::new(&voice_path()).unwrap();
        let voice = Voice {
            id: "ljspeech".into(),
            language: "en".into(),
            ..Voice::default()
        };
        let clauses = boxed(stream::iter([Clause {
            id: 7,
            text: text.into(),
            ..Clause::default()
        }]));
        let chunks: Vec<SpeechChunk> =
            block_on(async { speech.speak(voice, clauses).await.unwrap().collect().await });
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].clause, 7);
        assert!(chunks[0].last);
        chunks
    }

    #[test]
    #[ignore = "needs models: see crates/voice/README.md"]
    fn a_sentence_of_text_becomes_sound() {
        let text = "The quick brown fox jumps over the lazy dog.";
        let frames = speak_sentence(text);
        let seconds = frames.len() as f32 * 0.02;
        assert!((1.5..5.0).contains(&seconds), "{seconds} seconds");
        let loudest = join_frames(&frames).iter().map(|s| s.unsigned_abs()).max();
        assert!(loudest > Some(1000), "the sound is silent");

        let spoken = PiperVoice::load(&voice_path())
            .unwrap()
            .speak(text)
            .unwrap();
        let from_durations: u32 = spoken.phoneme_durations_samples.iter().sum();
        let difference = from_durations.abs_diff(spoken.samples.len() as u32);
        assert!(
            difference <= SAMPLES_PER_DURATION_STEP,
            "off by {difference}"
        );
    }

    #[test]
    #[ignore = "needs models: see crates/voice/README.md"]
    fn the_last_chunk_carries_the_word_times_from_the_voice() {
        let text = "The quick brown fox jumps over the lazy dog.";
        let chunks = speak_chunks(text);
        // Exactly the last chunk has timings.
        let with_timings: Vec<&SpeechChunk> = chunks
            .iter()
            .filter(|chunk| chunk.timings.is_some())
            .collect();
        assert_eq!(with_timings.len(), 1);
        assert!(with_timings[0].last);
        let timings = with_timings[0].timings.as_ref().unwrap();
        assert_eq!(timings.source, TimingSource::Voice);
        let words = &timings.words;
        assert_eq!(words.len(), 9);
        // The words cover the sentence, and their starts rise.
        assert_eq!(words[0].text_start, 0);
        assert_eq!(words.last().unwrap().text_end, text.len());
        for pair in words.windows(2) {
            assert!(pair[0].start_ms < pair[1].start_ms, "{words:?}");
        }
        let audio_ms = chunks[0].frames.len() as u32 * 20;
        assert!(words.last().unwrap().start_ms < audio_ms, "{words:?}");
    }

    #[test]
    #[ignore = "needs models: see crates/voice/README.md"]
    fn spoken_text_is_read_back() {
        let models = models_dir();
        let frames = {
            let speech = speak_sentence("The quick brown fox jumps over the lazy dog.");
            let mut frames = speech_as_heard(&speech);
            frames.extend(std::iter::repeat_n(AudioFrame::silence(), 50));
            frames
        };
        let listener = LocalSpeechToText::new(
            &models.join("sherpa-onnx-moonshine-tiny-en-int8"),
            &models.join("silero_vad.onnx"),
        )
        .unwrap();
        let settings = SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 600,
        };
        let events: Vec<SttEvent> = block_on(async {
            listener
                .transcribe(settings, boxed(stream::iter(frames)))
                .await
                .unwrap()
                .collect()
                .await
        });
        let text = events
            .iter()
            .find_map(|event| match event {
                SttEvent::EndOfTurn { text } => Some(text.to_lowercase()),
                _ => None,
            })
            .expect("an end of turn");
        // The voice says it a little differently each time, and the small recogniser then
        // mishears a word now and again: "the lazy doll".
        let heard: Vec<&str> = text.split(|letter: char| !letter.is_alphabetic()).collect();
        let understood = "the quick brown fox jumps over the lazy dog"
            .split(' ')
            .filter(|word| heard.contains(word))
            .count();
        assert!(understood >= 7, "{understood} of 9 words, got: {text}");
    }
}
