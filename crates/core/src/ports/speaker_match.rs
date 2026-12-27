//! Telling who is speaking. A part of the server (the `voice` crate) fills it in.

use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::PersonId;

use super::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// The voice of one person, as the matcher keeps it. Callers do not read the data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voiceprint {
    /// Whose voice it is.
    pub person: PersonId,
    /// The matcher's own data.
    pub data: Vec<u8>,
}

/// Who spoke.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeakerMatch {
    /// A known person.
    Person(PersonId),
    /// Nobody known, or not sure.
    Unrecognised,
}

/// Who spoke, and how sure that is.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoredMatch {
    /// Who spoke.
    pub matched: SpeakerMatch,
    /// How alike each voiceprint is, the closest first, to compare with the strictness. Empty
    /// when there was nothing to compare with.
    pub scores: Vec<(PersonId, f32)>,
}

impl ScoredMatch {
    /// How alike the closest voiceprint is.
    pub fn closest_score(&self) -> Option<f32> {
        self.scores.first().map(|(_, score)| *score)
    }

    /// How alike the voiceprint of this person is.
    pub fn score_of(&self, person: &PersonId) -> Option<f32> {
        let mut scores = self.scores.iter();
        scores.find(|(of, _)| of == person).map(|(_, score)| *score)
    }
}

/// A speaker matcher.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait SpeakerMatcher: SendOutsideWasm + SyncOutsideWasm {
    /// Make a voiceprint from enrolment recordings.
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError>;
    /// Match one utterance against the voiceprints.
    async fn identify(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        strictness: f32,
    ) -> Result<SpeakerMatch, PortError>;
    /// Whether this matcher made the voiceprint and can compare with it. One it did not make is
    /// made again from the recordings.
    fn can_compare(&self, _voiceprint: &Voiceprint) -> bool {
        false
    }
    /// The same as `identify`, and how alike the voiceprints are. A matcher that keeps no
    /// scores gives none.
    async fn identify_with_score(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        strictness: f32,
    ) -> Result<ScoredMatch, PortError> {
        let matched = self.identify(utterance, enrolled, strictness).await?;
        Ok(ScoredMatch {
            matched,
            scores: Vec::new(),
        })
    }
}
