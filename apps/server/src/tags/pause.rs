//! The silence of `[[pause:ms]]`, put into a clause's sound.
//!
//! A pause before a clause's words is silence in front of its sound. A pause between two
//! words is put where the second word starts, which is known only when the clause's sound
//! is complete, so such a clause is held back until then.

use heem_core::ports::text_to_speech::{ClauseTimings, PlacedExpression};
use heem_protocol::audio::{AudioFrame, FRAME_MS, SPEECH_FRAME_SAMPLES, SPEECH_SAMPLE_RATE};
use heem_voice::audio::to_speech_frames;

use super::speech::{estimate_tag_ms, expression_time_ms, voice_time_ms, word_core, words_of};

/// How far from a word's start the quietest place is looked for: the times of a cloud
/// voice are off by some tens of milliseconds, and a cut in a loud sound clicks.
const QUIET_SEARCH_MS: usize = 50;

/// The length of sound that is compared when the quietest place is looked for.
const QUIET_BLOCK_MS: usize = 5;

/// A pause in a clause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pause {
    /// Where it stands in the clause's text, in bytes. 0 is before the words.
    pub place: usize,
    /// How long it is, in whole frames.
    pub frame_count: usize,
    /// What the voice does right after it, at the same place: a laugh before the next word.
    pub before: Option<PlacedExpression>,
    /// The voice makes a sound, such as a laugh, at the same place before it, so it does not
    /// come first in the clause, also not at place 0.
    pub follows_sound: bool,
}

impl Pause {
    /// A pause of about `ms`, in whole frames.
    pub fn new(place: usize, ms: u32) -> Self {
        let frame_ms = FRAME_MS as usize;
        Self {
            place,
            frame_count: (ms as usize + frame_ms / 2) / frame_ms,
            before: None,
            follows_sound: false,
        }
    }

    /// It comes before all sound of its clause.
    pub fn is_lead(self) -> bool {
        self.place == 0 && !self.follows_sound
    }

    /// How long it is.
    pub fn length_ms(self) -> u32 {
        (self.frame_count * FRAME_MS as usize) as u32
    }
}

/// Silence of this many frames.
pub(super) fn silence(frame_count: usize) -> Vec<AudioFrame> {
    vec![AudioFrame::speech_silence(); frame_count]
}

/// Put the pauses between the words of a clause into its sound, and move the word times
/// that come after them. `timings` are the times in `samples`.
pub(super) fn put_in(
    pauses: &[Pause],
    text: &str,
    samples: &[i16],
    timings: &mut Option<ClauseTimings>,
) -> Vec<AudioFrame> {
    // When each pause comes, in the sound without pauses. `None`: after the last word.
    let mut timed: Vec<(Option<u32>, Pause)> = pauses
        .iter()
        .map(|pause| {
            let at_ms = pause
                .before
                .and_then(|expression| expression_time_ms(timings.as_ref()?, expression))
                .or_else(|| pause_ms(timings.as_ref(), text, pause.place, samples));
            (at_ms, *pause)
        })
        .collect();
    timed.sort_by_key(|(at_ms, _)| at_ms.unwrap_or(u32::MAX));

    let mut out = Vec::new();
    let mut from = 0;
    for (at_ms, pause) in &timed {
        let cut = at_ms
            .map_or(samples.len(), |at_ms| quiet_place(samples, at_ms))
            .max(from);
        out.extend_from_slice(&samples[from..cut]);
        out.resize(out.len() + pause.frame_count * SPEECH_FRAME_SAMPLES, 0);
        from = cut;
    }
    out.extend_from_slice(&samples[from..]);

    if let Some(timings) = timings {
        for word in &mut timings.words {
            let before: u32 = timed
                .iter()
                .filter(|(at_ms, _)| at_ms.is_some_and(|at_ms| at_ms <= word.start_ms))
                .map(|(_, pause)| pause.length_ms())
                .sum();
            word.start_ms += before;
        }
    }
    to_speech_frames(&out)
}

/// When a pause at byte `place` comes: at the start of the first word that does not end
/// before it. `None` when it stands after the last word.
fn pause_ms(
    timings: Option<&ClauseTimings>,
    text: &str,
    place: usize,
    samples: &[i16],
) -> Option<u32> {
    let word = words_of(text)
        .map(|word| word_core(text, word))
        .find(|word| place < word.end)?;
    Some(
        timings
            .and_then(|timings| voice_time_ms(timings, text, word.start))
            .unwrap_or_else(|| estimate_tag_ms(text, word.start, samples)),
    )
}

