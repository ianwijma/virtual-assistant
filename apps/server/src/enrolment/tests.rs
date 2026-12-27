use std::sync::Arc;

use async_trait::async_trait;
use heem_core::ports::PortError;
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

use super::*;
use heem_core::fakes::FakeClock;

use crate::db::Database;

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

fn memory_store() -> Arc<DatabaseVoiceStore> {
    Arc::new(DatabaseVoiceStore::new(Database::open_in_memory().unwrap()))
}

fn service() -> (Enrolment, Arc<DatabaseVoiceStore>) {
    let store = memory_store();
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
            Timestamp(1),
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
    assert!(store.voiceprints().unwrap().is_empty());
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
                Timestamp(1),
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
            Timestamp(1),
        )
        .await
        .unwrap();
    enrolment.delete(&person("ana")).unwrap();
    assert!(store.recordings(&person("ana")).unwrap().is_empty());
    assert_eq!(
        enrolment.identify(&clip(100), 0.5).await,
        SpeakerMatch::Unrecognised
    );
}

/// A matcher that matches the first voiceprint, after deleting that person.
struct DeletingMatcher(Arc<DatabaseVoiceStore>);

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
        self.0.delete_person(&enrolled[0].person).unwrap();
        Ok(SpeakerMatch::Person(enrolled[0].person.clone()))
    }
}

#[tokio::test]
async fn person_deleted_during_a_match_is_unrecognised() {
    let store = memory_store();
    let enrolment = Enrolment::new(store.clone(), Arc::new(DeletingMatcher(store.clone())));
    enrolment
        .enrol(
            &person("ana"),
            &wake_words(),
            recordings_of(100, "heem", 5),
            EnrolmentRequirements::default(),
            Timestamp(1),
        )
        .await
        .unwrap();
    assert_eq!(
        enrolment.identify(&clip(100), 0.5).await,
        SpeakerMatch::Unrecognised
    );
}

/// A matcher that matches the first voiceprint, after removing that person from the
/// household.
struct RemovingMatcher(Database);

#[async_trait]
impl SpeakerMatcher for RemovingMatcher {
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
        self.0
            .with(|connection| connection.execute("UPDATE people SET removed_at = 2", []))?;
        Ok(SpeakerMatch::Person(enrolled[0].person.clone()))
    }
}

#[tokio::test]
async fn person_removed_during_a_match_is_unrecognised() {
    let database = Database::open_in_memory().unwrap();
    database
        .with(|connection| {
            connection.execute(
                "INSERT INTO people (person_id, email, role, invited_at)
                 VALUES ('ana', 'ana@example.test', 'member', 1)",
                [],
            )
        })
        .unwrap();
    let store = Arc::new(DatabaseVoiceStore::new(database.clone()));
    let enrolment = Enrolment::new(store.clone(), Arc::new(RemovingMatcher(database)));
    enrolment
        .enrol(
            &person("ana"),
            &wake_words(),
            recordings_of(100, "heem", 5),
            EnrolmentRequirements::default(),
            Timestamp(1),
        )
        .await
        .unwrap();
    assert_eq!(
        enrolment.identify(&clip(100), 0.5).await,
        SpeakerMatch::Unrecognised
    );
    // The recordings stay, for a restore.
    assert!(!store.recordings(&person("ana")).unwrap().is_empty());
}

/// A matcher that deletes the person while making their voiceprint.
struct DeletingWhileEnrollingMatcher(Arc<DatabaseVoiceStore>);

#[async_trait]
impl SpeakerMatcher for DeletingWhileEnrollingMatcher {
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        self.0.delete_person(person).unwrap();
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
    let store = memory_store();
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
            Timestamp(1),
        )
        .await;
    assert_eq!(result, Err(EnrolmentError::Superseded));
    assert!(store.recordings(&person("ana")).unwrap().is_empty());
    assert!(store.voiceprint(&person("ana")).unwrap().is_none());
}

