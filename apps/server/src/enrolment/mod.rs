//! Enrolling a voice, and reporting a wrong match.
//!
//! [`Enrolment`] makes voiceprints from recordings and tells people apart by
//! them. [`WrongMatchReporter`] handles a report that someone was taken for
//! another person. A report never chooses another person and never changes a
//! voiceprint.

mod report;
pub mod speaker;
mod store;
mod voice_state;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{PersonId, Timestamp};

pub use report::{
    AdminNotices, DatabaseWrongMatchLog, NoAdminNotices, RecordingAdminNotices, ReportedBy,
    SNIPPET_KEEP_MILLISECONDS, WrongMatchLog, WrongMatchLogEntry, WrongMatchNotice,
    WrongMatchReport, WrongMatchReportId,
};
pub use store::{DatabaseVoiceStore, EnrolmentRecording, RecordedVoice, RecordingKind, VoiceStore};
pub use voice_state::{
    AssistantWakeWords, phrases_to_record, send_voice_state_to_connected_people,
    send_voice_state_to_connection, send_voice_state_to_person, voice_state, wake_words_of_person,
};

/// The default strictness of the speaker match: the lowest cosine similarity
/// that counts as a match. An interim value, replaced after a test in a real
/// room. The strictness is a setting of each assistant; this is its default,
/// and [`Enrolment::identify`] takes the value the setting holds.
pub const DEFAULT_STRICTNESS: f32 = 0.6;

/// The sentences a person reads when enrolling, in English, by their stable id
/// ([`RecordingKind::Sentence`]).
pub const ENROLMENT_SENTENCES: [(u32, &str); 5] = [
    (0, "The birch canoe slid on the smooth planks."),
    (1, "Glue the sheet to the dark blue background."),
    (2, "It's easy to tell the depth of a well."),
    (3, "These days a chicken leg is a rare dish."),
    (4, "Rice is often served in round bowls."),
];

/// How often one enrolment merges again when another part was saved meanwhile.
const MERGE_TRIES: usize = 5;

/// How many recordings enrolment needs. A setting of each assistant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnrolmentRequirements {
    /// Recordings needed of each wake word.
    pub recordings_per_wake_word: usize,
    /// Sentence recordings needed.
    pub sentence_recordings: usize,
}

impl Default for EnrolmentRequirements {
    fn default() -> Self {
        Self {
            recordings_per_wake_word: 5,
            sentence_recordings: 5,
        }
    }
}

/// Why enrolment did not go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnrolmentError {
    /// A wake word has too few recordings.
    TooFewWakeWordRecordings {
        /// The wake word.
        wake_word: String,
        /// How many there are.
        have: usize,
        /// How many are needed.
        need: usize,
    },
    /// Too few sentence recordings.
    TooFewSentenceRecordings {
        /// How many there are.
        have: usize,
        /// How many are needed.
        need: usize,
    },
    /// The matcher failed.
    Matcher(PortError),
    /// The voice store failed.
    Store(PortError),
    /// The voice was deleted, or enrolled again, while this enrolment ran.
    Superseded,
    /// The submit held no recording to use.
    NothingSent,
}

impl std::fmt::Display for EnrolmentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooFewWakeWordRecordings {
                wake_word,
                have,
                need,
            } => write!(
                f,
                "wake word \"{wake_word}\" has {have} recordings, {need} needed"
            ),
            Self::TooFewSentenceRecordings { have, need } => {
                write!(f, "{have} sentence recordings, {need} needed")
            }
            Self::Matcher(error) => write!(f, "the speaker matcher failed: {error}"),
            Self::Store(error) => write!(f, "the voice store failed: {error}"),
            Self::Superseded => write!(f, "the voice was deleted or enrolled again meanwhile"),
            Self::NothingSent => write!(f, "no recordings were sent"),
        }
    }
}

impl std::error::Error for EnrolmentError {}

impl From<PortError> for EnrolmentError {
    fn from(error: PortError) -> Self {
        Self::Matcher(error)
    }
}

