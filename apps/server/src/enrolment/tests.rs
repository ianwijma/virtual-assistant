use std::sync::Arc;

use async_trait::async_trait;
use heem_core::ports::PortError;
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

use super::*;

/// A matcher whose "embedding" is the first sample of the first frame.
struct FirstSampleMatcher;

fn first_sample(frames: &[AudioFrame]) -> i16 {
    frames[0].samples[0]
}

#[async_trait]
impl SpeakerMatcher for FirstSampleMatcher {
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        Ok(Voiceprint {
            person: person.clone(),
            data: first_sample(&recordings[0]).to_le_bytes().to_vec(),
        })
    }

    async fn identify(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        _strictness: f32,
    ) -> Result<SpeakerMatch, PortError> {
        let sample = first_sample(utterance).to_le_bytes().to_vec();
        Ok(enrolled
            .iter()
            .find(|voiceprint| voiceprint.data == sample)
            .map_or(SpeakerMatch::Unrecognised, |voiceprint| {
                SpeakerMatch::Person(voiceprint.person.clone())
            }))
    }
}

fn person(name: &str) -> PersonId {
    PersonId(name.to_string())
}

fn clip(value: i16) -> Vec<AudioFrame> {
    vec![AudioFrame {
        samples: vec![value; 4],
    }]
}

fn recordings_of(value: i16, wake_word: &str, wake_word_count: usize) -> Vec<EnrolmentRecording> {
    let mut recordings: Vec<_> = (0..wake_word_count)
        .map(|_| EnrolmentRecording {
            kind: RecordingKind::WakeWord(wake_word.to_string()),
            audio: clip(value),
        })
        .collect();
    recordings.extend((0..5).map(|index| EnrolmentRecording {
        kind: RecordingKind::Sentence(index),
        audio: clip(value),
    }));
    recordings
}

fn service() -> (Enrolment, Arc<MemoryVoiceStore>) {
    let store = Arc::new(MemoryVoiceStore::new());
    (
        Enrolment::new(store.clone(), Arc::new(FirstSampleMatcher)),
        store,
    )
}

fn wake_words() -> Vec<String> {
    vec!["heem".to_string()]
}

#[tokio::test]
async fn enrolment_is_refused_with_too_few_wake_word_recordings() {
    let (enrolment, store) = service();
    let result = enrolment
        .enrol(
            &person("ana"),
            &wake_words(),
            recordings_of(100, "heem", 4),
            EnrolmentRequirements::default(),
        )
        .await;
    assert_eq!(
        result,
        Err(EnrolmentError::TooFewWakeWordRecordings {
            wake_word: "heem".to_string(),
            have: 4,
            need: 5
        })
    );
    assert!(store.voiceprints().is_empty());
}

#[tokio::test]
async fn enrolled_people_are_told_apart_and_unknown_is_a_guest() {
    let (enrolment, _) = service();
    for (name, value) in [("ana", 100), ("ben", 200)] {
        enrolment
            .enrol(
                &person(name),
                &wake_words(),
                recordings_of(value, "heem", 5),
                EnrolmentRequirements::default(),
            )
            .await
            .unwrap();
    }
    assert_eq!(
        enrolment.identify(&clip(100), 0.5).await,
        SpeakerMatch::Person(person("ana"))
    );
    assert_eq!(
        enrolment.identify(&clip(200), 0.5).await,
        SpeakerMatch::Person(person("ben"))
    );
    assert_eq!(
        enrolment.identify(&clip(300), 0.5).await,
        SpeakerMatch::Unrecognised
    );
}

#[tokio::test]
async fn deleted_person_is_no_longer_recognised() {
    let (enrolment, store) = service();
    enrolment
        .enrol(
            &person("ana"),
            &wake_words(),
            recordings_of(100, "heem", 5),
            EnrolmentRequirements::default(),
        )
        .await
        .unwrap();
    enrolment.delete(&person("ana"));
    assert!(store.recordings(&person("ana")).is_empty());
    assert_eq!(
        enrolment.identify(&clip(100), 0.5).await,
        SpeakerMatch::Unrecognised
    );
}

/// A matcher that matches the first voiceprint, after deleting that person.
struct DeletingMatcher(Arc<MemoryVoiceStore>);

#[async_trait]
impl SpeakerMatcher for DeletingMatcher {
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        FirstSampleMatcher.enrol(person, recordings).await
    }

    async fn identify(
        &self,
        _utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        _strictness: f32,
    ) -> Result<SpeakerMatch, PortError> {
        self.0.delete_person(&enrolled[0].person);
        Ok(SpeakerMatch::Person(enrolled[0].person.clone()))
    }
}

#[tokio::test]
async fn person_deleted_during_a_match_is_unrecognised() {
    let store = Arc::new(MemoryVoiceStore::new());
    let enrolment = Enrolment::new(store.clone(), Arc::new(DeletingMatcher(store.clone())));
    enrolment
        .enrol(
            &person("ana"),
            &wake_words(),
            recordings_of(100, "heem", 5),
            EnrolmentRequirements::default(),
        )
        .await
        .unwrap();
    assert_eq!(
        enrolment.identify(&clip(100), 0.5).await,
        SpeakerMatch::Unrecognised
    );
}

/// A matcher that deletes the person while making their voiceprint.
struct DeletingWhileEnrollingMatcher(Arc<MemoryVoiceStore>);