/// A matcher that, once switched on, holds an enrolment until it is released.
struct HoldingMatcher {
    holding: std::sync::atomic::AtomicBool,
    entered: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

#[async_trait]
impl SpeakerMatcher for HoldingMatcher {
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        // A clip of one sample is too short to use.
        if recordings
            .iter()
            .any(|clip| clip.iter().map(|frame| frame.samples.len()).sum::<usize>() < 2)
        {
            return Err(PortError::other("a clip is too short"));
        }
        if self.holding.load(std::sync::atomic::Ordering::SeqCst) {
            self.entered.notify_one();
            self.release.notified().await;
        }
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
async fn a_refused_submit_does_not_supersede_one_being_made() {
    let store = memory_store();
    let matcher = Arc::new(HoldingMatcher {
        holding: std::sync::atomic::AtomicBool::new(false),
        entered: tokio::sync::Notify::new(),
        release: tokio::sync::Notify::new(),
    });
    let enrolment = Arc::new(Enrolment::new(store.clone(), matcher.clone()));
    let ana = person("ana");
    submit(&enrolment, &ana, recordings_of(100, "heem", 5), 1)
        .await
        .unwrap()
        .unwrap();

    matcher
        .holding
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let valid = submit(&enrolment, &ana, recordings_of(200, "heem", 5), 2);
    matcher.entered.notified().await;
    // Meanwhile a submit with too few recordings, and one with enough clips of
    // which one is too short for the matcher, are refused.
    let too_few = submit(&enrolment, &ana, recordings_of(300, "heem", 1), 3);
    let mut with_short_clip = recordings_of(400, "heem", 5);
    with_short_clip[0].audio = vec![AudioFrame { samples: vec![400] }];
    let short = submit(&enrolment, &ana, with_short_clip, 4);
    matcher.release.notify_one();
    valid.await.unwrap().unwrap();
    assert!(matches!(
        too_few.await.unwrap(),
        Err(EnrolmentError::TooFewWakeWordRecordings { .. })
    ));
    assert!(matches!(
        short.await.unwrap(),
        Err(EnrolmentError::Matcher(_))
    ));
    let kept = store.voiceprint(&ana).unwrap().unwrap();
    assert_eq!(kept.data, 200_i16.to_le_bytes().to_vec());
}

/// Number a submit on receipt, then handle it in a task, as a connection does.
fn submit(
    enrolment: &Arc<Enrolment>,
    who: &PersonId,
    recordings: Vec<EnrolmentRecording>,
    recorded_at: i64,
) -> tokio::task::JoinHandle<Result<Voiceprint, EnrolmentError>> {
    let attempt = enrolment
        .begin_attempt(who, || Timestamp(recorded_at))
        .unwrap();
    let enrolment = enrolment.clone();
    let who = who.clone();
    tokio::spawn(async move {
        enrolment
            .enrol_attempt(
                &who,
                attempt,
                &wake_words(),
                recordings,
                EnrolmentRequirements::default(),
            )
            .await
    })
}

#[tokio::test]
async fn a_dropped_middle_waiter_does_not_let_the_next_one_overtake() {
    use futures::FutureExt;

    let (enrolment, _) = service();
    let ana = person("ana");
    let begin = || enrolment.begin_attempt(&ana, || Timestamp(1)).unwrap();
    let (mut first, mut second, mut third) = (begin(), begin(), begin());
    first.wait_for_turn().await;
    assert!(second.wait_for_turn().now_or_never().is_none());

    let mut third_turn = Box::pin(third.wait_for_turn());
    assert!(third_turn.as_mut().now_or_never().is_none());
    drop(second);
    assert!(third_turn.as_mut().now_or_never().is_none());
    drop(first);
    third_turn.await;
}

#[tokio::test]
async fn making_a_second_store_does_not_disturb_a_live_attempt() {
    let database = Database::open_in_memory().unwrap();
    let store = Arc::new(DatabaseVoiceStore::new(database.clone()));
    let enrolment = Arc::new(Enrolment::new(store.clone(), Arc::new(FirstSampleMatcher)));
    let ana = person("ana");
    // The task does not run before the await, so the attempt is live meanwhile.
    let live = submit(&enrolment, &ana, recordings_of(100, "heem", 5), 1);
    let _second = DatabaseVoiceStore::new(database);
    live.await.unwrap().unwrap();
    assert_eq!(store.recordings(&ana).unwrap().len(), 10);
}

#[tokio::test]
async fn an_older_slow_submit_does_not_overwrite_a_newer_one() {
    let store = memory_store();
    let matcher = Arc::new(HoldingMatcher {
        holding: std::sync::atomic::AtomicBool::new(false),
        entered: tokio::sync::Notify::new(),
        release: tokio::sync::Notify::new(),
    });
    let enrolment = Arc::new(Enrolment::new(store.clone(), matcher.clone()));
    let ana = person("ana");
    submit(&enrolment, &ana, recordings_of(100, "heem", 5), 1)
        .await
        .unwrap()
        .unwrap();

    matcher
        .holding
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let older = submit(&enrolment, &ana, recordings_of(200, "heem", 5), 2);
    matcher.entered.notified().await;
    matcher
        .holding
        .store(false, std::sync::atomic::Ordering::SeqCst);
    // Received later, with the same parts. It waits for the older one.
    let newer = submit(&enrolment, &ana, recordings_of(300, "heem", 5), 3);
    matcher.release.notify_one();
    older.await.unwrap().unwrap();
    newer.await.unwrap().unwrap();

    let kept = store.recordings(&ana).unwrap();
    assert_eq!(kept.len(), 10);
    assert!(
        kept.iter()
            .all(|recording| recording.audio[0].samples[0] == 300)
    );
    assert_eq!(
        store.voiceprint(&ana).unwrap().unwrap().data,
        300_i16.to_le_bytes().to_vec()
    );
    assert_eq!(
        store.recorded_voice(&ana).unwrap().recorded_since,
        Some(Timestamp(3))
    );
}

#[test]
fn attempt_rows_are_removed_when_the_attempt_ends_and_numbers_are_not_reused() {
    let database = Database::open_in_memory().unwrap();
    let store = Arc::new(DatabaseVoiceStore::new(database.clone()));
    let rows = || -> i64 {
        database
            .with(|conn| {
                conn.query_row("SELECT COUNT(*) FROM voice_enrolment_attempts", [], |row| {
                    row.get(0)
                })
            })
            .unwrap()
    };
    let enrolment = Enrolment::new(store.clone(), Arc::new(FirstSampleMatcher));
    let ana = person("ana");
    // No runtime here, so a dropped attempt removes its row in place.
    let begin = || enrolment.begin_attempt(&ana, || Timestamp(1)).unwrap();
    let first = begin();
    let second = begin();
    assert_eq!(rows(), 2);
    let stale_number = first.number();
    // A delete makes both stale; ending them removes nothing more.
    enrolment.delete(&ana).unwrap();
    assert_eq!(rows(), 0);
    drop(first);
    drop(second);
    // The next number is higher, so the stale one cannot pass for it.
    let third = begin();
    assert!(third.number() > stale_number + 1);
    assert_eq!(rows(), 1);
    drop(third);
    assert_eq!(rows(), 0);
    // Rows left by a run that stopped are cleared at start-up.
    let abandoned = store.begin_enrolment(&ana).unwrap();
    assert_eq!(rows(), 1);
    let restarted = DatabaseVoiceStore::new(database.clone());
    restarted.clear_abandoned_attempts_at_start_up();
    assert_eq!(rows(), 0);
    assert!(restarted.begin_enrolment(&ana).unwrap() > abandoned);
}

#[tokio::test]
async fn a_delete_received_after_a_submit_wins_even_if_the_submit_runs_later() {
    let (enrolment, store) = service();
    let ana = person("ana");
    // The submit is numbered on receipt, the delete comes next, then the task runs.
    let attempt = enrolment.begin_attempt(&ana, || Timestamp(1)).unwrap();
    enrolment.delete(&ana).unwrap();
    let result = enrolment
        .enrol_attempt(
            &ana,
            attempt,
            &wake_words(),
            recordings_of(100, "heem", 5),
            EnrolmentRequirements::default(),
        )
        .await;
    assert_eq!(result, Err(EnrolmentError::Superseded));
    assert!(store.recordings(&ana).unwrap().is_empty());
    assert!(store.voiceprint(&ana).unwrap().is_none());
}

#[tokio::test]
async fn overlapping_submits_of_different_parts_keep_both() {
    let store = memory_store();
    let matcher = Arc::new(HoldingMatcher {
        holding: std::sync::atomic::AtomicBool::new(false),
        entered: tokio::sync::Notify::new(),
        release: tokio::sync::Notify::new(),
    });
    let enrolment = Arc::new(Enrolment::new(store.clone(), matcher.clone()));
    let ana = person("ana");
    submit(&enrolment, &ana, recordings_of(100, "heem", 5), 1)
        .await
        .unwrap()
        .unwrap();
    let wake_part = |value: i16| -> Vec<EnrolmentRecording> {
        recordings_of(value, "heem", 5)
            .into_iter()
            .take(5)
            .collect()
    };
    let sentence_part = |value: i16| -> Vec<EnrolmentRecording> {
        recordings_of(value, "heem", 0)
            .into_iter()
            .take(1)
            .collect()
    };
    matcher
        .holding
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let first = submit(&enrolment, &ana, wake_part(200), 2);
    matcher.entered.notified().await;
    matcher
        .holding
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let second = submit(&enrolment, &ana, sentence_part(300), 3);
    matcher.release.notify_one();
    first.await.unwrap().unwrap();
    second.await.unwrap().unwrap();
    let kept = store.recordings(&ana).unwrap();
    let audio_of = |kind: RecordingKind| -> Vec<i16> {
        kept.iter()
            .filter(|recording| recording.kind == kind)
            .map(|recording| recording.audio[0].samples[0])
            .collect()
    };
    assert_eq!(audio_of(RecordingKind::Sentence(0)), vec![300]);
    assert_eq!(
        audio_of(RecordingKind::WakeWord("heem".to_string())),
        vec![200; 5]
    );
    assert_eq!(kept.len(), 10);
}

#[tokio::test]
async fn a_submit_of_only_unknown_sentences_is_refused() {
    let (enrolment, store) = service();
    let ana = person("ana");
    enrolment
        .enrol(
            &ana,
            &wake_words(),
            recordings_of(100, "heem", 5),
            EnrolmentRequirements::default(),
            Timestamp(1),
        )
        .await
        .unwrap();
    let result = enrolment
        .enrol(
            &ana,
            &wake_words(),
            vec![EnrolmentRecording {
                kind: RecordingKind::Sentence(99),
                audio: clip(900),
            }],
            EnrolmentRequirements::default(),
            Timestamp(2),
        )
        .await;
    assert_eq!(result, Err(EnrolmentError::NothingSent));
    let kept = store.voiceprint(&ana).unwrap().unwrap();
    assert_eq!(kept.data, 100_i16.to_le_bytes().to_vec());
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
            Timestamp(1),
        )
        .await
        .unwrap();
    let attempt = store.begin_enrolment(&person("ana")).unwrap();
    let based_on = store
        .recordings_with_version(&person("ana"))
        .unwrap()
        .map(|(version, _)| version);
    store
        .save_enrolment(
            &person("ana"),
            attempt,
            based_on,
            recordings_of(100, "heem", 5),
            Voiceprint {
                person: person("ana"),
                data: vec![0],
            },
            Timestamp(1),
            false,
        )
        .unwrap();
    enrolment.remake_voiceprints().await.unwrap();
    assert_eq!(
        enrolment.identify(&clip(100), 0.5).await,
        SpeakerMatch::Person(person("ana"))
    );
}

/// Refuses the recordings of one voice, and counts the voiceprints it makes.
struct OneBrokenVoice(std::sync::atomic::AtomicUsize);

#[async_trait]
impl SpeakerMatcher for OneBrokenVoice {
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        if first_sample(&recordings[0]) == 100 {
            return Err(PortError::refused("broken"));
        }
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let made = FirstSampleMatcher.enrol(person, recordings).await?;
        Ok(Voiceprint {
            data: [b"new", made.data.as_slice()].concat(),
            ..made
        })
    }

