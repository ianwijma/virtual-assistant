//! Text to speech. A provider part of the server (the `voice` crate) fills it in.

use heem_protocol::audio::AudioFrame;

use super::{PortError, SendOutsideWasm, Stream, SyncOutsideWasm};

/// A piece of the answer to speak.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    /// The clause's number.
    pub id: u32,
    /// The text.
    pub text: String,
}

/// Speech audio that belongs to one clause.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeechChunk {
    /// The clause this audio belongs to.
    pub clause: u32,
    /// The audio.
    pub frames: Vec<AudioFrame>,
    /// This is the last chunk of the clause.
    pub last: bool,
}

/// A voice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    /// The voice's id.
    pub id: String,
    /// The language.
    pub language: String,
}

/// A speech maker.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait TextToSpeech: SendOutsideWasm + SyncOutsideWasm {
    /// Speak clauses as they arrive. Dropping the result stops at once.
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError>;
}
