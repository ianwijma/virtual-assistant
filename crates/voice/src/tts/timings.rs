//! When each word of a clause is spoken, so a tag in the text can be put at
//! the right moment of the audio. Not tied to one voice: Piper, Kokoro and the
//! cloud voices all end up as `ClauseTimings`.

use std::ops::Range;

use super::espeak::WordPhonemes;

/// Audio quieter than this (of a full scale of 1.0) counts as silence when the
/// timings are estimated.
const SILENCE_AMPLITUDE: f32 = 0.01;

/// Where a clause's timings come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingSource {
    /// The voice's own durations, or a cloud voice's times.
    Voice,
    /// A guess from the text's length.
    Estimate,
}

/// The moment one word starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordTime {
    /// Where the word starts in the clause's text, in bytes.
    pub text_start: usize,
    /// Where the word ends in the clause's text, in bytes.
    pub text_end: usize,
    /// When the word starts in the clause's audio, in milliseconds.
    pub start_ms: u32,
}

/// The words of a clause, in order, with their start times.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClauseTimings {
    pub words: Vec<WordTime>,
}

/// The time of the word that holds `text_offset`, or else the first word after
/// it. An offset past the last word gets the last word's time. A clause
/// without words gives 0.
pub fn tag_time_ms(timings: &ClauseTimings, text_offset: usize) -> u32 {
    timings
        .words
        .iter()
        .find(|word| text_offset < word.text_end)
        .or(timings.words.last())
        .map_or(0, |word| word.start_ms)
}

/// The start time of each word, from the voice's phoneme durations.
///
/// `sentence` is the clause's phonemes, each with the audio sample where it
/// starts (spaces left out). `words` are the phonemes of each word on its own.
/// espeak-ng joins some short words and reduces others, so the words' phonemes
/// are lined up with the sentence's by an edit-distance alignment, not by
/// counting. Gives `None` when too little of it lines up to be trusted.
pub fn align_words(
    words: &[WordPhonemes],
    sentence: &[(char, u32)],
    sample_rate: u32,
) -> Option<ClauseTimings> {
    let word_chars: Vec<(char, usize)> = words
        .iter()
        .enumerate()
        .flat_map(|(index, word)| word.phonemes.chars().map(move |c| (c, index)))
        .filter(|(c, _)| !c.is_whitespace())
        .collect();
    if words.is_empty() || sentence.is_empty() || word_chars.is_empty() || sample_rate == 0 {
        return None;
    }
    let (rows, columns) = (word_chars.len(), sentence.len());

    // Edit distance, word characters down and sentence characters across.
    let cell = |row: usize, column: usize| row * (columns + 1) + column;
    let mut cost = vec![0u32; (rows + 1) * (columns + 1)];
    for row in 0..=rows {
        cost[cell(row, 0)] = row as u32;
    }
    for column in 0..=columns {
        cost[cell(0, column)] = column as u32;
    }
    for row in 1..=rows {
        for column in 1..=columns {
            let same = word_chars[row - 1].0 == sentence[column - 1].0;
            cost[cell(row, column)] = (cost[cell(row - 1, column - 1)] + u32::from(!same))
                .min(cost[cell(row - 1, column)] + 1)
                .min(cost[cell(row, column - 1)] + 1);
        }
    }

    // Walk back, noting for each word character the sentence position it lands on.
    let mut landing = vec![0usize; rows];
    let mut matched = 0usize;
    let (mut row, mut column) = (rows, columns);
    while row > 0 || column > 0 {
        if row > 0 && column > 0 {
            let same = word_chars[row - 1].0 == sentence[column - 1].0;
            if cost[cell(row, column)] == cost[cell(row - 1, column - 1)] + u32::from(!same) {
                landing[row - 1] = column - 1;
                matched += usize::from(same);
                row -= 1;
                column -= 1;
                continue;
            }
        }
        if row > 0 && cost[cell(row, column)] == cost[cell(row - 1, column)] + 1 {
            landing[row - 1] = column.min(columns - 1);
            row -= 1;
        } else {
            column -= 1;
        }
    }
    if matched * 2 < rows {
        return None;
    }

    let mut timings = ClauseTimings::default();
    let mut first_char = vec![None; words.len()];
    for (index, (_, word)) in word_chars.iter().enumerate() {
        first_char[*word].get_or_insert(index);
    }
    let mut previous_ms = 0u32;
    for (word, first) in words.iter().zip(first_char) {
        let start_ms = first.map_or(previous_ms, |index| {
            let sample = sentence[landing[index]].1;
            (u64::from(sample) * 1000 / u64::from(sample_rate)) as u32
        });
        let start_ms = start_ms.max(previous_ms);
        previous_ms = start_ms;
        timings.words.push(WordTime {
            text_start: word.span.start,
            text_end: word.span.end,
            start_ms,
        });
    }
    Some(timings)
}