    async fn identify(
        &self,
        _utterance: &[AudioFrame],
        _enrolled: &[Voiceprint],
        _strictness: f32,
    ) -> Result<SpeakerMatch, PortError> {
        Ok(SpeakerMatch::Unrecognised)
    }

    fn can_compare(&self, voiceprint: &Voiceprint) -> bool {
        voiceprint.data.starts_with(b"new")
    }
}

#[tokio::test]
async fn a_broken_recording_does_not_keep_the_others_from_a_new_voiceprint() {
    let store = memory_store();
    let before = Enrolment::new(store.clone(), Arc::new(FirstSampleMatcher));
    for (name, voice) in [("ana", 100), ("bo", 200), ("cy", 300)] {
        before
            .enrol(
                &person(name),
                &wake_words(),
                recordings_of(voice, "heem", 5),
                EnrolmentRequirements::default(),
                Timestamp(1),
            )
            .await
            .unwrap();
    }
    let matcher = Arc::new(OneBrokenVoice(Default::default()));
    let after = Enrolment::new(store.clone(), matcher.clone());
    // At the second start only the broken one is tried again.
    for _ in 0..2 {
        assert_eq!(after.remake_voiceprints().await.unwrap(), 1);
        for name in ["bo", "cy"] {
            let made = store.voiceprint(&person(name)).unwrap().unwrap();
            assert!(matcher.can_compare(&made), "{name}");
        }
    }
    assert_eq!(matcher.0.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert_eq!(store.recordings(&person("ana")).unwrap().len(), 10);
}

/// Scores by the share of frames of each voice.
struct ShareOfFrames;

#[async_trait]
impl SpeakerMatcher for ShareOfFrames {
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        FirstSampleMatcher.enrol(person, recordings).await
    }

    async fn identify(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        strictness: f32,
    ) -> Result<SpeakerMatch, PortError> {
        let scored = self
            .identify_with_score(utterance, enrolled, strictness)
            .await?;
        Ok(scored.matched)
    }

    async fn identify_with_score(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        strictness: f32,
    ) -> Result<ScoredMatch, PortError> {
        let share = |voice: &[u8]| {
            let of_voice = utterance
                .iter()
                .filter(|frame| frame.samples[0].to_le_bytes() == voice);
            of_voice.count() as f32 / utterance.len() as f32
        };
        let mut scores: Vec<(PersonId, f32)> = enrolled
            .iter()
            .map(|voiceprint| (voiceprint.person.clone(), share(&voiceprint.data)))
            .collect();
        scores.sort_by(|a, b| b.1.total_cmp(&a.1));
        let matched = match scores.first() {
            Some((person, score)) if *score >= strictness => SpeakerMatch::Person(person.clone()),
            _ => SpeakerMatch::Unrecognised,
        };
        Ok(ScoredMatch { matched, scores })
    }
}