/// The quietest place close to a time, as an index in `samples`.
fn quiet_place(samples: &[i16], at_ms: u32) -> usize {
    let per_ms = SPEECH_SAMPLE_RATE as usize / 1000;
    let block = QUIET_BLOCK_MS * per_ms;
    let at = (at_ms as usize * per_ms).min(samples.len());
    let from = at.saturating_sub(QUIET_SEARCH_MS * per_ms);
    let to = (at + QUIET_SEARCH_MS * per_ms).min(samples.len());
    samples[from..to]
        .chunks_exact(block)
        .enumerate()
        .map(|(index, sound)| {
            let middle = from + index * block + block / 2;
            let loudness: u64 = sound.iter().map(|s| u64::from(s.unsigned_abs())).sum();
            (loudness, middle.abs_diff(at), middle)
        })
        .min()
        .map_or(at, |(_, _, middle)| middle)
}

#[cfg(test)]
mod tests {
    use heem_core::character::VoiceExpression;
    use heem_core::ports::text_to_speech::{ExpressionTime, TimingSource, WordTime};

    use super::*;

    /// Samples in this many milliseconds of speech.
    const fn ms(milliseconds: usize) -> usize {
        milliseconds * SPEECH_SAMPLE_RATE as usize / 1000
    }

    fn loud(sound: &[i16]) -> bool {
        sound.iter().all(|sample| *sample == 5000)
    }

    fn quiet(sound: &[i16]) -> bool {
        sound.iter().all(|sample| *sample == 0)
    }

    #[test]
    fn a_pause_between_two_words_is_silence_before_the_second() {
        // "Good" is loud for 100 ms, then 20 ms of quiet, then "morning".
        let samples = [
            vec![5000_i16; ms(100)],
            vec![0; ms(20)],
            vec![5000; ms(100)],
        ]
        .concat();
        let word = |text_start, text_end, start_ms| WordTime {
            text_start,
            text_end,
            start_ms,
        };
        let mut timings = Some(ClauseTimings {
            // The voice is 15 ms late.
            words: vec![word(0, 4, 0), word(5, 12, 135)],
            expressions: Vec::new(),
            source: TimingSource::Voice,
        });
        let pause = Pause::new(5, 500);
        let frames = put_in(&[pause], "Good morning", &samples, &mut timings);
        let out: Vec<i16> = frames.into_iter().flat_map(|frame| frame.samples).collect();

        assert_eq!(pause.length_ms(), 500);
        // The sound is whole: nothing of a word is behind the wrong side of the silence.
        assert!(loud(&out[..ms(100)]));
        assert!(quiet(&out[ms(100)..ms(100 + 20 + 500)]));
        assert!(loud(&out[ms(620)..ms(720)]));
        let starts: Vec<u32> = timings.unwrap().words.iter().map(|w| w.start_ms).collect();
        assert_eq!(starts, [0, 635]);
    }

    #[test]
    fn a_pause_before_a_laugh_comes_before_the_laugh_and_one_after_it_before_the_word() {
        // "Good", then a laugh at 100 ms, then "morning" at 300 ms.
        let samples = vec![5000_i16; ms(400)];
        let laugh = PlacedExpression {
            place: 5,
            expression: VoiceExpression::Laugh,
        };
        let word = |text_start, text_end, start_ms| WordTime {
            text_start,
            text_end,
            start_ms,
        };
        for (before, silence_from) in [(Some(laugh), 100), (None, 300)] {
            let mut timings = Some(ClauseTimings {
                words: vec![word(0, 4, 0), word(5, 12, 300)],
                expressions: vec![ExpressionTime {
                    placed: laugh,
                    start_ms: 100,
                }],
                source: TimingSource::Voice,
            });
            let pause = Pause {
                before,
                ..Pause::new(5, 100)
            };
            let frames = put_in(&[pause], "Good morning", &samples, &mut timings);
            let out: Vec<i16> = frames.into_iter().flat_map(|frame| frame.samples).collect();
            assert!(loud(&out[..ms(silence_from - 5)]));
            assert!(quiet(&out[ms(silence_from + 5)..ms(silence_from + 95)]));
            assert_eq!(timings.unwrap().words[1].start_ms, 400);
        }
    }

    #[test]
    fn a_pause_after_the_last_word_is_silence_at_the_end() {
        let samples = vec![5000_i16; ms(100)];
        // The pause stands before the full stop.
        let frames = put_in(&[Pause::new(4, 100)], "Wait.", &samples, &mut None);
        let out: Vec<i16> = frames.into_iter().flat_map(|frame| frame.samples).collect();
        assert_eq!(out.len(), ms(200));
        assert!(loud(&out[..ms(100)]));
        assert!(quiet(&out[ms(100)..]));
    }
}