/// Checks the recordings hold enough of every wake word and of the sentences.
fn check_enough_recordings(
    wake_words: &[String],
    recordings: &[EnrolmentRecording],
    requirements: EnrolmentRequirements,
) -> Result<(), EnrolmentError> {
    for wake_word in wake_words {
        let have = recordings
            .iter()
            .filter(|recording| {
                matches!(&recording.kind, RecordingKind::WakeWord(word) if word == wake_word)
            })
            .count();
        if have < requirements.recordings_per_wake_word {
            return Err(EnrolmentError::TooFewWakeWordRecordings {
                wake_word: wake_word.clone(),
                have,
                need: requirements.recordings_per_wake_word,
            });
        }
    }
    let have = recordings
        .iter()
        .filter_map(|recording| match recording.kind {
            RecordingKind::Sentence(id) => Some(id),
            RecordingKind::WakeWord(_) => None,
        })
        .filter(|id| ENROLMENT_SENTENCES.iter().any(|(known, _)| known == id))
        .collect::<BTreeSet<u32>>()
        .len();
    if have < requirements.sentence_recordings {
        return Err(EnrolmentError::TooFewSentenceRecordings {
            have,
            need: requirements.sentence_recordings,
        });
    }
    Ok(())
}

/// Makes voiceprints and tells people apart by them.
pub struct Enrolment {
    store: Arc<dyn VoiceStore>,
    matcher: Arc<dyn SpeakerMatcher>,
}

impl Enrolment {
    /// A service over a store and a matcher.
    pub fn new(store: Arc<dyn VoiceStore>, matcher: Arc<dyn SpeakerMatcher>) -> Self {
        Self { store, matcher }
    }

    /// Number a submit or enrolment in the order it was received. Call it
    /// synchronously on receipt, before any task is spawned, and give the
    /// number to [`Self::enrol_attempt`].
    pub fn begin_attempt(&self, person: &PersonId) -> Result<u64, EnrolmentError> {
        self.store
            .begin_enrolment(person)
            .map_err(EnrolmentError::Store)
    }

    /// Enrol a person, numbering the attempt now. See [`Self::enrol_attempt`].
    pub async fn enrol(
        &self,
        person: &PersonId,
        wake_words: &[String],
        recordings: Vec<EnrolmentRecording>,
        requirements: EnrolmentRequirements,
        recorded_at: Timestamp,
    ) -> Result<Voiceprint, EnrolmentError> {
        let attempt = self.begin_attempt(person)?;
        self.enrol_attempt(
            person,
            attempt,
            wake_words,
            recordings,
            requirements,
            recorded_at,
        )
        .await
    }

    /// Enrol a person under an attempt number from [`Self::begin_attempt`]. The
    /// sent recordings are added to the kept ones: a sent recording replaces the
    /// kept ones of the same wake word or sentence. Recordings of an unknown
    /// sentence are dropped first. Checks the result holds enough, makes the
    /// voiceprint from all of it, and keeps both. Nothing left to use is
    /// refused. A refused submit, for any reason, leaves the kept voice and
    /// every other attempt as they are: only a delete supersedes earlier
    /// attempts. When the kept recordings changed meanwhile (another part was
    /// saved) the merge and the voiceprint are made again from what is kept
    /// now, so overlapping submits of different parts lose nothing.
    /// `recorded_at` is the time the voice is recorded since when it was not
    /// recorded before, or when the sent recordings cover every sentence and
    /// every wake word (a full "Record again"). Not kept when the voice was
    /// deleted meanwhile.
    pub async fn enrol_attempt(
        &self,
        person: &PersonId,
        attempt: u64,
        wake_words: &[String],
        mut recordings: Vec<EnrolmentRecording>,
        requirements: EnrolmentRequirements,
        recorded_at: Timestamp,
    ) -> Result<Voiceprint, EnrolmentError> {
        recordings.retain(|sent| match sent.kind {
            RecordingKind::Sentence(index) => {
                ENROLMENT_SENTENCES.iter().any(|(known, _)| *known == index)
            }
            RecordingKind::WakeWord(_) => true,
        });
        if recordings.is_empty() {
            return Err(EnrolmentError::NothingSent);
        }
        let restarts_date = ENROLMENT_SENTENCES.iter().all(|(index, _)| {
            recordings
                .iter()
                .any(|sent| sent.kind == RecordingKind::Sentence(*index))
        }) && wake_words.iter().all(|wake_word| {
            recordings.iter().any(
                |sent| matches!(&sent.kind, RecordingKind::WakeWord(word) if word == wake_word),
            )
        });
        for _ in 0..MERGE_TRIES {
            let (based_on, kept) = match self
                .store
                .recordings_with_version(person)
                .map_err(EnrolmentError::Store)?
            {
                Some((version, kept)) => (Some(version), kept),
                None => (None, Vec::new()),
            };
            let mut merged: Vec<EnrolmentRecording> = kept
                .into_iter()
                .filter(|kept| !recordings.iter().any(|sent| sent.kind == kept.kind))
                .collect();
            merged.extend(recordings.iter().cloned());
            check_enough_recordings(wake_words, &merged, requirements)?;
            let voiceprint = self.make_voiceprint(person, &merged).await?;
            if self
                .store
                .save_enrolment(
                    person,
                    attempt,
                    based_on,
                    merged,
                    voiceprint.clone(),
                    recorded_at,
                    restarts_date,
                )
                .map_err(EnrolmentError::Store)?
            {
                return Ok(voiceprint);
            }
            // Only the kept recordings changing is worth another go.
            if !self
                .store
                .enrolment_attempt_is_current(person, attempt)
                .map_err(EnrolmentError::Store)?
            {
                break;
            }
        }
        Err(EnrolmentError::Superseded)
    }

