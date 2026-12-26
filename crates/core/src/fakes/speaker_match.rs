use std::sync::Mutex;

use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::PersonId;

use crate::ports::PortError;
use crate::ports::speaker_match::{SpeakerMatch, SpeakerMatcher, Voiceprint};

/// A [`SpeakerMatcher`] that gives a set answer.
pub struct FakeSpeakerMatcher {
    /// `None` answers the first person who is enrolled.
    answer: Mutex<Option<SpeakerMatch>>,
}

impl FakeSpeakerMatcher {
    /// A matcher that always answers `answer`.
    pub fn new(answer: SpeakerMatch) -> Self {
        Self {
            answer: Mutex::new(Some(answer)),
        }
    }

    /// A matcher that takes every voice as that of the first person enrolled, and
    /// recognises nobody while no one is.
    pub fn of_first_enrolled() -> Self {
        Self {
            answer: Mutex::new(None),
        }
    }

    /// Change the answer.
    pub fn set(&self, answer: SpeakerMatch) {
        *self.answer.lock().unwrap() = Some(answer);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl SpeakerMatcher for FakeSpeakerMatcher {
    async fn enrol(
        &self,
        person: &PersonId,
        _recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        Ok(Voiceprint {
            person: person.clone(),
            data: person.0.clone().into_bytes(),
        })
    }

    async fn identify(
        &self,
        _utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        _strictness: f32,
    ) -> Result<SpeakerMatch, PortError> {
        let answer = self.answer.lock().unwrap().clone();
        Ok(answer.unwrap_or_else(|| {
            enrolled
                .first()
                .map_or(SpeakerMatch::Unrecognised, |voiceprint| {
                    SpeakerMatch::Person(voiceprint.person.clone())
                })
        }))
    }
}
