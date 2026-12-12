//! When a tag event fires, on the device's clock.

use heem_protocol::character::TagMoment;

/// The sample, counted from the start of the answer, at which the tag fires.
///
/// `None` for a tag after the answer (it fires when playback ends) and for a tag at a text
/// offset (it fires when the page has shown that much of the text).
#[must_use]
pub fn fire_at_sample(moment: &TagMoment, sample_rate: u32) -> Option<u64> {
    match moment {
        TagMoment::InClause {
            clause_start_sample,
            at_ms,
            ..
        } => Some(clause_start_sample + u64::from(*at_ms) * u64::from(sample_rate) / 1000),
        TagMoment::AfterAnswer | TagMoment::AtTextOffset { .. } => None,
    }
}