#[tokio::test]
async fn a_request_of_another_voice_after_somebodys_wake_word_is_not_theirs() {
    let said = |voice: i16, frames: usize| {
        vec![
            AudioFrame {
                samples: vec![voice; 4],
            };
            frames
        ]
    };
    for bo_is_recorded in [false, true] {
        let enrolment = Enrolment::new(memory_store(), Arc::new(ShareOfFrames));
        // Both are as loud.
        for (name, voice) in [("ana", 100), ("bo", -100)] {
            if name == "bo" && !bo_is_recorded {
                continue;
            }
            enrolment
                .enrol(
                    &person(name),
                    &wake_words(),
                    recordings_of(voice, "heem", 5),
                    EnrolmentRequirements::default(),
                    Timestamp(1),
                )
                .await
                .unwrap();
        }
        // Most of the joined sound is Ana's in both.
        let anas_wake_word = said(100, 80);
        let request = async |voice| {
            let after_a_pause = enrolment
                .identify_request(&anas_wake_word, &said(voice, 40), 0.0, 0.6)
                .await;
            // The same in one breath, where the text says how much is the wake word.
            let together = [anas_wake_word.clone(), said(voice, 40)].concat();
            let in_one_breath = enrolment
                .identify_request(&[], &together, 80.0 / 120.0, 0.6)
                .await;
            assert_eq!(after_a_pause.matched, in_one_breath.matched);
            after_a_pause.matched
        };
        assert_eq!(request(100).await, SpeakerMatch::Person(person("ana")));
        assert_eq!(request(-100).await, SpeakerMatch::Unrecognised);
    }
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
            Timestamp(1),
        )
        .await;
    assert_eq!(
        result,
        Err(EnrolmentError::TooFewSentenceRecordings { have: 2, need: 5 })
    );
}

