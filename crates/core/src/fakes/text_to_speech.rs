use futures::StreamExt;
use heem_protocol::audio::AudioFrame;

use crate::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use crate::ports::{PortError, Stream, boxed};

/// A [`TextToSpeech`] that gives one silent frame per word, marked with the clause id.
#[derive(Default)]
pub struct FakeTextToSpeech;

impl FakeTextToSpeech {
    /// A new speech maker.
    pub fn new() -> Self {
        Self
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl TextToSpeech for FakeTextToSpeech {
    async fn speak(
        &self,
        _voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        Ok(boxed(clauses.map(|clause| SpeechChunk {
            clause: clause.id,
            frames: vec![AudioFrame::silence(); clause.text.split_whitespace().count()],
            last: true,
        })))
    }
}