    /// Remove the voice data of a person. They are no longer recognised.
    pub fn delete(&self, person: &PersonId) -> Result<(), PortError> {
        self.store.delete_person(person)
    }

    /// Make every voiceprint again from the kept recordings, for when the
    /// model changes. Nobody enrols again.
    pub async fn remake_voiceprints(&self) -> Result<(), EnrolmentError> {
        let people = self
            .store
            .people_with_recordings()
            .map_err(EnrolmentError::Store)?;
        for person in people {
            let Some((version, recordings)) = self
                .store
                .recordings_with_version(&person)
                .map_err(EnrolmentError::Store)?
            else {
                continue;
            };
            let voiceprint = self.make_voiceprint(&person, &recordings).await?;
            // Dropped when the person was deleted or enrolled again meanwhile.
            self.store
                .save_voiceprint_if_enrolment(version, voiceprint)
                .map_err(EnrolmentError::Store)?;
        }
        Ok(())
    }

    /// Who spoke. An error from the matcher counts as not recognised.
    pub async fn identify(&self, utterance: &[AudioFrame], strictness: f32) -> SpeakerMatch {
        let Ok(enrolled) = self.store.voiceprints() else {
            return SpeakerMatch::Unrecognised;
        };
        let matched = self
            .matcher
            .identify(utterance, &enrolled, strictness)
            .await
            .unwrap_or(SpeakerMatch::Unrecognised);
        // The person may have been deleted or enrolled again while matching.
        if let SpeakerMatch::Person(person) = &matched {
            let used = enrolled
                .iter()
                .find(|voiceprint| &voiceprint.person == person);
            if used.is_none() || self.store.voiceprint(person).ok().flatten().as_ref() != used {
                return SpeakerMatch::Unrecognised;
            }
        }
        matched
    }

    async fn make_voiceprint(
        &self,
        person: &PersonId,
        recordings: &[EnrolmentRecording],
    ) -> Result<Voiceprint, PortError> {
        let audio = recordings
            .iter()
            .map(|recording| recording.audio.clone())
            .collect();
        self.matcher.enrol(person, audio).await
    }
}

/// Handles reports of a wrong match.
pub struct WrongMatchReporter {
    log: Arc<dyn WrongMatchLog>,
    notices: Arc<dyn AdminNotices>,
    clock: Arc<dyn Clock>,
}

impl WrongMatchReporter {
    /// A reporter over a log, the admin notices and the server's clock.
    pub fn new(
        log: Arc<dyn WrongMatchLog>,
        notices: Arc<dyn AdminNotices>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            log,
            notices,
            clock,
        }
    }

    /// Log the report and tell the admins. The snippet is stored with the
    /// report only when `keep_snippets`, and is kept for 30 days. The notice
    /// holds only the report's key. The conversation
    /// carries on as a guest: the answer is always `Unrecognised`.
    pub fn report_wrong_match(
        &self,
        report: WrongMatchReport,
        keep_snippets: bool,
    ) -> Result<SpeakerMatch, PortError> {
        let (matched_utterance, snippet_kept_until) =
            match (&report.matched_utterance, keep_snippets) {
                (Some(snippet), true) => (
                    Some(snippet.clone()),
                    Some(Timestamp(self.clock.now().0 + SNIPPET_KEEP_MILLISECONDS)),
                ),
                _ => (None, None),
            };
        let report_id = self.log.record(WrongMatchLogEntry {
            at: report.at,
            device: report.device.clone(),
            assistant: report.assistant.clone(),
            matched_person: report.matched_person.clone(),
            report_method: report.report_method,
            snippet_sent: matched_utterance.is_some(),
            matched_utterance,
            snippet_kept_until,
        })?;
        self.notices.send_wrong_match(WrongMatchNotice {
            report: report_id,
            at: report.at,
            device: report.device,
            assistant: report.assistant,
            matched_person: report.matched_person,
        });
        Ok(SpeakerMatch::Unrecognised)
    }
}
