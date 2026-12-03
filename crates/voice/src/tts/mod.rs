//! Text to speech, on this machine.

pub mod espeak;
mod kokoro;
mod piper;
pub mod timings;
mod voice_file;

pub use kokoro::KokoroVoice;
pub use piper::{LocalTextToSpeech, PiperVoice, SpokenClause};
pub use timings::tag_time_ms;
pub use voice_file::expose_inner_output;