#[test]
fn stale_voiceprint_is_not_saved_after_delete_or_new_enrolment() {
    let store = memory_store();
    let ana = person("ana");
    let voiceprint = Voiceprint {
        person: ana.clone(),
        data: vec![1],
    };
    let attempt = store.begin_enrolment(&ana).unwrap();
    store
        .save_enrolment(
            &ana,
            attempt,
            None,
            recordings_of(100, "heem", 5),
            voiceprint.clone(),
            Timestamp(1),
            false,
        )
        .unwrap();
    let (version, _) = store.recordings_with_version(&ana).unwrap().unwrap();
    store.delete_person(&ana).unwrap();
    assert!(
        !store
            .save_voiceprint_if_enrolment(version, voiceprint.clone())
            .unwrap()
    );
    assert!(store.voiceprint(&ana).unwrap().is_none());

    let attempt = store.begin_enrolment(&ana).unwrap();
    store
        .save_enrolment(
            &ana,
            attempt,
            None,
            recordings_of(100, "heem", 5),
            voiceprint.clone(),
            Timestamp(1),
            false,
        )
        .unwrap();
    assert!(
        !store
            .save_voiceprint_if_enrolment(version, voiceprint.clone())
            .unwrap()
    );
    let (current, _) = store.recordings_with_version(&ana).unwrap().unwrap();
    assert!(
        store
            .save_voiceprint_if_enrolment(current, voiceprint)
            .unwrap()
    );
}

