//! Enrolling a voice, and reporting a wrong match.
//!
//! [`Enrolment`] makes voiceprints from recordings and tells people apart by
//! them. [`WrongMatchReporter`] handles a report that someone was taken for
//! another person. A report never chooses another person and never changes a
//! voiceprint.

mod queue;
mod report;
pub mod speaker;
mod store;
mod strictness;
mod voice_state;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::speaker_match::{ScoredMatch, SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{PersonId, Timestamp};
use heem_voice::speaker::without_silence_around;

pub use queue::{Attempt, EnrolmentQueue};
pub(crate) use report::delete_snippet;
pub use report::{
    AdminNotices, DatabaseWrongMatchLog, RecordingAdminNotices, ReportedBy,
    SNIPPET_KEEP_MILLISECONDS, WrongMatchLog, WrongMatchLogEntry, WrongMatchNotice,
    WrongMatchReport, WrongMatchReportId, wrong_match_reported_since,
};
pub use store::{DatabaseVoiceStore, EnrolmentRecording, RecordedVoice, RecordingKind, VoiceStore};
pub use strictness::{
    HIGHEST_STRICTNESS_PERCENT, LOWEST_STRICTNESS_PERCENT, store_strictness_percent,
    stored_strictness_percent, strictness_of,
};
pub use voice_state::{
    AssistantWakeWords, phrases_to_record, send_voice_state_to_connected_people,
    send_voice_state_to_connection, send_voice_state_to_person, voice_state, wake_words_of_person,
};

/// The default strictness of the speaker match: the lowest cosine similarity
/// that counts as a match. An interim value, replaced after a test in a real
/// room. The strictness is a setting of each assistant; this is its default,
/// and [`Enrolment::identify`] takes the value the setting holds, read with
/// [`strictness_of`].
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

/// A request of fewer frames than this is not matched alone: 0.7 seconds of speech.
const FEWEST_FRAMES_OF_OWN_VOICE: usize = 35;

/// A request that is this far under the strictness by itself is not the person's.
const FAR_UNDER_STRICTNESS: f32 = 0.25;

/// A request that is this much more like another recorded person is that person's.
const CLEARLY_MORE_ALIKE: f32 = 0.05;

/// Whether speech that was matched alone is clearly not this person's.
fn is_somebody_else(alone: &ScoredMatch, person: &PersonId, strictness: f32) -> bool {
    let Some(own) = alone.score_of(person) else {
        // No score to weigh: another person who is recognised is somebody else.
        return matches!(&alone.matched, SpeakerMatch::Person(other) if other != person);
    };
    own < strictness - FAR_UNDER_STRICTNESS
        || alone
            .scores
            .iter()
            .any(|(other, score)| other != person && *score > own + CLEARLY_MORE_ALIKE)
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

    /// Number a submit or enrolment and put it last in its person's line, in the
    /// order it was received. Call it synchronously on receipt, before any task
    /// is spawned, and give the attempt to [`Self::enrol_attempt`]. `now` gives
    /// the time it was received, and is read in the same step as the number.
    /// Dropping the attempt, whatever happened to it, gives up only its own place.
    pub fn begin_attempt(
        &self,
        person: &PersonId,
        now: impl FnOnce() -> Timestamp,
    ) -> Result<Attempt, EnrolmentError> {
        self.store
            .enrolment_queue()
            .begin(&self.store, person, now)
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
        let attempt = self.begin_attempt(person, || recorded_at)?;
        self.enrol_attempt(person, attempt, wake_words, recordings, requirements)
            .await
    }

    /// Enrol a person under an attempt from [`Self::begin_attempt`]. Waits for
    /// the person's earlier submits to be over, so they are handled one at a
    /// time in the order received, and an older one never overwrites a newer
    /// one. The sent recordings are added to the kept ones: a sent recording
    /// replaces the kept ones of the same wake word or sentence. Recordings of
    /// an unknown sentence are dropped first. Checks the result holds enough,
    /// makes the voiceprint from all of it, and keeps both. Nothing left to use
    /// is refused. A refused submit, for any reason, leaves the kept voice and
    /// every other attempt as they are: only a delete supersedes earlier
    /// attempts. The time the attempt was received is the time the voice is
    /// recorded since when it was not recorded before, or when the sent
    /// recordings cover every sentence and every wake word (a full "Record
    /// again"). Not kept when the voice was deleted meanwhile.
    pub async fn enrol_attempt(
        &self,
        person: &PersonId,
        mut attempt: Attempt,
        wake_words: &[String],
        mut recordings: Vec<EnrolmentRecording>,
        requirements: EnrolmentRequirements,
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
        attempt.wait_for_turn().await;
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
        merged.extend(recordings);
        check_enough_recordings(wake_words, &merged, requirements)?;
        let voiceprint = self.make_voiceprint(person, &merged).await?;
        // Only this person's submits change the kept recordings, one at a time, so
        // a refusal here means a delete came in meanwhile.
        if self
            .store
            .save_enrolment(
                person,
                attempt.number(),
                based_on,
                merged,
                voiceprint.clone(),
                attempt.received_at(),
                restarts_date,
            )
            .map_err(EnrolmentError::Store)?
        {
            Ok(voiceprint)
        } else {
            Err(EnrolmentError::Superseded)
        }
    }

    /// Remove the voice data of a person. They are no longer recognised.
    pub fn delete(&self, person: &PersonId) -> Result<(), PortError> {
        self.store.delete_person(person)
    }

    /// Make the voiceprints again that the matcher cannot compare with, from the kept
    /// recordings: for when the model or the preparation of the sound changes. Nobody enrols
    /// again. A person whose recordings cannot be used does not stop the others; their
    /// recordings stay as they are. Returns how many people that were.
    pub async fn remake_voiceprints(&self) -> Result<usize, EnrolmentError> {
        let people = self
            .store
            .people_with_recordings()
            .map_err(EnrolmentError::Store)?;
        let mut failed = 0;
        for person in people {
            if let Err(error) = self.remake_voiceprint(&person).await {
                tracing::warn!(person = %person.0, "a voiceprint was not made again: {error}");
                failed += 1;
            }
        }
        Ok(failed)
    }

    async fn remake_voiceprint(&self, person: &PersonId) -> Result<(), EnrolmentError> {
        let kept = self
            .store
            .voiceprint(person)
            .map_err(EnrolmentError::Store)?;
        if kept.is_some_and(|voiceprint| self.matcher.can_compare(&voiceprint)) {
            return Ok(());
        }
        let Some((version, recordings)) = self
            .store
            .recordings_with_version(person)
            .map_err(EnrolmentError::Store)?
        else {
            return Ok(());
        };
        let voiceprint = self.make_voiceprint(person, &recordings).await?;
        // Dropped when the person was deleted or enrolled again meanwhile.
        self.store
            .save_voiceprint_if_enrolment(version, voiceprint)
            .map_err(EnrolmentError::Store)?;
        Ok(())
    }

    /// Who spoke. An error from the matcher counts as not recognised.
    pub async fn identify(&self, utterance: &[AudioFrame], strictness: f32) -> SpeakerMatch {
        self.identify_with_score(utterance, strictness)
            .await
            .matched
    }

    /// The same, and how alike the closest voice is.
    pub async fn identify_with_score(
        &self,
        utterance: &[AudioFrame],
        strictness: f32,
    ) -> ScoredMatch {
        let nobody = ScoredMatch {
            matched: SpeakerMatch::Unrecognised,
            scores: Vec::new(),
        };
        let Ok(enrolled) = self.store.voiceprints() else {
            return nobody;
        };
        let scored = self
            .matcher
            .identify_with_score(utterance, &enrolled, strictness)
            .await
            .unwrap_or_else(|_| nobody.clone());
        // The person may have been deleted or enrolled again while matching.
        if let SpeakerMatch::Person(person) = &scored.matched {
            let used = enrolled
                .iter()
                .find(|voiceprint| &voiceprint.person == person);
            if used.is_none() || self.store.voiceprint(person).ok().flatten().as_ref() != used {
                return nobody;
            }
        }
        scored
    }

    /// Who said a request, matched with the wake word before it: that is too short to know a
    /// voice by. `wake_word` is one that was said alone, with a pause after it. `wake_share` is
    /// how much of `request` is a wake word that was said in the same breath, from 0 to 1. What
    /// comes after the wake word must not clearly be somebody else's (decision 2358).
    pub async fn identify_request(
        &self,
        wake_word: &[AudioFrame],
        request: &[AudioFrame],
        wake_share: f32,
        strictness: f32,
    ) -> ScoredMatch {
        let request = without_silence_around(request);
        let mut together = without_silence_around(wake_word).to_vec();
        together.extend_from_slice(request);
        let joined = self.identify_with_score(&together, strictness).await;
        let SpeakerMatch::Person(person) = &joined.matched else {
            return joined;
        };
        // The recogniser gives no times of words: the wake word is taken to be as much of the
        // sound as it is of the text. Speech goes at an even enough pace for that.
        let after = (request.len() as f32 * wake_share.clamp(0.0, 1.0)) as usize;
        let after_wake_word = &request[after.min(request.len())..];
        let has_wake_word = !wake_word.is_empty() || after > 0;
        if !has_wake_word || after_wake_word.len() < FEWEST_FRAMES_OF_OWN_VOICE {
            return joined;
        }
        let voiceprint = self.store.voiceprint(person).ok().flatten();
        let alone = self.identify_with_score(after_wake_word, strictness).await;
        // The voice may have been deleted or recorded again between the two.
        let kept = self.store.voiceprint(person).ok().flatten();
        if kept.is_none() || kept != voiceprint {
            return ScoredMatch {
                matched: SpeakerMatch::Unrecognised,
                scores: Vec::new(),
            };
        }
        if !is_somebody_else(&alone, person, strictness) {
            return joined;
        }
        ScoredMatch {
            matched: SpeakerMatch::Unrecognised,
            // How little the request sounds like them is why they are not recognised.
            scores: alone
                .score_of(person)
                .map(|score| (person.clone(), score))
                .into_iter()
                .collect(),
        }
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
