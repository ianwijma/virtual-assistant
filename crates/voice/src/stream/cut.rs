//! What the person heard of an answer that was cut: whole clauses played to
//! the end, and the cut clause up to the last word that was played.

use heem_core::ports::text_to_speech::ClauseTimings;
use heem_protocol::audio::{AudioFrame, SPEECH_FRAME_SAMPLES, SPEECH_SAMPLE_RATE};

/// Samples in one millisecond of speech.
const SAMPLES_PER_MS: usize = SPEECH_SAMPLE_RATE as usize / 1000;

/// A frame whose samples are all quieter than this is silence.
const SILENCE_LEVEL: u16 = 100;

/// Where one clause sits in the answer's audio.
#[derive(Clone, Debug)]
pub(super) struct SpokenClause {
    /// First sample of the clause, counted from the start of the answer.
    pub start: usize,
    /// First sample after the clause.
    pub end: usize,
    /// The word times, when the voice gave them.
    pub timings: Option<ClauseTimings>,
}

/// A word's end in the clause text, and the sample where it starts.
struct PlacedWord {
    text_end: usize,
    start: usize,
}

/// The text of the answer that was heard when `samples_played` samples were played.
pub(super) fn heard_text(
    texts: &[String],
    spoken: &[SpokenClause],
    frames: &[AudioFrame],
    samples_played: u64,
) -> String {
    let played = samples_played as usize;
    let mut pieces: Vec<&str> = Vec::new();
    for (text, clause) in texts.iter().zip(spoken) {
        // A clause that got no audio was never heard.
        if clause.start == clause.end {
            continue;
        }
        if clause.end <= played {
            pieces.push(text.trim());
        } else {
            if clause.start <= played {
                let words = place_words(text, clause, frames);
                if let Some(cut) = last_played_word_end(&words, played) {
                    pieces.push(text[..cut].trim());
                }
            }
            break;
        }
    }
    pieces.join(" ")
}

/// The end of the last word whose successor has started to sound.
fn last_played_word_end(words: &[PlacedWord], played: usize) -> Option<usize> {
    words
        .windows(2)
        .take_while(|pair| pair[1].start <= played)
        .last()
        .map(|pair| pair[0].text_end)
}

fn place_words(text: &str, clause: &SpokenClause, frames: &[AudioFrame]) -> Vec<PlacedWord> {
    match &clause.timings {
        Some(timings) => timings
            .words
            .iter()
            .map(|word| PlacedWord {
                text_end: word.text_end,
                start: clause.start + word.start_ms as usize * SAMPLES_PER_MS,
            })
            .collect(),
        None => estimate_words(text, clause, frames),
    }
}

/// Without word times: a word starts where its place in the text, as a share
/// of the text, falls in the clause's audio without its silent ends.
fn estimate_words(text: &str, clause: &SpokenClause, frames: &[AudioFrame]) -> Vec<PlacedWord> {
    let first_frame = clause.start / SPEECH_FRAME_SAMPLES;
    let end_frame = (clause.end / SPEECH_FRAME_SAMPLES).min(frames.len());
    let clause_frames = &frames[first_frame.min(end_frame)..end_frame];
    let is_sound = |frame: &AudioFrame| {
        frame
            .samples
            .iter()
            .any(|sample| sample.unsigned_abs() >= SILENCE_LEVEL)
    };
    let (sound_start, sound_end) = match (
        clause_frames.iter().position(is_sound),
        clause_frames.iter().rposition(is_sound),
    ) {
        (Some(first), Some(last)) => (first, last + 1),
        _ => (0, clause_frames.len()),
    };
    let sound_start_sample = clause.start + sound_start * SPEECH_FRAME_SAMPLES;
    let sound_samples = (sound_end - sound_start) * SPEECH_FRAME_SAMPLES;
    text.split_whitespace()
        .map(|word| {
            let text_start = word.as_ptr() as usize - text.as_ptr() as usize;
            PlacedWord {
                text_end: text_start + word.len(),
                start: sound_start_sample + sound_samples * text_start / text.len().max(1),
            }
        })
        .collect()
}
