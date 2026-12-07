//! Telling who is speaking.
//!
//! - [`LocalSpeakerMatcher`]: voiceprints from a CAM++ model through
//!   sherpa-onnx, matched by cosine similarity.
//! - [`voiceprint`]: the maths and the byte format of a voiceprint.

mod local;
pub mod voiceprint;

pub use local::LocalSpeakerMatcher;