#[async_trait]
impl SpeakerMatcher for DeletingWhileEnrollingMatcher {
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        self.0.delete_person(person);
        FirstSampleMatcher.enrol(person, recordings).await
    }

    async fn identify(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        strictness: f32,
    ) -> Result<SpeakerMatch, PortError> {
        FirstSampleMatcher
            .identify(utterance, enrolled, strictness)
            .await
    }
}

#[tokio::test]
async fn deleting_while_enrolling_keeps_nothing() {
    let store = Arc::new(MemoryVoiceStore::new());
    let enrolment = Enrolment::new(
        store.clone(),
        Arc::new(DeletingWhileEnrollingMatcher(store.clone())),
    );
    let result = enrolment
        .enrol(
            &person("ana"),
            &wake_words(),
            recordings_of(100, "heem", 5),
            EnrolmentRequirements::default(),
        )
        .await;
    assert_eq!(result, Err(EnrolmentError::Superseded));
    assert!(store.recordings(&person("ana")).is_empty());
    assert!(store.voiceprint(&person("ana")).is_none());
}

#[tokio::test]
async fn remade_voiceprints_come_from_kept_recordings() {
    let (enrolment, store) = service();
    enrolment
        .enrol(
            &person("ana"),
            &wake_words(),
            recordings_of(100, "heem", 5),
            EnrolmentRequirements::default(),
        )
        .await
        .unwrap();
    let attempt = store.begin_enrolment(&person("ana"));
    store.save_enrolment(
        &person("ana"),
        attempt,
        recordings_of(100, "heem", 5),
        Voiceprint {
            person: person("ana"),
            data: vec![0],
        },
    );
    enrolment.remake_voiceprints().await.unwrap();
    assert_eq!(
        enrolment.identify(&clip(100), 0.5).await,
        SpeakerMatch::Person(person("ana"))
    );
}

#[tokio::test]
async fn duplicate_sentence_ids_count_once() {
    let (enrolment, _) = service();
    let mut recordings = recordings_of(100, "heem", 5);
    for recording in &mut recordings {
        if let RecordingKind::Sentence(id) = &mut recording.kind {
            *id %= 2;
        }
    }
    let result = enrolment
        .enrol(
            &person("ana"),
            &wake_words(),
            recordings,
            EnrolmentRequirements::default(),
        )
        .await;
    assert_eq!(
        result,
        Err(EnrolmentError::TooFewSentenceRecordings { have: 2, need: 5 })
    );
}

#[test]
fn stale_voiceprint_is_not_saved_after_delete_or_new_enrolment() {
    let store = MemoryVoiceStore::new();
    let ana = person("ana");
    let voiceprint = Voiceprint {
        person: ana.clone(),
        data: vec![1],
    };
    let attempt = store.begin_enrolment(&ana);
    store.save_enrolment(
        &ana,
        attempt,
        recordings_of(100, "heem", 5),
        voiceprint.clone(),
    );
    let (version, _) = store.recordings_with_version(&ana).unwrap();
    store.delete_person(&ana);
    assert!(!store.save_voiceprint_if_enrolment(version, voiceprint.clone()));
    assert!(store.voiceprint(&ana).is_none());

    let attempt = store.begin_enrolment(&ana);
    store.save_enrolment(
        &ana,
        attempt,
        recordings_of(100, "heem", 5),
        voiceprint.clone(),
    );
    assert!(!store.save_voiceprint_if_enrolment(version, voiceprint.clone()));
    let (current, _) = store.recordings_with_version(&ana).unwrap();
    assert!(store.save_voiceprint_if_enrolment(current, voiceprint));
}

fn report(snippet: Option<Vec<AudioFrame>>) -> WrongMatchReport {
    WrongMatchReport {
        at: Timestamp(1_000),
        device: DeviceId("kitchen".to_string()),
        assistant: AssistantId("heem".to_string()),
        matched_person: person("ana"),
        report_method: ReportedBy::Touch,
        wake_word_snippet: snippet,
    }
}

#[tokio::test]
async fn wrong_match_report_is_logged_and_sent_and_changes_no_voiceprint() {
    let (enrolment, store) = service();
    enrolment
        .enrol(
            &person("ana"),
            &wake_words(),
            recordings_of(100, "heem", 5),
            EnrolmentRequirements::default(),
        )
        .await
        .unwrap();
    let before = store.voiceprints();

    let log = Arc::new(MemoryWrongMatchLog::new());
    let notices = Arc::new(RecordingAdminNotices::new());
    let reporter = WrongMatchReporter::new(log.clone(), notices.clone());

    let kept = reporter.report_wrong_match(report(Some(clip(7))), true);
    let dropped = reporter.report_wrong_match(report(Some(clip(7))), false);

    assert_eq!(kept, SpeakerMatch::Unrecognised);
    assert_eq!(dropped, SpeakerMatch::Unrecognised);
    let entries = log.entries();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].snippet_sent);
    assert!(!entries[1].snippet_sent);
    let sent = notices.sent();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].wake_word_snippet, Some(clip(7)));
    assert_eq!(
        sent[0].snippet_kept_until,
        Some(Timestamp(1_000 + SNIPPET_KEEP_MILLISECONDS))
    );
    assert_eq!(sent[1].wake_word_snippet, None);
    assert_eq!(sent[1].snippet_kept_until, None);
    assert_eq!(store.voiceprints(), before);
}
