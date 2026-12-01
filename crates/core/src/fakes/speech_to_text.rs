use futures::StreamExt;
use heem_protocol::audio::AudioFrame;

use crate::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use crate::ports::{PortError, Stream, boxed};

/// A [`SpeechToText`] that, once the audio ends, reports one scripted turn.
///
/// With no audio it reports nothing. Otherwise it reports speech started, an
/// early end of turn and the end of turn, each with the set text.
pub struct FakeSpeechToText {
    text: String,
}

impl FakeSpeechToText {
    /// A recogniser that hears this text.
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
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
        let events = futures::stream::once(async move {
            if audio.count().await == 0 {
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
