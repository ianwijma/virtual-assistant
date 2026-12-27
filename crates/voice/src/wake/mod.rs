//! The wake word, found in the text of a small, fast speech-to-text model.
//!
//! There is no wake word model for now. A keyword detector can replace
//! [`TranscriptWakeWord`] later, behind the same `WakeWord` port.

mod matcher;
mod sensitivity;
mod sounds;
mod transcript;

pub use matcher::{WakeMatch, all_matches, best_match};
pub use sensitivity::{DEFAULT_WAKE_SENSITIVITY, WakeSensitivity};
pub use transcript::TranscriptWakeWord;