/// A guess at the start times: the audio without its silent start and end is
/// shared out over the words by where each begins in the text.
pub fn estimate_timings(text: &str, samples: &[f32], sample_rate: u32) -> ClauseTimings {
    let spans = word_spans(text);
    let loud = |sample: &f32| sample.abs() >= SILENCE_AMPLITUDE;
    let first = samples.iter().position(loud).unwrap_or(0);
    let last = samples.iter().rposition(loud).map_or(0, |index| index + 1);
    let (from_ms, to_ms) = if sample_rate == 0 || last <= first {
        (0.0, 0.0)
    } else {
        (
            first as f64 * 1000.0 / f64::from(sample_rate),
            last as f64 * 1000.0 / f64::from(sample_rate),
        )
    };
    let total_chars = text.chars().count().max(1) as f64;
    ClauseTimings {
        words: spans
            .into_iter()
            .map(|span| {
                let chars_before = text[..span.start].chars().count() as f64;
                WordTime {
                    text_start: span.start,
                    text_end: span.end,
                    start_ms: (from_ms + (to_ms - from_ms) * chars_before / total_chars) as u32,
                }
            })
            .collect(),
    }
}

/// ElevenLabs gives the time of each character. `characters` are the
/// characters of the text as strings, and `character_start_times_ms` when each
/// starts, in milliseconds. A word starts at its first character.
pub fn timings_from_character_times(
    characters: &[String],
    character_start_times_ms: &[u32],
) -> ClauseTimings {
    let mut timings = ClauseTimings::default();
    let mut offset = 0usize;
    let mut open = false;
    for (character, &start_ms) in characters.iter().zip(character_start_times_ms) {
        let end = offset + character.len();
        if character.chars().all(char::is_whitespace) {
            open = false;
        } else if open {
            if let Some(word) = timings.words.last_mut() {
                word.text_end = end;
            }
        } else {
            open = true;
            timings.words.push(WordTime {
                text_start: offset,
                text_end: end,
                start_ms,
            });
        }
        offset = end;
    }
    timings
}

/// Cartesia gives the time of each word. `words` are the words in order and
/// `start_seconds` when each starts. They are found again in `text` to know
/// where each is; a word that is not there is left out.
pub fn timings_from_word_times(
    text: &str,
    words: &[String],
    start_seconds: &[f32],
) -> ClauseTimings {
    let mut timings = ClauseTimings::default();
    let mut cursor = 0usize;
    for (word, &start) in words.iter().zip(start_seconds) {
        let Some(found) = text[cursor..].find(word.as_str()) else {
            continue;
        };
        let text_start = cursor + found;
        cursor = text_start + word.len();
        timings.words.push(WordTime {
            text_start,
            text_end: cursor,
            start_ms: (start.max(0.0) * 1000.0).round() as u32,
        });
    }
    timings
}

