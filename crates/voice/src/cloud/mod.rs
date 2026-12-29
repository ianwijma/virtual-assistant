//! Speech to text and text to speech by cloud providers.
//!
//! - [`DeepgramSpeechToText`]: Deepgram's live websocket.
//! - [`ElevenLabsWriter`] and [`DeepgramWriter`]: the text of a request.
//! - [`ElevenLabsTextToSpeech`]: ElevenLabs' streaming endpoint with timestamps.
//! - [`CartesiaTextToSpeech`]: Cartesia's websocket with word timestamps.
//! - [`elevenlabs_voices`] and [`cartesia_voices`]: the voices a key gives.
//!
//! They speak at 24 kHz and listen at 16 kHz, in mono 16-bit sound, so nothing
//! is resampled. They need a tokio runtime. A failure before the sound starts is an
//! `Err`; a failure on the way ends the output stream. No error message holds
//! the API key.

mod cartesia;
mod deepgram;
mod elevenlabs;
mod frames;
mod voices;
mod websocket;
mod writers;

use std::future::Future;
use std::sync::Arc;

use futures::stream;
use heem_core::ports::PortError;

use crate::cancel::OutputDropped;

pub use cartesia::CartesiaTextToSpeech;
pub use deepgram::DeepgramSpeechToText;
pub use elevenlabs::{
    DEFAULT_ELEVENLABS_MODEL, ELEVENLABS_MODELS, ElevenLabsTextToSpeech, elevenlabs_model_expresses,
};
pub use voices::{CloudVoice, cartesia_voices, elevenlabs_voices};
pub use writers::{DeepgramWriter, ElevenLabsWriter};

/// Told why a voice stopped on the way, which its stream of sound cannot say. The reason
/// never holds the key.
pub type FailureReport = Arc<dyn Fn(PortError) + Send + Sync>;

/// The error for a refused or failed request, by its HTTP status.
fn status_error(provider: &str, status: u16) -> PortError {
    let message = format!("{provider} answered with status {status}");
    if status == 401 || status == 403 {
        PortError::refused(message)
    } else {
        PortError::unavailable(message)
    }
}

/// The tokio runtime the work runs on, or the error to give when there is none.
fn runtime() -> Result<tokio::runtime::Handle, PortError> {
    tokio::runtime::Handle::try_current()
        .map_err(|_| PortError::unavailable("cloud speech needs a tokio runtime"))
}

/// The result of `future`, or `None` when the output stream is dropped first.
async fn until_dropped<F: Future>(dropped: &mut OutputDropped, future: F) -> Option<F::Output> {
    let mut once = Box::pin(stream::once(future));
    dropped.next_of(&mut once).await
}
