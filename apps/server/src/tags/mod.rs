//! Reply tags on the voice loop: cut out of the speech, timed against the audio, and sent
//! to the device.
//!
//! The voice loop itself is not changed. `attach` wraps the assistant, the voice and the
//! sink it is given, and one ledger per session links the three.

mod assistant;
mod ledger;
mod pause;
mod sink;
mod speech;

#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex};

use heem_core::character::TagOffer;

use crate::voice::{VoiceParts, VoiceSink};

pub use assistant::TaggedAssistant;
pub use ledger::AnswerTags;
pub use sink::TagSink;
pub use speech::TaggedSpeech;

/// Who answers, named in the log of a tag that was removed.
#[derive(Clone, Debug)]
pub struct TagLogContext {
    /// The assistant's name or id.
    pub assistant: String,
    /// The figure's id, when the device shows one.
    pub figure: Option<String>,
    /// The model that writes the reply.
    pub model: String,
}

/// Wrap the assistant and the voice of a session, and give back the sink to start it with.
///
/// The tags of the reply are checked against `offer`, left out of the speech and the text,
/// and sent to the device as `character.tag` messages. A tag that is removed is logged with
/// `context`.
pub fn attach(
    parts: VoiceParts,
    sink: Arc<dyn VoiceSink>,
    offer: TagOffer,
    context: TagLogContext,
) -> (VoiceParts, Arc<dyn VoiceSink>) {
    let ledger = Arc::new(Mutex::new(AnswerTags::default()));
    let offer = Arc::new(offer);
    let tag_sink = Arc::new(TagSink::new(sink));
    let assistant = Arc::new(TaggedAssistant::new(
        parts.assistant.clone(),
        ledger.clone(),
        offer,
        tag_sink.clone(),
        context,
    ));
    let tts = Arc::new(TaggedSpeech::new(
        parts.tts.clone(),
        ledger,
        tag_sink.clone(),
    ));
    (
        VoiceParts {
            assistant,
            tts,
            ..parts
        },
        tag_sink,
    )
}
