//! The wake word, found in the text of a small, fast speech-to-text model.
//!
//! There is no wake word model for now. A keyword detector can replace
//! [`TranscriptWakeWord`] later, behind the same `WakeWord` port.

mod false_wakes;
mod matcher;
mod sensitivity;
mod transcript;

pub use false_wakes::{FalseWake, FalseWakeCause, FalseWakeLog};
pub use matcher::{WakeMatch, all_matches, best_match};
pub use sensitivity::WakeSensitivity;
pub use transcript::TranscriptWakeWord;
