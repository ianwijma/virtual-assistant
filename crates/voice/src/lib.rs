//! Voice input and output. Native only.
//!
//! - [`audio`]: WAV files, resampling, frames, and the microphone and speaker
//!   (the last behind the `device-sound` feature).
//! - [`vad`]: finding speech and the pauses in it.
//! - [`stt`]: speech to text.
//! - [`tts`]: text to speech.

pub mod audio;
mod cancel;
pub mod stt;
#[cfg(test)]
mod test_support;
pub mod tts;
pub mod vad;
