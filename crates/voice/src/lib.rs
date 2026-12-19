//! Voice input and output. Native only.
//!
//! - [`audio`]: WAV files, resampling, frames, and the microphone and speaker
//!   (the last behind the `device-sound` feature).
//! - [`catalogue`]: the models Heem downloads, with licence and checksum.
//! - [`cloud`]: speech to text and text to speech by cloud providers.
//! - [`echo`]: removes the device's own voice from the microphone.
//! - [`vad`]: finding speech and the pauses in it.
//! - [`stream`]: the conversation loop, from microphone frames to speech frames.
//! - [`speaker`]: telling who is speaking.
//! - [`stt`]: speech to text.
//! - [`tts`]: text to speech.
//! - [`wake`]: the wake word, found in a transcript.

pub mod audio;
mod cancel;
pub mod catalogue;
pub mod cloud;
pub mod echo;
pub mod speaker;
pub mod stream;
pub mod stt;
#[cfg(test)]
mod test_support;
pub mod tts;
pub mod vad;
pub mod wake;
