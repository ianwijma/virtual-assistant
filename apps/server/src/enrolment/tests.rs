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
    store.save_voiceprint(Voiceprint {
        person: person("ana"),
        data: vec![0],
    });
    enrolment.remake_voiceprints().await.unwrap();
    assert_eq!(
        enrolment.identify(&clip(100), 0.5).await,
        SpeakerMatch::Person(person("ana"))
    );
}

fn report(snippet: Option<Vec<AudioFrame>>) -> WrongMatchReport {
    WrongMatchReport {
        at: Timestamp(1_000),
        device: DeviceId("kitchen".to_string()),
        assistant: AssistantId("heem".to_string()),
        matched_person: person("ana"),
        how: ReportedBy::Touch,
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
    assert_eq!(log.entries().len(), 2);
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