fn report(snippet: Option<Vec<AudioFrame>>) -> WrongMatchReport {
    WrongMatchReport {
        at: Timestamp(1_000),
        device: DeviceId("kitchen".to_string()),
        assistant: AssistantId("heem".to_string()),
        matched_person: person("ana"),
        report_method: ReportedBy::Touch,
        matched_utterance: snippet,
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
            Timestamp(1),
        )
        .await
        .unwrap();
    let before = store.voiceprints().unwrap();

    let server_clock = Arc::new(FakeClock::new(Timestamp(1_000)));
    let log = Arc::new(DatabaseWrongMatchLog::new(
        Database::open_in_memory().unwrap(),
        server_clock.clone(),
    ));
    let notices = Arc::new(RecordingAdminNotices::new());
    let reporter = WrongMatchReporter::new(log.clone(), notices.clone(), server_clock);

    // The report carries a device time far from the server's: it is ignored.
    let mut wrong_clock = report(Some(clip(7)));
    wrong_clock.at = Timestamp(999_999_999);
    let kept = reporter.report_wrong_match(wrong_clock, true).unwrap();
    let dropped = reporter
        .report_wrong_match(report(Some(clip(7))), false)
        .unwrap();

    assert_eq!(kept, SpeakerMatch::Unrecognised);
    assert_eq!(dropped, SpeakerMatch::Unrecognised);
    let entries = log.reports().unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].1.snippet_sent);
    assert!(!entries[1].1.snippet_sent);
    assert_eq!(entries[0].1.matched_utterance, Some(clip(7)));
    assert_eq!(entries[1].1.matched_utterance, None);
    let sent = notices.sent();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].report, entries[0].0);
    assert_eq!(sent[1].report, entries[1].0);
    assert_eq!(
        entries[0].1.snippet_kept_until,
        Some(Timestamp(1_000 + SNIPPET_KEEP_MILLISECONDS))
    );
    assert_eq!(entries[1].1.snippet_kept_until, None);
    assert_eq!(store.voiceprints().unwrap(), before);
}

