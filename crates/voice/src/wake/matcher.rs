//! Finding a wake phrase in text, by its letters and by its sound.

use std::ops::Range;

use heem_core::ports::wake_word::WakePhrase;
use heem_protocol::ids::AssistantId;

use super::sounds::{SoundsOfWords, likeness};

/// A speech model can write a wake phrase as this many words more than it has: "h. e. s." for
/// "hey cheese".
const EXTRA_WORDS: usize = 2;

/// Words with this many sounds more than the phrase are not compared.
const EXTRA_SOUNDS: usize = 3;

/// How much more a difference in sound weighs in the middle of a sentence.
const STRICTER_ELSEWHERE: f32 = 3.0;

/// The best place where a wake phrase was found in a text.
#[derive(Clone, Debug, PartialEq)]
pub struct WakeMatch {
    /// The assistant the phrase belongs to.
    pub assistant: AssistantId,
    /// The spelling that matched, as it was given.
    pub spelling: String,
    /// How close the text is to the spelling, from 0 to 1. Compare it with the sensitivity.
    pub score: f32,
    /// Where the matched words are in the text, in bytes.
    pub heard_at: Range<usize>,
}

/// A word of a text, as it is compared.
struct Word {
    /// Lowercase and without apostrophes.
    letters: String,
    /// Where it is in the text, in bytes.
    at: Range<usize>,
    /// It is the first of the text or of a sentence.
    starts_sentence: bool,
}

/// The words of a text. Other symbols than letters, digits and apostrophes part them.
fn words_of(text: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut letters = String::new();
    let mut at = 0..0;
    let mut starts_sentence = true;
    for (index, character) in text.char_indices().chain([(text.len(), ' ')]) {
        if character.is_alphanumeric() {
            if letters.is_empty() {
                at.start = index;
            }
            letters.extend(character.to_lowercase());
            at.end = index + character.len_utf8();
            continue;
        }
        if character == '\'' {
            continue;
        }
        if !letters.is_empty() {
            words.push(Word {
                letters: std::mem::take(&mut letters),
                at: at.clone(),
                starts_sentence,
            });
            starts_sentence = false;
        }
        // The points of spelled letters, as in "h. e. s.", end no sentence.
        starts_sentence |= matches!(character, '.' | '!' | '?')
            && words
                .last()
                .is_none_or(|word| word.letters.chars().count() > 1);
    }
    words
}

/// A place where a phrase may have been said.
struct Candidate {
    /// The first word and the one after the last.
    words: Range<usize>,
    /// How well the letters alone match. It decides between phrases that sound the same.
    letters_score: f32,
    found: WakeMatch,
}

/// Every place a phrase can be compared with, each with its score: how alike it sounds. The
/// letters count only when the sounds cannot be told: "the cheese" and "hey cheese" look much
/// alike. A likeness counts in full at the start of a sentence, where a name is called.
/// Elsewhere a difference weighs more, so that "pass me a cheese" does not wake.
fn candidates(text: &str, phrases: &[WakePhrase]) -> Vec<Candidate> {
    let words = words_of(text);
    let mut sounds = SoundsOfWords::default();
    let mut found = Vec::new();
    for phrase in phrases {
        for spelling in &phrase.spellings {
            let wanted_words = words_of(spelling);
            if wanted_words.is_empty() {
                continue;
            }
            let count = wanted_words.len();
            let wanted_letters = joined(&wanted_words);
            let wanted_sounds: Vec<char> = wanted_words
                .iter()
                .flat_map(|word| sounds.of(&word.letters).to_vec())
                .collect();
            for start in 0..words.len() {
                let mut heard_sounds: Vec<char> = Vec::new();
                for end in start + 1..=(start + count + EXTRA_WORDS).min(words.len()) {
                    let heard = &words[start..end];
                    heard_sounds.extend_from_slice(sounds.of(&words[end - 1].letters));
                    let letters_score = if heard.len() == count {
                        similarity(&joined(heard), &wanted_letters)
                    } else {
                        0.0
                    };
                    let alike = if wanted_sounds.is_empty() {
                        letters_score
                    } else if heard_sounds.len() > wanted_sounds.len() + EXTRA_SOUNDS {
                        0.0
                    } else {
                        likeness(&heard_sounds, &wanted_sounds)
                    };
                    let score = if heard[0].starts_sentence {
                        alike
                    } else {
                        (1.0 - STRICTER_ELSEWHERE * (1.0 - alike)).max(0.0)
                    };
                    found.push(Candidate {
                        words: start..end,
                        letters_score,
                        found: WakeMatch {
                            assistant: phrase.assistant.clone(),
                            spelling: spelling.clone(),
                            score,
                            heard_at: heard[0].at.start..heard[heard.len() - 1].at.end,
                        },
                    });
                }
            }
        }
    }
    // The best first. The sort keeps the order of what is equal, so the first phrase wins.
    found.sort_by(|a, b| {
        b.found
            .score
            .total_cmp(&a.found.score)
            .then(b.letters_score.total_cmp(&a.letters_score))
    });
    found
}

fn joined(words: &[Word]) -> String {
    let letters: Vec<&str> = words.iter().map(|word| word.letters.as_str()).collect();
    letters.join(" ")
}

