use futures::StreamExt;
use heem_protocol::audio::AudioFrame;

use crate::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use crate::ports::{PortError, Stream, boxed};

/// A [`SpeechToText`] that reports one scripted turn after a set number of frames.
///
/// It reports speech started, an early end of turn and the end of turn, each with
/// the set text. It does this once it has seen the set number of frames, while the
/// audio is still open. If the audio ends earlier with at least one frame, it
/// reports then. With no audio it reports nothing.
pub struct FakeSpeechToText {
    text: String,
    after_frames: usize,
}

impl FakeSpeechToText {
    /// A recogniser that hears this text after this many input frames.
    /// It always waits for at least one frame.
    pub fn new(text: impl Into<String>, after_frames: usize) -> Self {
        Self {
            text: text.into(),
            after_frames: after_frames.max(1),
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl SpeechToText for FakeSpeechToText {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let text = self.text.clone();
        let after_frames = self.after_frames;
        let events = futures::stream::once(async move {
            let mut audio = audio;
            let mut seen = 0;
            while seen < after_frames {
                if audio.next().await.is_none() {
                    break;
                }
                seen += 1;
            }
            if seen == 0 {
                return Vec::new();
            }
            vec![
                SttEvent::SpeechStarted,
                SttEvent::EarlyEndOfTurn { text: text.clone() },
                SttEvent::EndOfTurn { text },
            ]
        })
        .flat_map(futures::stream::iter);
        Ok(boxed(events))
    }
}
