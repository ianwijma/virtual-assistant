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
    /// The clause is spoken again from its start with this chunk, as another
    /// voice took over. Its earlier sound still counts in the word times.
    pub restarts: bool,
    /// Word times for the whole clause. Only the last chunk of a clause has
    /// them; other chunks carry `None`.
    pub timings: Option<ClauseTimings>,
}

/// When each word of a clause is spoken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClauseTimings {
    /// The words of the clause, in order. Word places are counted in bytes
    /// of the clause text, and starts in milliseconds from the start of the
    /// clause's audio.
    pub words: Vec<WordTime>,
    /// Where the times came from.
    pub source: TimingSource,
}

/// The moment one word starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordTime {
    /// Where the word starts in the clause's text, in bytes.
    pub text_start: usize,
    /// Where the word ends in the clause's text, in bytes.
    pub text_end: usize,
    /// When the word starts in the clause's audio, in milliseconds.
    pub start_ms: u32,
}

/// Where a clause's word times come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingSource {
    /// The voice's own durations, or a cloud voice's times.
    Voice,
    /// A guess from the clause's audio length and the word's place in the text.
    Estimate,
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
