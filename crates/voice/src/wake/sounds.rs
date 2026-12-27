//! How alike two texts sound. A small speech model writes a name it does not know as words
//! that sound like it: "hey cheese" becomes "a cheese", "hey jeez" or "h. e. s.".

use std::collections::HashMap;

use crate::tts::espeak::phonemize;

/// The voice whose pronunciation is compared. Both texts are read by the same one, so it
/// matters little that a name is Dutch.
const PRONUNCIATION: &str = "en-us";

/// The sounds of a word, one letter each.
type Sounds = Vec<char>;

/// Looks up the sounds of words, each word once.
#[derive(Default)]
pub(super) struct SoundsOfWords {
    known: HashMap<String, Sounds>,
}

impl SoundsOfWords {
    /// The sounds of a word. Empty when they cannot be told.
    pub(super) fn of(&mut self, word: &str) -> &[char] {
        self.known.entry(word.to_string()).or_insert_with(|| {
            phonemize(word, PRONUNCIATION)
                .map(|phonemes| simplify(&phonemes))
                .unwrap_or_default()
        })
    }
}

/// Phonemes as one letter for each sound. Stress and length go, near vowels are one, and of
/// two vowels in a row only the first counts: "hey" is `h e`.
fn simplify(phonemes: &str) -> Sounds {
    let joined = phonemes.replace("tʃ", "C").replace("dʒ", "J");
    let mut sounds = Sounds::new();
    for phoneme in joined.chars() {
        let sound = match phoneme {
            'i' | 'ɪ' | 'ᵻ' => 'i',
            'e' | 'ɛ' => 'e',
            'æ' | 'a' | 'ɐ' | 'ɑ' | 'ʌ' | 'ə' | 'ɚ' | 'ɜ' => 'a',
            'ɔ' | 'o' => 'o',
            'ʊ' | 'u' => 'u',
            'ɡ' => 'g',
            'ɹ' => 'r',
            'ɾ' => 't',
            'ʲ' | 'ʰ' => continue,
            other if other.is_alphabetic() && !is_mark(other) => other,
            _ => continue,
        };
        if is_vowel(sound) && sounds.last().is_some_and(|before| is_vowel(*before)) {
            continue;
        }
        sounds.push(sound);
    }
    sounds
}

/// Stress and length marks, which count as letters in Unicode.
fn is_mark(character: char) -> bool {
    matches!(character, 'ˈ' | 'ˌ' | 'ː' | 'ˑ')
}

fn is_vowel(sound: char) -> bool {
    matches!(sound, 'i' | 'e' | 'a' | 'o' | 'u')
}

/// How much it costs to take a sound away. A soft "h" is easily missed.
fn cost_of_missing(sound: char) -> f32 {
    match sound {
        'h' | 'j' => 0.3,
        vowel if is_vowel(vowel) => 0.5,
        _ => 0.8,
    }
}

/// How much it costs to hear one sound as another: little for sounds made alike.
fn cost_of_mixing(one: char, other: char) -> f32 {
    if one == other {
        return 0.0;
    }
    match (one.min(other), one.max(other)) {
        ('s', 'z') | ('C', 'J') | ('f', 'v') | ('ʃ', 'ʒ') => 0.2,
        ('g', 'k') | ('d', 't') | ('b', 'p') | ('C', 'ʃ') | ('J', 'ʒ') | ('n', 'ŋ') => 0.3,
        ('J', 'ʃ') | ('m', 'n') | ('f', 'θ') | ('d', 'ð') | ('v', 'w') => 0.4,
        ('C', 't') | ('J', 'd') | ('J', 'j') | ('s', 'ʃ') | ('s', 'θ') => 0.5,
        ('C', 's') | ('C', 'k') | ('z', 'ʃ') => 0.6,
        ('e', 'i') | ('a', 'o') | ('o', 'u') => 0.3,
        ('a', 'e') => 0.4,
        ('a', 'i') | ('a', 'u') => 0.5,
        ('i', 'u') | ('e', 'o') => 0.6,
        ('e', 'u') | ('i', 'o') => 0.7,
        _ => 1.0,
    }
}

/// How alike the sounds are, from 1 for the same to 0.
pub(super) fn likeness(heard: &[char], wanted: &[char]) -> f32 {
    if wanted.is_empty() {
        return 0.0;
    }
    let mut previous = vec![0.0_f32];
    for sound in wanted {
        previous.push(previous[previous.len() - 1] + cost_of_missing(*sound));
    }
    for heard_sound in heard {
        let mut current = vec![previous[0] + cost_of_missing(*heard_sound)];
        for (index, wanted_sound) in wanted.iter().enumerate() {
            let mixed = previous[index] + cost_of_mixing(*heard_sound, *wanted_sound);
            let extra = previous[index + 1] + cost_of_missing(*heard_sound);
            let missed = current[index] + cost_of_missing(*wanted_sound);
            current.push(mixed.min(extra).min(missed));
        }
        previous = current;
    }
    (1.0 - previous[wanted.len()] / wanted.len() as f32).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alike(heard: &str, wanted: &str) -> f32 {
        let mut sounds = SoundsOfWords::default();
        let mut of = |text: &str| -> Sounds {
            text.split(' ')
                .flat_map(|word| sounds.of(word).to_vec())
                .collect()
        };
        let (heard, wanted) = (of(heard), of(wanted));
        likeness(&heard, &wanted)
    }

    #[test]
    fn words_that_sound_alike_score_high_and_others_low() {
        assert_eq!(alike("hey cheese", "hey cheese"), 1.0);
        for heard in ["a cheese", "hey jeez", "h e s", "hey keys"] {
            let score = alike(heard, "hey cheese");
            assert!(score >= 0.8, "{heard}: {score}");
        }
        for heard in ["hey there", "hey guys", "the kitchen", "hey henk"] {
            let score = alike(heard, "hey cheese");
            assert!(score < 0.75, "{heard}: {score}");
        }
    }
}
