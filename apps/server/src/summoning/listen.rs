//! Thin glue to the ports.

use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_protocol::audio::AudioFrame;

/// Who spoke. A matcher error counts as unrecognised: not matched with
/// certainty is unrecognised.
pub async fn identify_speaker(
    matcher: &dyn SpeakerMatcher,
    utterance: &[AudioFrame],
    enrolled: &[Voiceprint],
    strictness: f32,
) -> SpeakerMatch {
    matcher
        .identify(utterance, enrolled, strictness)
        .await
        .unwrap_or(SpeakerMatch::Unrecognised)
}
