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
pub(crate) const PRE_ROLL_FRAMES: usize = 15;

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
    let mut turn = TurnInPieces::default();
    let read = |samples: &[f32]| recognise(&recogniser, samples);
    let send = |event: SttEvent| events.unbounded_send(event).is_ok();

    while let Some(frame) = dropped.next_of(&mut audio).await {
        if events.is_closed() {
            return;
        }
        let is_speech = detector.is_speech(&frame.samples);
        let samples = i16_to_f32(&frame.samples);
        let turn_event = tracker.push(is_speech);

        if turn_event == Some(TurnEvent::SpeechStarted) {
            turn = TurnInPieces::starting_with(pre_roll.drain(..).flatten().collect());
        }
        if tracker.in_turn() || turn_event == Some(TurnEvent::EndOfTurn) {
            if turn_event == Some(TurnEvent::TurnResumed) {
                turn.resumed();
            }
            turn.push(&samples, &read);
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
                text: turn.text_so_far(&read),
            }),
            Some(TurnEvent::EndOfTurn) => send(SttEvent::EndOfTurn {
                text: std::mem::take(&mut turn).text_so_far(&read),
            }),
            None => true,
        };
        if !sent {
            return;
        }
    }
    if !events.is_closed() && tracker.finish().is_some() {
        send(SttEvent::EndOfTurn {
            text: turn.text_so_far(&read),
        });
    }
}

/// A piece this long ends at the next short pause: 10 seconds.
const PIECE_ENDS_AT_PAUSE_SAMPLES: usize = 10 * SAMPLE_RATE_HZ as usize;

/// The longest piece given to the recogniser: 20 seconds. Its memory grows with the square
/// of the length and is not given back: 20 s takes about 200 MB, 2 minutes 4 GB.
const LONGEST_PIECE_SAMPLES: usize = 20 * SAMPLE_RATE_HZ as usize;

/// Speech without a pause is cut at the quietest place of its last 5 seconds. The pieces do
/// not overlap: on 13 recordings with such a cut 42 of 844 words were wrong, and 51 when the
/// recordings were read whole.
const CUT_SEARCH_SAMPLES: usize = 5 * SAMPLE_RATE_HZ as usize;

/// How long the quiet place of a cut is: 100 ms.
const CUT_WINDOW_SAMPLES: usize = SAMPLE_RATE_HZ as usize / 10;

/// One turn, read in pieces, so its length does not matter for the memory. The text of the
/// whole turn is the texts of its pieces.
#[derive(Default)]
struct TurnInPieces {
    /// The texts of the pieces that are done.
    texts: Vec<String>,
    /// The sound of the piece being said.
    piece: Vec<f32>,
    /// The text of `piece`, read at a short pause. Only silence came after it.
    piece_text: Option<String>,
}

impl TurnInPieces {
    fn starting_with(piece: Vec<f32>) -> Self {
        Self {
            piece,
            ..Self::default()
        }
    }

    /// The next frame. Speech that goes on for too long without a pause is cut.
    fn push(&mut self, samples: &[f32], read: &impl Fn(&[f32]) -> String) {
        self.piece.extend_from_slice(samples);
        // A piece that is read already is followed by silence only.
        if self.piece_text.is_none() && self.piece.len() >= LONGEST_PIECE_SAMPLES {
            let rest = self.piece.split_off(quietest_place(&self.piece));
            let text = read(&self.piece);
            self.texts.push(text);
            self.piece = rest;
        }
    }

    /// The person went on after a short pause. A piece that is long enough ends there.
    fn resumed(&mut self) {
        let text = self.piece_text.take();
        if self.piece.len() >= PIECE_ENDS_AT_PAUSE_SAMPLES
            && let Some(text) = text
        {
            self.texts.push(text);
            // The end of the pause is kept: the next word may have begun in it.
            let run_up = PRE_ROLL_FRAMES * heem_protocol::audio::FRAME_SAMPLES;
            let from = self.piece.len().saturating_sub(run_up);
            self.piece.drain(..from);
        }
    }

    /// The text of the whole turn. The last piece is read once for each pause.
    fn text_so_far(&mut self, read: &impl Fn(&[f32]) -> String) -> String {
        if self.piece_text.is_none() {
            self.piece_text = Some(read(&self.piece));
        }
        let texts = self.texts.iter().chain(&self.piece_text);
        let texts: Vec<&str> = texts
            .map(String::as_str)
            .filter(|text| !text.is_empty())
            .collect();
        texts.join(" ")
    }
}

/// Where to cut a piece without a pause: the middle of the quietest 100 ms near its end.
fn quietest_place(piece: &[f32]) -> usize {
    let from = piece.len().saturating_sub(CUT_SEARCH_SAMPLES);
    let loudness = |window: &[f32]| window.iter().map(|sample| sample * sample).sum::<f32>();
    piece[from..]
        .as_chunks::<CUT_WINDOW_SAMPLES>()
        .0
        .iter()
        .enumerate()
        .min_by(|(_, one), (_, other)| {
            loudness(one.as_slice()).total_cmp(&loudness(other.as_slice()))
        })
        .map_or(piece.len(), |(index, _)| {
            from + index * CUT_WINDOW_SAMPLES + CUT_WINDOW_SAMPLES / 2
        })
}

