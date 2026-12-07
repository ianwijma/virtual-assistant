//! Where a person's voice recordings and voiceprint are kept.
//!
//! The database comes with another package. Until then this is a trait with an
//! in-memory implementation.

use std::collections::BTreeMap;
use std::sync::Mutex;

use heem_core::ports::speaker_match::Voiceprint;
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::PersonId;

/// What a recording is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordingKind {
    /// The person saying one wake word. Holds the wake word as typed.
    WakeWord(String),
    /// The person reading one enrolment sentence. Holds the sentence index.
    Sentence(u32),
}

/// One recording made while enrolling.
#[derive(Clone, Debug, PartialEq)]
pub struct EnrolmentRecording {
    /// What was said.
    pub kind: RecordingKind,
    /// The audio.
    pub audio: Vec<AudioFrame>,
}

/// Storage for voice recordings and voiceprints.
pub trait VoiceStore: Send + Sync {
    /// Start an enrolment attempt for a person, before the voiceprint is
    /// made. Gives the attempt a new version; a later attempt or a delete
    /// makes it stale.
    fn begin_enrolment(&self, person: &PersonId) -> u64;
    /// Keep the recordings and the voiceprint of a person together, replacing
    /// any earlier ones, in one step, but only while `attempt` is still the
    /// person's current attempt. Returns whether they were kept.
    fn save_enrolment(
        &self,
        person: &PersonId,
        attempt: u64,
        recordings: Vec<EnrolmentRecording>,
        voiceprint: Voiceprint,
    ) -> bool;
    /// The kept recordings of a person. Empty when there are none.
    fn recordings(&self, person: &PersonId) -> Vec<EnrolmentRecording>;
    /// The kept recordings of a person with their enrolment version. The
    /// version changes on every `save_enrolment`. `None` when there are none.
    fn recordings_with_version(&self, person: &PersonId) -> Option<(u64, Vec<EnrolmentRecording>)>;
    /// Keep the voiceprint only if the person's enrolment still has this
    /// version. Returns whether it was kept.
    fn save_voiceprint_if_enrolment(&self, version: u64, voiceprint: Voiceprint) -> bool;
    /// The voiceprint of a person, if there is one.
    fn voiceprint(&self, person: &PersonId) -> Option<Voiceprint>;
    /// Every voiceprint.
    fn voiceprints(&self) -> Vec<Voiceprint>;
    /// Every person who has kept recordings.
    fn people_with_recordings(&self) -> Vec<PersonId>;
    /// Remove the recordings and the voiceprint of a person.
    fn delete_person(&self, person: &PersonId);
}

#[derive(Default)]
struct MemoryVoiceStoreState {
    recordings_by_person: BTreeMap<PersonId, (u64, Vec<EnrolmentRecording>)>,
    /// Last version given out. Never reused, so a delete and a new enrolment
    /// cannot look like the old one.
    last_version: u64,
    /// The current enrolment attempt of each person.
    attempt_by_person: BTreeMap<PersonId, u64>,
    voiceprint_by_person: BTreeMap<PersonId, Voiceprint>,
}

/// A [`VoiceStore`] that keeps everything in memory.
#[derive(Default)]
pub struct MemoryVoiceStore {
    state: Mutex<MemoryVoiceStoreState>,
}

impl MemoryVoiceStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl VoiceStore for MemoryVoiceStore {
    fn begin_enrolment(&self, person: &PersonId) -> u64 {
        let mut state = self.state.lock().unwrap();
        state.last_version += 1;
        let attempt = state.last_version;
        state.attempt_by_person.insert(person.clone(), attempt);
        attempt
    }

    fn save_enrolment(
        &self,
        person: &PersonId,
        attempt: u64,
        recordings: Vec<EnrolmentRecording>,
        voiceprint: Voiceprint,
    ) -> bool {
        let mut state = self.state.lock().unwrap();
        if state.attempt_by_person.get(person) != Some(&attempt) {
            return false;
        }
        state
            .recordings_by_person
            .insert(person.clone(), (attempt, recordings));
        state
            .voiceprint_by_person
            .insert(person.clone(), voiceprint);
        true
    }

    fn recordings(&self, person: &PersonId) -> Vec<EnrolmentRecording> {
        self.recordings_with_version(person)
            .map(|(_, recordings)| recordings)
            .unwrap_or_default()
    }

    fn recordings_with_version(&self, person: &PersonId) -> Option<(u64, Vec<EnrolmentRecording>)> {
        let state = self.state.lock().unwrap();
        state.recordings_by_person.get(person).cloned()
    }

    fn save_voiceprint_if_enrolment(&self, version: u64, voiceprint: Voiceprint) -> bool {
        let mut state = self.state.lock().unwrap();
        let current = state
            .recordings_by_person
            .get(&voiceprint.person)
            .map(|(current, _)| *current);
        if current != Some(version) {
            return false;
        }
        state
            .voiceprint_by_person
            .insert(voiceprint.person.clone(), voiceprint);
        true
    }

    fn voiceprint(&self, person: &PersonId) -> Option<Voiceprint> {
        self.state
            .lock()
            .unwrap()
            .voiceprint_by_person
            .get(person)
            .cloned()
    }

    fn voiceprints(&self) -> Vec<Voiceprint> {
        self.state
            .lock()
            .unwrap()
            .voiceprint_by_person
            .values()
            .cloned()
            .collect()
    }

    fn people_with_recordings(&self) -> Vec<PersonId> {
        self.state
            .lock()
            .unwrap()
            .recordings_by_person
            .keys()
            .cloned()
            .collect()
    }

    fn delete_person(&self, person: &PersonId) {
        let mut state = self.state.lock().unwrap();
        state.recordings_by_person.remove(person);
        state.voiceprint_by_person.remove(person);
        state.attempt_by_person.remove(person);
    }
}
