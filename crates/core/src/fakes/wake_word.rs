use futures::StreamExt;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};

use crate::ports::wake_word::{WakeDetection, WakePhrase, WakeWord};
use crate::ports::{PortError, Stream, boxed};

/// A [`WakeWord`] that fires once, at a scripted frame, for the first phrase.
pub struct FakeWakeWord {
    at_frame: usize,
    score: f32,
}

impl FakeWakeWord {
    /// Fires at frame number `at_frame` (counting from 0) with this score.
    /// It stays silent when the score is below the sensitivity.
    pub fn new(at_frame: usize, score: f32) -> Self {
        Self { at_frame, score }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl WakeWord for FakeWakeWord {
    async fn watch(
        &self,
        phrases: Vec<WakePhrase>,
        sensitivity: f32,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, WakeDetection>, PortError> {
        let (at_frame, score) = (self.at_frame, self.score);
        let detection = phrases.first().and_then(|phrase| {
            Some(WakeDetection {
                assistant: phrase.assistant.clone(),
                phrase: phrase.spellings.first()?.clone(),
                score,
                at_sample: (at_frame * FRAME_SAMPLES) as u64,
            })
        });
        let events = audio.enumerate().filter_map(move |(index, _)| {
            let hit = if index == at_frame && score >= sensitivity {
                detection.clone()
            } else {
                None
            };
            std::future::ready(hit)
        });
        Ok(boxed(events))
    }
}
