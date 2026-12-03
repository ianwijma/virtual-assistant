//! Text to speech, on this machine.

pub mod espeak;
mod piper;
mod voice_file;

pub use piper::{LocalTextToSpeech, PiperVoice, SpokenClause};
pub use voice_file::expose_inner_output;