/// Sound shorter than this gets silence after it: 3 seconds.
const SHORT_PIECE_SAMPLES: usize = 3 * SAMPLE_RATE_HZ as usize;

/// The silence after a short piece: 1 second. Without it the model often writes nothing for a
/// lone wake word: with generated voices for 27 of 100 in a quiet room, and for 8 with it.
const SILENCE_AFTER_SHORT_PIECE: usize = SAMPLE_RATE_HZ as usize;

/// Read one piece of sound.
fn recognise(recogniser: &OfflineRecognizer, samples: &[f32]) -> String {
    let stream = recogniser.create_stream();
    if samples.len() < SHORT_PIECE_SAMPLES {
        let mut longer = samples.to_vec();
        longer.resize(samples.len() + SILENCE_AFTER_SHORT_PIECE, 0.0);
        stream.accept_waveform(SAMPLE_RATE_HZ, &longer);
    } else {
        stream.accept_waveform(SAMPLE_RATE_HZ, samples);
    }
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

    /// The memory of this process in MB, as Linux counts it.
    fn memory_mb() -> u64 {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let line = status
            .lines()
            .find(|line| line.starts_with("VmRSS:"))
            .unwrap();
        let kilobytes: u64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
        kilobytes / 1024
    }

    /// Two minutes in one piece took 4 GB, which was never given back.
    #[test]
    #[ignore = "needs models: see crates/voice/README.md"]
    fn a_story_of_two_minutes_is_understood_whole_and_takes_little_memory() {
        let models = models_dir();
        let moonshine = models.join("sherpa-onnx-moonshine-tiny-en-int8");
        let speech_to_text =
            LocalSpeechToText::new(&moonshine, &models.join("silero_vad.onnx")).unwrap();
        let wav = read_wav(&moonshine.join("test_wavs/1.wav")).unwrap();
        let once = resample(&i16_to_f32(&wav.samples), wav.sample_rate, SAMPLE_RATE);
        let words_once = recognise(&speech_to_text.recogniser, &once)
            .split_whitespace()
            .count();
        let repeats = (120 * SAMPLE_RATE as usize).div_ceil(once.len());
        let mut frames = to_frames(&f32_to_i16(&once.repeat(repeats)));
        frames.extend(std::iter::repeat_n(AudioFrame::silence(), 50));
        let before = memory_mb();

        let settings = SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            // No pause of the recording ends the turn.
            end_ms: 900,
        };
        let events: Vec<SttEvent> = block_on(async {
            let output = speech_to_text
                .transcribe(settings, boxed(stream::iter(frames)))
                .await
                .unwrap();
            output.collect().await
        });

        let ends: Vec<&String> = events
            .iter()
            .filter_map(|event| match event {
                SttEvent::EndOfTurn { text } => Some(text),
                _ => None,
            })
            .collect();
        let words: usize = ends
            .iter()
            .map(|text| text.split_whitespace().count())
            .sum();
        let grown = memory_mb().saturating_sub(before);
        println!(
            "{} turns, {words} words of {}, {grown} MB more",
            ends.len(),
            words_once * repeats
        );
        assert_eq!(ends.len(), 1);
        assert!(words * 10 >= words_once * repeats * 9, "{words} words");
        assert!(grown < 500, "{grown} MB more");
    }

    #[test]
    fn a_turn_is_read_in_pieces_and_its_text_is_whole() {
        // Each piece reads as its length in whole seconds.
        let lengths = std::cell::RefCell::new(Vec::new());
        let read = |samples: &[f32]| {
            lengths.borrow_mut().push(samples.len());
            format!("{}s", samples.len() / SAMPLE_RATE as usize)
        };
        let second = vec![0.5; SAMPLE_RATE as usize];
        let mut turn = TurnInPieces::default();
        for _ in 0..12 {
            turn.push(&second, &read);
        }
        // A pause after 12 seconds ends the piece once the person goes on.
        assert_eq!(turn.text_so_far(&read), "12s");
        turn.resumed();
        // 30 seconds without a pause are cut.
        for _ in 0..30 {
            turn.push(&second, &read);
        }
        let text = turn.text_so_far(&read);
        assert!(text.starts_with("12s "), "{text}");
        assert_eq!(text.split(' ').count(), 3, "{text}");
        // The end of the turn reads nothing twice.
        let reads = lengths.borrow().len();
        assert_eq!(turn.text_so_far(&read), text);
        assert_eq!(lengths.borrow().len(), reads);
        assert!(
            lengths
                .borrow()
                .iter()
                .all(|length| *length <= LONGEST_PIECE_SAMPLES)
        );
    }

    #[test]
    fn speech_without_a_pause_is_cut_where_it_is_quietest() {
        let mut piece = vec![0.5; LONGEST_PIECE_SAMPLES];
        let quiet_from = LONGEST_PIECE_SAMPLES - 3 * SAMPLE_RATE as usize;
        piece[quiet_from..quiet_from + CUT_WINDOW_SAMPLES].fill(0.01);
        let place = quietest_place(&piece);
        assert!((quiet_from..quiet_from + CUT_WINDOW_SAMPLES).contains(&place));
    }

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
