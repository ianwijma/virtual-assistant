//! The wake word. A detector part of the server, or the device, fills it in.

use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::AssistantId;

use super::{PortError, SendOutsideWasm, Stream, SyncOutsideWasm};

/// The words that wake one assistant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WakePhrase {
    /// The assistant.
    pub assistant: AssistantId,
    /// The ways to spell the wake word.
    pub spellings: Vec<String>,
}

/// A wake word that was heard.
#[derive(Clone, Debug, PartialEq)]
pub struct WakeDetection {
    /// The assistant that was called.
    pub assistant: AssistantId,
    /// The phrase that was heard.
    pub phrase: String,
    /// How well it was heard, from 0 to 1.
    pub score: f32,
    /// The sample where the wake word was heard.
    pub at_sample: u64,
}

/// A wake word detector.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait WakeWord: SendOutsideWasm + SyncOutsideWasm {
    /// Watch audio for the phrases. Gives a detection when one is heard above `sensitivity`, at most once per assistant per turn of speech.
    async fn watch(
        &self,
        phrases: Vec<WakePhrase>,
        sensitivity: f32,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, WakeDetection>, PortError>;
}
