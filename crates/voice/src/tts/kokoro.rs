//! Kokoro voices, run directly with ONNX Runtime.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use heem_core::ports::PortError;
use ort::session::Session;
use ort::value::Tensor;

use super::espeak::{phonemize, phonemize_words};
use super::piper::{
    SpokenClause, align_from_durations, duration_steps_or_none, session_with_durations,
};
use super::timings::{ClauseTimings, TimingSource, WordTime, estimate_timings};

/// The inner value of a Kokoro voice that holds how long each token lasts.
const DURATIONS_VALUE: &str = "/Clip_output_0";
/// The audio samples one duration step stands for.
const SAMPLES_PER_DURATION_STEP: u32 = 600;
/// Kokoro's audio sample rate.
const SAMPLE_RATE: u32 = 24_000;
/// The most tokens Kokoro takes at once, not counting the pad at both ends.
const MAX_TOKENS: usize = 510;
/// The style vectors a voice has: one for each possible number of tokens
/// (0 to 510).
const STYLE_ROWS: usize = 511;
const STYLE_WIDTH: usize = 256;
/// The voices in `voices.bin` of the `kokoro-en-v0_19` release, in order.
const VOICE_NAMES: [&str; 11] = [
    "af",
    "af_bella",
    "af_nicole",
    "af_sarah",
    "af_sky",
    "am_adam",
    "am_michael",
    "bf_emma",
    "bf_isabella",
    "bm_george",
    "bm_lewis",
];

/// A loaded Kokoro voice.
pub struct KokoroVoice {
    session: Mutex<Session>,
    token_ids: HashMap<char, i64>,
    /// The style vectors of the chosen voice, `STYLE_ROWS` of `STYLE_WIDTH`.
    styles: Vec<f32>,
    /// The espeak-ng voice that gives the phonemes.
    espeak_voice: &'static str,
}

impl KokoroVoice {
    /// Load the voice `voice` (a name such as `af_bella`, or its number in
    /// `voices.bin`) from a directory with `model.onnx`, `tokens.txt` and
    /// `voices.bin`.
    pub fn load(dir: &Path, voice: &str) -> Result<Self, PortError> {
        let read = |name: &str| {
            std::fs::read(dir.join(name)).map_err(|error| {
                PortError::not_found(format!("no {name} in {}: {error}", dir.display()))
            })
        };
        let voice_number = match voice.parse::<usize>() {
            Ok(number) => number,
            Err(_) => VOICE_NAMES
                .iter()
                .position(|name| *name == voice)
                .ok_or_else(|| PortError::not_found(format!("no Kokoro voice named {voice}")))?,
        };

        let tokens_text = String::from_utf8(read("tokens.txt")?)
            .map_err(|_| PortError::other("tokens.txt is not text"))?;
        let mut token_ids = HashMap::new();
        for line in tokens_text.lines() {
            // A line is a symbol and its id; the symbol may be a space.
            let Some((symbol, id)) = line.rsplit_once(' ') else {
                continue;
            };
            if let (Ok(id), mut chars) = (id.parse::<i64>(), symbol.chars())
                && let (Some(symbol), None) = (chars.next(), chars.next())
            {
                token_ids.insert(symbol, id);
            }
        }

        let styles_bytes = read("voices.bin")?;
        let voice_bytes = STYLE_ROWS * STYLE_WIDTH * 4;
        let voice_start = voice_number * voice_bytes;
        let voice_slice = styles_bytes
            .get(voice_start..voice_start + voice_bytes)
            .ok_or_else(|| PortError::not_found(format!("voices.bin has no voice {voice}")))?;
        let styles = voice_slice
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect();

        Ok(Self {
            session: Mutex::new(session_with_durations(
                &read("model.onnx")?,
                DURATIONS_VALUE,
            )?),
            token_ids,
            styles,
            // The last four voices of the release are British.
            espeak_voice: if voice_number >= 7 { "en-gb" } else { "en-us" },
        })
    }

