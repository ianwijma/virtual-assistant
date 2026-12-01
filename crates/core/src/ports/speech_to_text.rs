//! Speech to text. A provider part of the server (the `voice` crate) fills it in.

use heem_protocol::audio::AudioFrame;

use super::{PortError, SendOutsideWasm, Stream, SyncOutsideWasm};

/// How to listen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SttSettings {
    /// The language.
    pub language: String,
    /// Pause in milliseconds after which an early end of turn is reported.
    pub early_end_ms: u32,
    /// Pause in milliseconds after which the turn has ended.
    pub end_ms: u32,
}

/// What the recogniser reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SttEvent {
    /// Someone started to speak.
    SpeechStarted,
    /// The text so far. Never shown.
    Interim {
        /// The text.
        text: String,
    },
    /// A short pause. The turn may be over.
    EarlyEndOfTurn {
        /// The text so far.
        text: String,
    },
    /// The person went on speaking.
    TurnResumed,
    /// The turn is over.
    EndOfTurn {
        /// The text of the whole turn.
        text: String,
    },
}

/// A speech recogniser.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait SpeechToText: SendOutsideWasm + SyncOutsideWasm {
    /// Transcribe a stream of frames. Dropping the result stops it at once.
    async fn transcribe(
        &self,
        settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError>;
}
