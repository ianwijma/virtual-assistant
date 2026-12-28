//! Speech to text, on this machine.

mod local;
mod parakeet;

pub use local::LocalSpeechToText;
pub(crate) use local::PRE_ROLL_FRAMES;
pub use parakeet::ParakeetWriter;
