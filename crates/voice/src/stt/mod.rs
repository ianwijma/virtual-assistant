//! Speech to text, on this machine.

mod local;

pub use local::LocalSpeechToText;
pub(crate) use local::PRE_ROLL_FRAMES;