/// Find the phrase that is closest to some words of the text. The first one
/// wins on a tie. Gives `None` when no spelling has words or the text has none.
pub fn best_match(text: &str, phrases: &[WakePhrase]) -> Option<WakeMatch> {
    candidates(text, phrases)
        .into_iter()
        .next()
        .map(|best| best.found)
}

/// Every place where a phrase is heard with a score of at least `minimum`
/// and above zero, in the order of the text. Places do not overlap: where two
/// overlap, the closer one is kept.
pub fn all_matches(text: &str, phrases: &[WakePhrase], minimum: f32) -> Vec<WakeMatch> {
    let mut kept: Vec<Candidate> = Vec::new();
    for candidate in candidates(text, phrases) {
        let is_heard = candidate.found.score > 0.0 && candidate.found.score >= minimum;
        let is_apart = kept.iter().all(|other| {
            candidate.words.end <= other.words.start || other.words.end <= candidate.words.start
        });
        if is_heard && is_apart {
            kept.push(candidate);
        }
    }
    kept.sort_by_key(|candidate| candidate.words.start);
    kept.into_iter().map(|candidate| candidate.found).collect()
}

/// 1 for equal texts, falling to 0 as they differ.
fn similarity(heard: &str, wanted: &str) -> f32 {
    let longest = heard.chars().count().max(wanted.chars().count());
    if longest == 0 {
        return 1.0;
    }
    (1.0 - levenshtein(heard, wanted) as f32 / longest as f32).clamp(0.0, 1.0)
}

/// The number of single-character edits between two texts.
fn levenshtein(a: &str, b: &str) -> usize {
    let b_chars: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b_chars.len()).collect();
    let mut current = vec![0; b_chars.len() + 1];
    for (row, a_char) in a.chars().enumerate() {
        current[0] = row + 1;
        for (column, b_char) in b_chars.iter().enumerate() {
            let substitution = previous[column] + usize::from(a_char != *b_char);
            current[column + 1] = substitution
                .min(previous[column + 1] + 1)
                .min(current[column] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b_chars.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sensitivity of a household that set none.
    const LIMIT: f32 = 0.8;

    fn phrase(spellings: &[&str]) -> Vec<WakePhrase> {
        vec![WakePhrase {
            assistant: AssistantId("a".into()),
            spellings: spellings.iter().map(|text| text.to_string()).collect(),
        }]
    }

    fn score(text: &str, spelling: &str) -> f32 {
        best_match(text, &phrase(&[spelling])).map_or(0.0, |found| found.score)
    }

    #[test]
    fn an_exact_phrase_in_a_longer_sentence_scores_one() {
        let text = "Hey, Jeff! What time is it?";
        let found = best_match(text, &phrase(&["hey jeff"])).unwrap();
        assert_eq!(found.score, 1.0);
        assert_eq!(found.spelling, "hey jeff");
        assert_eq!(&text[found.heard_at], "Hey, Jeff");
    }

    #[test]
    fn a_near_miss_scores_high() {
        let score = score("hey jef what time is it", "hey jeff");
        assert!(score > LIMIT, "{score}");
    }

    #[test]
    fn unrelated_text_scores_low() {
        for text in ["what time is it", "turn on the lights", "see you tomorrow"] {
            let score = score(text, "hey jeff");
            assert!(score < 0.6, "{text}: {score}");
        }
    }

    #[test]
    fn the_other_spelling_is_found() {
        let found = best_match(
            "okay geoff are you there",
            &phrase(&["hey jeff", "okay geoff"]),
        )
        .unwrap();
        assert_eq!(found.spelling, "okay geoff");
        assert_eq!(found.score, 1.0);
    }

    /// What the small speech model wrote when generated voices said the phrase.
    #[test]
    fn a_name_written_as_other_words_that_sound_alike_is_heard() {
        for (text, wanted) in [
            ("H. E. S.", "Hey Cheese"),
            ("A cheese.", "Hey Cheese"),
            ("Hey jeez, what time is it?", "Hey Cheese"),
            (
                "I am not sure. Hey, keys, turn on the lights.",
                "Hey Cheese",
            ),
            ("A. Jeff.", "Hey Jeff"),
            ("Hey, Gino.", "Hey Juno"),
            ("Hey, Hank.", "Hey Henk"),
            ("A nor.", "Hey Noor"),
        ] {
            let score = score(text, wanted);
            assert!(score >= LIMIT, "{text} for {wanted}: {score}");
        }
    }

    #[test]
    fn ordinary_talk_does_not_wake() {
        for text in [
            "Can you pass me the cheese please?",
            "I left the keys on the table.",
            "We had ham and cheese sandwiches for lunch.",
            "Hey guys, dinner is ready.",
            "Hey there, how was your day?",
            "The cheese is in the fridge.",
            "He gave me a book.",
            "The police chase lasted for an hour.",
            "He is at home.",
        ] {
            let score = score(text, "Hey Cheese");
            assert!(score < LIMIT, "{text}: {score}");
        }
    }

    #[test]
    fn of_two_names_that_sound_the_same_the_one_that_is_written_wins() {
        let mut both = phrase(&["hey jeff"]);
        both.push(WakePhrase {
            assistant: AssistantId("b".into()),
            spellings: vec!["hey geoff".into()],
        });
        let heard = |text: &str| best_match(text, &both).unwrap().assistant.0;
        assert_eq!(heard("hey jeff"), "a");
        assert_eq!(heard("hey geoff"), "b");
    }
}
