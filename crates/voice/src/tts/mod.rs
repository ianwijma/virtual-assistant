//! Text to speech, on this machine.

pub mod espeak;
mod piper;
pub mod timings;
mod voice_file;

pub use piper::{LocalTextToSpeech, PiperVoice, SpokenClause};
pub use timings::{ClauseTimings, TimingSource, WordTime, tag_time_ms};
pub use voice_file::expose_inner_output;
