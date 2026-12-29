//! What a voice can do besides saying the words: laugh, whisper or sound excited.

/// A sound the voice makes, or a way it says the words after the tag.
///
/// These are the ones ElevenLabs names for a voice (decision 2490). Its sound effects,
/// accents and singing are left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceExpression {
    /// A laugh. Also a tag of the figure: the two laugh together (decision 2491).
    Laugh,
    /// A giggle.
    Giggle,
    /// A chuckle.
    Chuckle,
    /// A snort.
    Snort,
    /// A wheezing laugh.
    Wheeze,
    /// A sigh.
    Sigh,
    /// A deep breath in.
    BreatheIn,
    /// A sharp breath out.
    BreatheOut,
    /// Clearing the throat.
    ClearThroat,
    /// Whispered words.
    Whisper,
    /// Sarcastic words.
    Sarcastic,
    /// Curious words.
    Curious,
    /// Excited words.
    Excited,
    /// Words said while crying.
    Crying,
    /// Mischievous words.
    Mischievous,
    /// Happy words.
    Happy,
    /// Sad words.
    Sad,
    /// Angry words.
    Angry,
    /// Annoyed words.
    Annoyed,
    /// Appalled words.
    Appalled,
    /// Thoughtful words.
    Thoughtful,
    /// Surprised words.
    Surprised,
}

use VoiceExpression::{
    Angry, Annoyed, Appalled, BreatheIn, BreatheOut, Chuckle, ClearThroat, Crying, Curious,
    Excited, Giggle, Happy, Laugh, Mischievous, Sad, Sarcastic, Sigh, Snort, Surprised, Thoughtful,
    Wheeze, Whisper,
};

/// The sounds, with the name of the tag of each.
const SOUNDS: [(&str, VoiceExpression); 9] = [
    ("laugh", Laugh),
    ("giggle", Giggle),
    ("chuckle", Chuckle),
    ("snort", Snort),
    ("wheeze", Wheeze),
    ("sigh", Sigh),
    ("breathe-in", BreatheIn),
    ("breathe-out", BreatheOut),
    ("clear-throat", ClearThroat),
];

/// The ways of saying the words, with the name of the tag of each.
const WAYS_OF_SAYING: [(&str, VoiceExpression); 13] = [
    ("whisper", Whisper),
    ("sarcastic", Sarcastic),
    ("curious", Curious),
    ("excited", Excited),
    ("crying", Crying),
    ("mischievous", Mischievous),
    ("happy", Happy),
    ("sad", Sad),
    ("angry", Angry),
    ("annoyed", Annoyed),
    ("appalled", Appalled),
    ("thoughtful", Thoughtful),
    ("surprised", Surprised),
];

impl VoiceExpression {
    /// The expression of a tag, by the tag's name.
    #[must_use]
    pub fn of_tag(name: &str) -> Option<Self> {
        SOUNDS
            .iter()
            .chain(&WAYS_OF_SAYING)
            .find(|(tag_name, _)| *tag_name == name)
            .map(|(_, expression)| *expression)
    }

    /// It is a way of saying the words, which holds until the sentence ends. A sound is over
    /// once it is made.
    #[must_use]
    pub fn holds_for_the_sentence(self) -> bool {
        WAYS_OF_SAYING.iter().any(|(_, way)| *way == self)
    }
}

/// What the model is told of these tags.
pub(super) fn prompt_lines() -> String {
    let tags = |list: &[(&str, VoiceExpression)]| {
        let names: Vec<String> = list.iter().map(|(name, _)| format!("[[{name}]]")).collect();
        names.join(" ")
    };
    format!(
        "\nYour voice can also make a sound, or say a sentence in another way. Put the tag\n\
         right before the words it belongs to; after the last words it does nothing. Most\n\
         sentences need none. Use one where a person would really do it, and never two in\n\
         a row.\n\
         A sound: {}\n\
         How the rest of the sentence is said: {}\n",
        tags(&SOUNDS),
        tags(&WAYS_OF_SAYING),
    )
}