    /// Speak a text. A text over the token limit is spoken in parts.
    pub fn speak(&self, text: &str) -> Result<SpokenClause, PortError> {
        let mut spoken = SpokenClause {
            samples: Vec::new(),
            sample_rate: SAMPLE_RATE,
            phoneme_durations_samples: Vec::new(),
            timings: ClauseTimings::default(),
            timing_source: TimingSource::Voice,
        };
        let mut part_offset = 0;
        let mut remaining = text;
        while !remaining.trim().is_empty() {
            let skipped = remaining.len() - remaining.trim_start().len();
            remaining = &remaining[skipped..];
            part_offset += skipped;
            let part_length = self.part_length(remaining)?;
            let part = self.speak_part(&remaining[..part_length])?;

            // Each part is spoken on its own, so its word times start from
            // zero: put them after the parts before it.
            let before_ms = (spoken.samples.len() as u64 * 1000 / u64::from(SAMPLE_RATE)) as u32;
            spoken
                .timings
                .words
                .extend(part.timings.words.into_iter().map(|word| WordTime {
                    text_start: word.text_start + part_offset,
                    text_end: word.text_end + part_offset,
                    start_ms: word.start_ms + before_ms,
                }));
            if part.timing_source == TimingSource::Estimate {
                spoken.timing_source = TimingSource::Estimate;
            }
            spoken.samples.extend(part.samples);
            spoken
                .phoneme_durations_samples
                .extend(part.phoneme_durations_samples);

            remaining = &remaining[part_length..];
            part_offset += part_length;
        }
        Ok(spoken)
    }

    /// How many bytes of `text` to speak in one go.
    ///
    /// This is a reading of open question "To confirm 21": a text over the
    /// token limit is split at the last word boundary before the limit,
    /// preferring the end of a clause (a word with punctuation after it) when
    /// that is in the second half, and the parts are spoken in turn.
    fn part_length(&self, text: &str) -> Result<usize, PortError> {
        let phonemes = phonemize(text, self.espeak_voice)?;
        if self.known_tokens(&phonemes) <= MAX_TOKENS {
            return Ok(text.len());
        }
        let mut tokens = 0;
        let mut last_word_end = None;
        let mut last_clause_end = None;
        for word in phonemize_words(text, self.espeak_voice)? {
            tokens += self.known_tokens(&word.phonemes) + usize::from(tokens > 0);
            if tokens > MAX_TOKENS {
                break;
            }
            last_word_end = Some(word.span.end);
            if text[word.span.clone()].ends_with([',', '.', ';', ':', '!', '?'])
                && tokens * 2 >= MAX_TOKENS
            {
                last_clause_end = Some(word.span.end);
            }
        }
        if let Some(end) = last_clause_end.or(last_word_end) {
            return Ok(end.max(1));
        }
        // The first word alone is over the limit: cut it, and the rest of it
        // is spoken in the next part.
        let word_end = text.find(char::is_whitespace).unwrap_or(text.len());
        let mut failure = None;
        let length = split_oversized_word(&text[..word_end], |prefix| {
            match phonemize(prefix, self.espeak_voice) {
                Ok(phonemes) => self.known_tokens(&phonemes) <= MAX_TOKENS,
                Err(error) => {
                    failure = Some(error);
                    true
                }
            }
        });
        failure.map_or(Ok(length), Err)
    }

    fn known_tokens(&self, phonemes: &str) -> usize {
        phonemes
            .chars()
            .filter(|phoneme| self.token_ids.contains_key(phoneme))
            .count()
    }

