//! Voice input and output. Native only.
//!
//! - [`audio`]: WAV files, resampling, frames, and the microphone and speaker
//!   (the last behind the `device-sound` feature).
//! - [`vad`]: finding speech and the pauses in it.
//! - [`stt`]: speech to text.

pub mod audio;
pub mod stt;
pub mod vad;