fn word_spans(text: &str) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut start = None;
    for (index, character) in text.char_indices().chain([(text.len(), ' ')]) {
        match (start, character.is_whitespace()) {
            (None, false) => start = Some(index),
            (Some(word_start), true) => {
                spans.push(word_start..index);
                start = None;
            }
            _ => {}
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(span: Range<usize>, phonemes: &str) -> WordPhonemes {
        WordPhonemes {
            span,
            phonemes: phonemes.into(),
        }
    }

    /// Each character of `phonemes` lasts `step` samples.
    fn sentence(phonemes: &str, step: u32) -> Vec<(char, u32)> {
        phonemes
            .chars()
            .filter(|c| *c != ' ')
            .enumerate()
            .map(|(index, c)| (c, index as u32 * step))
            .collect()
    }

    #[test]
    fn words_line_up_with_a_merged_group() {
        // "the quick fox": espeak-ng joins "the" and "quick" in the sentence and
        // reduces the vowel of "the".
        let words = [word(0..3, "ðiː"), word(4..9, "kwɪk"), word(10..13, "fɒks")];
        // 1000 samples a phoneme at 1000 Hz: one phoneme a second.
        let timings = align_words(&words, &sentence("ðəkwɪk fɑːks", 1000), 1000).unwrap();
        let starts: Vec<u32> = timings.words.iter().map(|w| w.start_ms).collect();
        // "ðə" is 2 characters, "kwɪk" 4 more, so "fɒks" starts at character 6.
        assert_eq!(starts[0], 0);
        assert_eq!(starts[1], 2000);
        assert_eq!(starts[2], 6000);
        assert_eq!(timings.words[1].text_start, 4);
        assert_eq!(timings.words[1].text_end, 9);
    }

    #[test]
    fn unrelated_phonemes_do_not_line_up() {
        let words = [word(0..3, "abcdef")];
        assert!(align_words(&words, &sentence("xyz", 10), 1000).is_none());
    }

    #[test]
    fn a_tag_gets_the_time_of_its_word() {
        let timings = ClauseTimings {
            words: vec![
                WordTime {
                    text_start: 0,
                    text_end: 5,
                    start_ms: 100,
                },
                WordTime {
                    text_start: 6,
                    text_end: 11,
                    start_ms: 700,
                },
            ],
        };
        assert_eq!(tag_time_ms(&timings, 2), 100);
        assert_eq!(tag_time_ms(&timings, 5), 700, "between words: the next one");
        assert_eq!(tag_time_ms(&timings, 8), 700);
        assert_eq!(tag_time_ms(&timings, 40), 700, "past the end: the last one");
        assert_eq!(tag_time_ms(&ClauseTimings::default(), 3), 0);
    }

    #[test]
    fn the_estimate_leaves_out_silence() {
        // 1 kHz: 200 silent samples, 1000 loud, 300 silent.
        let mut samples = vec![0.0; 200];
        samples.extend(vec![0.5; 1000]);
        samples.extend(vec![0.0; 300]);
        let timings = estimate_timings("ab cd", &samples, 1000);
        assert_eq!(timings.words.len(), 2);
        assert_eq!(timings.words[0].start_ms, 200);
        // "cd" starts after 3 of 5 characters: 200 + 1000 * 3 / 5.
        assert_eq!(timings.words[1].start_ms, 800);
        assert_eq!(
            (timings.words[1].text_start, timings.words[1].text_end),
            (3, 5)
        );
    }

    #[test]
    fn elevenlabs_character_times_become_words() {
        let characters: Vec<String> = "hi you".chars().map(String::from).collect();
        let times = [0, 50, 100, 150, 200, 250];
        let timings = timings_from_character_times(&characters, &times);
        assert_eq!(
            timings.words,
            vec![
                WordTime {
                    text_start: 0,
                    text_end: 2,
                    start_ms: 0
                },
                WordTime {
                    text_start: 3,
                    text_end: 6,
                    start_ms: 150
                },
            ]
        );
    }

    #[test]
    fn cartesia_word_times_become_words() {
        let words = vec!["hello".to_string(), "there".to_string()];
        let timings = timings_from_word_times("hello there", &words, &[0.0, 0.52]);
        assert_eq!(timings.words[1].text_start, 6);
        assert_eq!(timings.words[1].text_end, 11);
        assert_eq!(timings.words[1].start_ms, 520);
    }
}
