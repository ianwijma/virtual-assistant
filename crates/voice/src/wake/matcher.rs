//! Finding a wake phrase in text.

use heem_core::ports::wake_word::WakePhrase;
use heem_protocol::ids::AssistantId;

/// The best place where a wake phrase was found in a text.
#[derive(Clone, Debug, PartialEq)]
pub struct WakeMatch {
    /// The assistant the phrase belongs to.
    pub assistant: AssistantId,
    /// The spelling that matched, as it was given.
    pub spelling: String,
    /// How close the text is to the spelling, from 0 to 1.
    pub score: f32,
    /// Which words of the text the phrase covers, counted in words.
    pub words: std::ops::Range<usize>,
}

/// Lowercase the text, drop apostrophes, turn other symbols into spaces and
/// split it into words.
pub(super) fn normalise(text: &str) -> Vec<String> {
    let cleaned: String = text
        .chars()
        .filter(|character| *character != '\'')
        .map(|character| {
            if character.is_alphanumeric() {
                character
            } else {
                ' '
            }
        })
        .collect();
    cleaned
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

/// Find the phrase that is closest to some words of the text. The first one
/// wins on a tie. Gives `None` when no spelling has words or the text is too short.
pub fn best_match(text: &str, phrases: &[WakePhrase]) -> Option<WakeMatch> {
    let words = normalise(text);
    let mut best: Option<WakeMatch> = None;
    for phrase in phrases {
        for spelling in &phrase.spellings {
            let spelling_words = normalise(spelling);
            if spelling_words.is_empty() || words.len() < spelling_words.len() {
                continue;
            }
            let wanted = spelling_words.join(" ");
            for (start, window) in words.windows(spelling_words.len()).enumerate() {
                let score = similarity(&window.join(" "), &wanted);
                if best.as_ref().is_none_or(|found| score > found.score) {
                    best = Some(WakeMatch {
                        assistant: phrase.assistant.clone(),
                        spelling: spelling.clone(),
                        score,
                        words: start..start + spelling_words.len(),
                    });
                }
            }
        }
    }
    best
}

/// Every place where a phrase is heard with a score of at least `minimum`
/// and above zero, in the order of the text. Places do not overlap: where two
/// overlap, the closer one is kept.
pub fn all_matches(text: &str, phrases: &[WakePhrase], minimum: f32) -> Vec<WakeMatch> {
    let words = normalise(text);
    // (first word, end word, match)
    let mut found: Vec<(usize, usize, WakeMatch)> = Vec::new();
    for phrase in phrases {
        for spelling in &phrase.spellings {
            let spelling_words = normalise(spelling);
            if spelling_words.is_empty() || words.len() < spelling_words.len() {
                continue;
            }
            let wanted = spelling_words.join(" ");
            for (start, window) in words.windows(spelling_words.len()).enumerate() {
                let score = similarity(&window.join(" "), &wanted);
                if score > 0.0 && score >= minimum {
                    found.push((
                        start,
                        start + spelling_words.len(),
                        WakeMatch {
                            assistant: phrase.assistant.clone(),
                            spelling: spelling.clone(),
                            score,
                            words: start..start + spelling_words.len(),
                        },
                    ));
                }
            }
        }
    }
    found.sort_by(|a, b| b.2.score.total_cmp(&a.2.score).then(a.0.cmp(&b.0)));
    let mut kept: Vec<(usize, usize, WakeMatch)> = Vec::new();
    for candidate in found {
        if kept
            .iter()
            .all(|other| candidate.1 <= other.0 || other.1 <= candidate.0)
        {
            kept.push(candidate);
        }
    }
    kept.sort_by_key(|entry| entry.0);
    kept.into_iter().map(|entry| entry.2).collect()
}

/// 1 for equal texts, falling to 0 as they differ.
pub(super) fn similarity(heard: &str, wanted: &str) -> f32 {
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

    fn phrase(spellings: &[&str]) -> Vec<WakePhrase> {
        vec![WakePhrase {
            assistant: AssistantId("a".into()),
            spellings: spellings.iter().map(|text| text.to_string()).collect(),
        }]
    }

    #[test]
    fn an_exact_phrase_in_a_longer_sentence_scores_one() {
        let found = best_match("Hey, Jeff! What time is it?", &phrase(&["hey jeff"])).unwrap();
        assert_eq!(found.score, 1.0);
        assert_eq!(found.spelling, "hey jeff");
    }

    #[test]
    fn a_near_miss_scores_high_but_not_one() {
        let found = best_match("hey jef what time is it", &phrase(&["hey jeff"])).unwrap();
        assert!(found.score > 0.8 && found.score < 1.0, "{}", found.score);
    }

    #[test]
    fn unrelated_text_scores_low() {
        let found = best_match("what time is it", &phrase(&["hey jeff"])).unwrap();
        assert!(found.score < 0.5, "{}", found.score);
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
}