    /// Speak a text that fits in the token limit.
    fn speak_part(&self, text: &str) -> Result<SpokenClause, PortError> {
        let phonemes = phonemize(text, self.espeak_voice)?
            .replace("dʒ", "ʤ")
            .replace("tʃ", "ʧ");
        // The ids are a pad, the tokens and a pad. Also where each phoneme's
        // id is.
        let mut ids = vec![0_i64];
        let mut id_positions = Vec::new();
        for phoneme in phonemes.chars() {
            if ids.len() > MAX_TOKENS {
                break;
            }
            if let Some(id) = self.token_ids.get(&phoneme) {
                id_positions.push((phoneme, ids.len()));
                ids.push(*id);
            }
        }
        let token_count = ids.len() - 1;
        if token_count == 0 {
            return Ok(SpokenClause {
                samples: Vec::new(),
                sample_rate: SAMPLE_RATE,
                phoneme_durations_samples: Vec::new(),
                timings: ClauseTimings::default(),
                timing_source: TimingSource::Estimate,
            });
        }
        ids.push(0);
        let id_count = ids.len();
        let style =
            self.styles[token_count * STYLE_WIDTH..(token_count + 1) * STYLE_WIDTH].to_vec();

        let failed = |error: ort::Error| PortError::other(format!("the voice failed: {error}"));
        let inputs = vec![
            (
                "tokens",
                Tensor::from_array(([1, id_count], ids))
                    .map_err(failed)?
                    .upcast(),
            ),
            (
                "style",
                Tensor::from_array(([1, STYLE_WIDTH], style))
                    .map_err(failed)?
                    .upcast(),
            ),
            (
                "speed",
                Tensor::from_array(([1], vec![1.0_f32]))
                    .map_err(failed)?
                    .upcast(),
            ),
        ];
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
        let durations_samples: Vec<u32> = duration_steps_or_none(outputs.get(DURATIONS_VALUE))
            .into_iter()
            .map(|steps| steps * SAMPLES_PER_DURATION_STEP)
            .collect();
        let samples = audio.to_vec();

        let aligned = (durations_samples.len() == id_count)
            .then(|| {
                align_from_durations(
                    text,
                    self.espeak_voice,
                    &id_positions,
                    &durations_samples,
                    SAMPLE_RATE,
                )
            })
            .flatten();
        let (timings, timing_source) = match aligned {
            Some(timings) => (timings, TimingSource::Voice),
            None => (
                estimate_timings(text, &samples, SAMPLE_RATE),
                TimingSource::Estimate,
            ),
        };
        Ok(SpokenClause {
            samples,
            sample_rate: SAMPLE_RATE,
            phoneme_durations_samples: durations_samples,
            timings,
            timing_source,
        })
    }
}

/// How many bytes of a word that is too long to speak in one go to take: the
/// longest start of it, cut at a character boundary, for which `fits` is true.
/// At least one character.
fn split_oversized_word(word: &str, mut fits: impl FnMut(&str) -> bool) -> usize {
    let boundaries: Vec<usize> = word
        .char_indices()
        .map(|(index, _)| index)
        .skip(1)
        .chain([word.len()])
        .collect();
    // `fits` only gets harder as the start grows, so bisect.
    let (mut low, mut high) = (0, boundaries.len());
    while low < high {
        let middle = (low + high).div_ceil(2);
        if fits(&word[..boundaries[middle - 1]]) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    boundaries[low.max(1) - 1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::models_dir;

    #[test]
    fn an_oversized_word_is_cut_inside_the_limit_at_a_character_boundary() {
        let word = "ééééééééééééé";
        // Each é is two bytes; at most five characters fit.
        let length = split_oversized_word(word, |prefix| prefix.chars().count() <= 5);
        assert_eq!(length, 10);
        assert_eq!(split_oversized_word(word, |_| false), 2);
        assert_eq!(split_oversized_word(word, |_| true), word.len());
    }

    fn voice() -> KokoroVoice {
        KokoroVoice::load(&models_dir().join("kokoro-en-v0_19"), "af_bella").unwrap()
    }

    #[test]
    #[ignore = "needs models: see crates/voice/README.md"]
    fn a_sentence_becomes_sound_with_word_times() {
        let spoken = voice()
            .speak("The quick brown fox jumps over the lazy dog.")
            .unwrap();
        let audio_ms = (spoken.samples.len() as u64 * 1000 / u64::from(spoken.sample_rate)) as u32;
        assert!((1500..6000).contains(&audio_ms), "{audio_ms} ms");
        let loudest = spoken
            .samples
            .iter()
            .fold(0.0_f32, |max, s| max.max(s.abs()));
        assert!(loudest > 0.05, "the sound is silent");

        let from_durations: u32 = spoken.phoneme_durations_samples.iter().sum();
        let difference = from_durations.abs_diff(spoken.samples.len() as u32);
        assert!(
            difference <= SAMPLES_PER_DURATION_STEP,
            "off by {difference}"
        );

        assert_eq!(spoken.timing_source, TimingSource::Voice);
        let words = &spoken.timings.words;
        assert_eq!(words.len(), 9);
        for pair in words.windows(2) {
            assert!(pair[0].start_ms < pair[1].start_ms, "{words:?}");
        }
        assert!(words.last().unwrap().start_ms < audio_ms, "{words:?}");
    }
}