#[tokio::test]
async fn voices_and_reports_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("heem.db");
    let t0 = 1_000;
    let t1 = t0 + 1_000;
    let clock = Arc::new(FakeClock::new(Timestamp(t0)));

    // First run: enrol A and B, make two reports with snippets.
    {
        let db = Database::open(&path).unwrap();
        let store = Arc::new(DatabaseVoiceStore::new(db.clone()));
        let enrolment = Enrolment::new(store, Arc::new(FirstSampleMatcher));
        for (name, value) in [("ana", 100), ("ben", 200)] {
            enrolment
                .enrol(
                    &person(name),
                    &wake_words(),
                    recordings_of(value, "heem", 5),
                    EnrolmentRequirements::default(),
                    Timestamp(1),
                )
                .await
                .unwrap();
        }
        let log = Arc::new(DatabaseWrongMatchLog::new(db, clock.clone()));
        let reporter =
            WrongMatchReporter::new(log, Arc::new(RecordingAdminNotices::new()), clock.clone());
        for at in [t0, t1] {
            let mut wrong = report(Some(clip(7)));
            wrong.at = Timestamp(at);
            clock.set(Timestamp(at));
            reporter.report_wrong_match(wrong, true).unwrap();
        }
    }

    // Second run: everything is still there.
    {
        let db = Database::open(&path).unwrap();
        let store = Arc::new(DatabaseVoiceStore::new(db.clone()));
        let enrolment = Enrolment::new(store, Arc::new(FirstSampleMatcher));
        let log = DatabaseWrongMatchLog::new(db, clock.clone());
        assert_eq!(
            enrolment.identify(&clip(100), 0.5).await,
            SpeakerMatch::Person(person("ana"))
        );
        let reports = log.reports().unwrap();
        assert_eq!(reports.len(), 2);
        assert!(reports.iter().all(|(_, r)| r.matched_utterance.is_some()));

        // The clock passes 30 days after the first report, with no new report:
        // the read itself leaves the old snippet out.
        clock.set(Timestamp(t0 + SNIPPET_KEEP_MILLISECONDS));
        let reports = log.reports().unwrap();
        assert_eq!(reports.len(), 2);
        assert_eq!(reports[0].1.matched_utterance, None);
        assert!(reports[1].1.matched_utterance.is_some());

        enrolment.delete(&person("ana")).unwrap();
    }

    // Third run: A is gone, B is not.
    {
        let db = Database::open(&path).unwrap();
        let store = Arc::new(DatabaseVoiceStore::new(db));
        let enrolment = Enrolment::new(store.clone(), Arc::new(FirstSampleMatcher));
        assert!(store.recordings(&person("ana")).unwrap().is_empty());
        assert!(store.voiceprint(&person("ana")).unwrap().is_none());
        assert_ne!(
            enrolment.identify(&clip(100), 0.5).await,
            SpeakerMatch::Person(person("ana"))
        );
        assert_eq!(
            enrolment.identify(&clip(200), 0.5).await,
            SpeakerMatch::Person(person("ben"))
        );
    }
}
