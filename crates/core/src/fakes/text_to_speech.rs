use futures::StreamExt;
use heem_protocol::audio::{AudioFrame, FRAME_MS};

use crate::ports::text_to_speech::{
    Clause, ClauseTimings, SpeechChunk, TextToSpeech, TimingSource, Voice, WordTime,
};
use crate::ports::{PortError, Stream, boxed};

/// A [`TextToSpeech`] that gives one silent frame per word, marked with the clause id,
/// and the word times that go with those frames.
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
        Ok(boxed(clauses.map(|clause| {
            let words: Vec<WordTime> = clause
                .text
                .split_whitespace()
                .zip((0..).step_by(FRAME_MS as usize))
                .map(|(word, start_ms)| {
                    let text_start = word.as_ptr() as usize - clause.text.as_ptr() as usize;
                    WordTime {
                        text_start,
                        text_end: text_start + word.len(),
                        start_ms,
                    }
                })
                .collect();
            SpeechChunk {
                clause: clause.id,
                frames: vec![AudioFrame::speech_silence(); words.len()],
                last: true,
                restarts: false,
                timings: Some(ClauseTimings {
                    words,
                    expressions: Vec::new(),
                    source: TimingSource::Voice,
                }),
            }
        })))
    }
}
