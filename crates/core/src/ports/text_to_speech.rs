//! Text to speech. A provider part of the server (the `voice` crate) fills it in.

use heem_protocol::admin::ElevenLabsVoice;
use heem_protocol::audio::AudioFrame;

use super::{PortError, SendOutsideWasm, Stream, SyncOutsideWasm};
use crate::character::VoiceExpression;

/// A piece of the answer to speak.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clause {
    /// The clause's number.
    pub id: u32,
    /// The text.
    pub text: String,
    /// Where the voice laughs, whispers and so on, in the order of the text. A voice that
    /// cannot do it leaves it out.
    pub expressions: Vec<PlacedExpression>,
}

/// An expression of the voice at a place in a clause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedExpression {
    /// Where it stands in the clause's text, in bytes. 0 is before the words.
    pub place: usize,
    /// What the voice does.
    pub expression: VoiceExpression,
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
    /// When the voice laughs, whispers and so on, where it says so. Counted as the words are.
    pub expressions: Vec<ExpressionTime>,
    /// Where the times came from.
    pub source: TimingSource,
}

/// The moment an expression of the voice starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpressionTime {
    /// What the voice does, and where in the text.
    pub placed: PlacedExpression,
    /// When it starts in the clause's audio, in milliseconds.
    pub start_ms: u32,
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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Voice {
    /// The voice's id.
    pub id: String,
    /// The language.
    pub language: String,
    /// How it is to speak when it is a voice of ElevenLabs. `None`: as it does by itself.
    pub elevenlabs: Option<ElevenLabsSettings>,
}

/// How a voice of ElevenLabs is to speak.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElevenLabsSettings {
    /// The model, for example `eleven_v4_turbo`.
    pub model_name: String,
    /// How steady the voice is, from 0 (lively) to 100 (always the same). `None`: not set.
    pub stability_percent: Option<u8>,
    /// How close it stays to the original voice, from 0 to 100. `None`: not set.
    pub similarity_percent: Option<u8>,
}

impl From<ElevenLabsVoice> for ElevenLabsSettings {
    fn from(voice: ElevenLabsVoice) -> Self {
        Self {
            model_name: voice.model_name,
            stability_percent: voice.stability_percent,
            similarity_percent: voice.similarity_percent,
        }
    }
}

impl From<ElevenLabsSettings> for ElevenLabsVoice {
    fn from(settings: ElevenLabsSettings) -> Self {
        Self {
            model_name: settings.model_name,
            stability_percent: settings.stability_percent,
            similarity_percent: settings.similarity_percent,
        }
    }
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
