use std::sync::{Arc, Mutex};

use futures::StreamExt;
use heem_core::fakes::{FakeClock, FakeSpeakerMatcher, FakeWakeWord};
use heem_core::ports::boxed;
use heem_core::ports::speaker_match::SpeakerMatch;
use heem_core::ports::wake_word::{WakeDetection, WakePhrase, WakeWord};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

use super::*;
use crate::db::Database;

fn device(name: &str) -> DeviceId {
    DeviceId(name.to_string())
}

fn person() -> PersonId {
    PersonId("alex".to_string())
}

/// A log that keeps every entry, for the tests.
struct RecordingLog {
    entries: Mutex<Vec<SummoningLogEntry>>,
}

impl RecordingLog {
    fn new() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
        }
    }

    fn entries(&self) -> Vec<SummoningLogEntry> {
        self.entries.lock().unwrap().clone()
    }
}

impl SummoningLog for RecordingLog {
    fn record(&self, entry: SummoningLogEntry) {
        self.entries.lock().unwrap().push(entry);
    }
}

fn setup() -> (Summoner, Arc<FakeClock>, Arc<RecordingLog>) {
    let clock = Arc::new(FakeClock::new(Timestamp(0)));
    let log = Arc::new(RecordingLog::new());
    let summoner = Summoner::new(
        SummoningSettings::default(),
        clock.clone(),
        log.clone(),
        Box::new(HeardBest),
    );
    (summoner, clock, log)
}

async fn hear_wake(score: f32) -> WakeDetection {
    let phrase = WakePhrase {
        assistant: AssistantId("heem".to_string()),
        spellings: vec!["hey heem".to_string()],
    };
    let audio = boxed(futures::stream::iter(vec![AudioFrame::silence(); 4]));
    let mut detections = FakeWakeWord::new(2, score)
        .watch(vec![phrase], 0.5, audio)
        .await
        .unwrap();
    detections.next().await.unwrap()
}

fn wake(assistant: &str, score: f32) -> WakeDetection {
    WakeDetection {
        assistant: AssistantId(assistant.to_string()),
        phrase: "hey heem".to_string(),
        score,
        at_sample: 0,
    }
}

fn heem() -> AssistantId {
    AssistantId("heem".to_string())
}

fn no_guests() -> GuestPolicy {
    GuestPolicy {
        guest_assistant: false,
        guests_allowed_on_device: true,
        guests_allowed_in_household: true,
    }
}

fn guests() -> GuestPolicy {
    GuestPolicy {
        guest_assistant: true,
        ..no_guests()
    }
}

#[tokio::test]
async fn two_devices_hear_one_request_one_answers_and_it_is_logged() {
    let (mut summoner, clock, log) = setup();
    let (kitchen, hall) = (device("kitchen"), device("hall"));
    summoner.on_wake(&kitchen, hear_wake(0.9).await);
    summoner.on_wake(&hall, hear_wake(0.6).await);
    assert_eq!(summoner.state(&kitchen), SummoningState::ChoosingDevice);

    clock.advance(200);
    summoner.tick();
    assert_eq!(summoner.state(&kitchen), SummoningState::Listening);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);

    let matched = identify_speaker(
        &FakeSpeakerMatcher::new(SpeakerMatch::Person(person())),
        &[AudioFrame::silence()],
        &[],
        0.5,
    )
    .await;
    summoner.on_speaker(&kitchen, matched, &no_guests());
    assert_eq!(summoner.speaker(&kitchen), Some(&Speaker::Person(person())));
    summoner.on_request_end(&kitchen, true);
    assert_eq!(summoner.state(&kitchen), SummoningState::Thinking);

    // The hall did not hear a request, so no conversation opens there.
    for _ in 0..4 {
        clock.advance(10_000);
        summoner.tick();
    }
    assert!(!summoner.conversation_open(&hall));

    let entries = log.entries();
    assert!(
        !entries
            .iter()
            .any(|e| e.device == hall && e.reason == SummoningReason::ConversationClosed)
    );
    assert!(entries.iter().any(|e| e.device == hall
        && e.from_state == SummoningState::ChoosingDevice
        && e.to_state == SummoningState::Idle
        && e.reason
            == SummoningReason::AnotherDeviceAnswered {
                answering_device: kitchen.clone()
            }));
    assert!(entries.iter().any(|e| e.device == kitchen
        && e.from_state == SummoningState::ChoosingDevice
        && e.to_state == SummoningState::Listening
        && matches!(e.reason, SummoningReason::PickedHeardBest { .. })));
}

#[tokio::test]
async fn unrecognised_voice_is_refused_without_guest_policy() {
    let (mut summoner, clock, _log) = setup();
    let (kitchen, hall) = (device("kitchen"), device("hall"));

    summoner.on_wake(&kitchen, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_speaker(&kitchen, SpeakerMatch::Unrecognised, &no_guests());
    assert_eq!(summoner.state(&kitchen), SummoningState::Refusing);
    summoner.on_refusal_spoken(&kitchen);
    assert_eq!(summoner.state(&kitchen), SummoningState::Idle);

    summoner.on_wake(&hall, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &guests());
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Guest));
}

#[tokio::test]
async fn follow_up_opens_after_keep_listening_and_times_out() {
    let (mut summoner, clock, log) = setup();
    let kitchen = device("kitchen");

    summoner.on_typed(&kitchen, heem(), Speaker::Person(person()));
    summoner.on_answer_ready(&kitchen, &no_guests());
    summoner.on_speaking_done(&kitchen, true);
    assert_eq!(summoner.state(&kitchen), SummoningState::FollowUp);
    clock.advance(8_000);
    summoner.tick();
    assert_eq!(summoner.state(&kitchen), SummoningState::Idle);
    assert!(
        log.entries()
            .iter()
            .any(|e| e.reason == SummoningReason::FollowUpTimedOut)
    );

    summoner.on_typed(&kitchen, heem(), Speaker::Person(person()));
    summoner.on_answer_ready(&kitchen, &no_guests());
    summoner.on_speaking_done(&kitchen, true);
    clock.advance(1_000);
    summoner.on_speech(&kitchen);
    assert_eq!(summoner.state(&kitchen), SummoningState::Listening);
    summoner.on_speaker(&kitchen, SpeakerMatch::Unrecognised, &no_guests());
    assert_eq!(summoner.state(&kitchen), SummoningState::Listening);
    assert_eq!(summoner.speaker(&kitchen), Some(&Speaker::Person(person())));
    summoner.on_request_end(&kitchen, false);
    // The empty follow-up logs the same reason as the window that ran out.
    assert_eq!(
        log.entries()
            .iter()
            .filter(|e| e.reason == SummoningReason::FollowUpTimedOut)
            .count(),
        2
    );
}

#[tokio::test]
async fn a_question_keeps_the_time_it_had_when_a_refused_voice_began_to_speak() {
    let (mut summoner, clock, _log) = setup();
    let kitchen = device("kitchen");
    summoner.on_typed(&kitchen, heem(), Speaker::Person(person()));
    summoner.on_answer_ready(&kitchen, &no_guests());
    summoner.on_speaking_done(&kitchen, true);
    // A stranger begins at 6 of the 8 seconds, and is heard after the time was over.
    clock.advance(6_000);
    summoner.on_speech_began(&kitchen);
    clock.advance(2_500);
    summoner.on_wake(&kitchen, hear_wake(0.9).await);
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&kitchen, true);
    summoner.on_speaker(&kitchen, SpeakerMatch::Unrecognised, &no_guests());
    clock.advance(3_000);
    summoner.on_refusal_spoken(&kitchen);
    assert_eq!(summoner.state(&kitchen), SummoningState::FollowUp);
    clock.advance(1_900);
    summoner.tick();
    assert_eq!(summoner.state(&kitchen), SummoningState::FollowUp);
    clock.advance(100);
    summoner.tick();
    assert_eq!(summoner.state(&kitchen), SummoningState::Idle);
}

#[tokio::test]
async fn nothing_said_is_a_false_wake() {
    let (mut summoner, clock, log) = setup();
    let kitchen = device("kitchen");
    summoner.on_wake(&kitchen, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&kitchen, false);
    assert_eq!(summoner.state(&kitchen), SummoningState::Idle);
    assert!(
        log.entries()
            .iter()
            .any(|e| e.reason == SummoningReason::FalseWake)
    );
}

#[tokio::test]
async fn speaker_result_after_the_request_ended_refuses_an_unrecognised_voice() {
    let (mut summoner, clock, _log) = setup();
    let kitchen = device("kitchen");
    summoner.on_wake(&kitchen, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&kitchen, true);
    assert_eq!(summoner.state(&kitchen), SummoningState::Thinking);
    summoner.on_speaker(&kitchen, SpeakerMatch::Unrecognised, &no_guests());
    assert_eq!(summoner.state(&kitchen), SummoningState::Refusing);
}

#[tokio::test]
async fn answer_waits_for_a_late_speaker() {
    let (mut summoner, clock, log) = setup();
    let kitchen = device("kitchen");
    summoner.on_wake(&kitchen, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&kitchen, true);
    summoner.on_answer_ready(&kitchen, &no_guests());
    assert_eq!(summoner.state(&kitchen), SummoningState::Thinking);
    assert!(
        log.entries()
            .iter()
            .any(|e| e.reason == SummoningReason::AnswerWaitsForSpeaker)
    );
    summoner.on_speaker(&kitchen, SpeakerMatch::Person(person()), &no_guests());
    assert_eq!(summoner.state(&kitchen), SummoningState::Speaking);
}

#[test]
fn the_words_of_a_near_miss_are_forgotten_and_its_score_stays() {
    let database = Database::open_in_memory().unwrap();
    let log = SqliteSummoningLog::new(database.clone());
    for at in [10, 1_000] {
        log.record(SummoningLogEntry {
            at: Timestamp(at),
            device: device("hall"),
            assistant: Some(heem()),
            person: None,
            from_state: SummoningState::Idle,
            to_state: SummoningState::Idle,
            reason: SummoningReason::WakeWordNearlyHeard,
            score: Some(DecisionScore {
                score: 0.799,
                needed: 0.8,
                heard_words: Some("hey ham".into()),
            }),
        });
    }
    assert_eq!(
        log.forget_heard_words_before(Timestamp(100), 10).unwrap(),
        1
    );
    let kept: Vec<(i64, i64, Option<String>)> = database
        .with(|connection| {
            connection
                .prepare(
                    "SELECT score_percent, needed_percent, heard_words
                     FROM summoning_decision_scores ORDER BY decision_id",
                )?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect()
        })
        .unwrap();
    assert_eq!(kept, [(79, 80, None), (79, 80, Some("hey ham".into()))]);
}

#[test]
fn sqlite_log_stores_a_decision_and_reads_it_back() {
    let log = SqliteSummoningLog::new(Database::open_in_memory().unwrap());
    log.record(SummoningLogEntry {
        at: Timestamp(42),
        device: device("hall"),
        assistant: Some(heem()),
        person: None,
        from_state: SummoningState::ChoosingDevice,
        to_state: SummoningState::Idle,
        reason: SummoningReason::AnotherDeviceAnswered {
            answering_device: device("kitchen"),
        },
        score: None,
    });
    let stored = log.recent_for_device(&device("hall"), 10).unwrap();
    assert_eq!(
        stored,
        vec![StoredDecision {
            decided_at: Timestamp(42),
            device: device("hall"),
            assistant: Some(heem()),
            person: None,
            from_state: "choosing_device".to_string(),
            to_state: "idle".to_string(),
            reason_code: "another_device_answered".to_string(),
            reason_text: "another device answered".to_string(),
        }]
    );
    assert!(
        log.recent_for_device(&device("kitchen"), 10)
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn answer_that_waits_too_long_for_the_speaker_refuses_the_voice() {
    let (mut summoner, clock, log) = setup();
    let kitchen = device("kitchen");
    summoner.on_wake(&kitchen, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&kitchen, true);
    summoner.on_answer_ready(&kitchen, &no_guests());
    clock.advance(1_999);
    summoner.tick();
    assert_eq!(summoner.state(&kitchen), SummoningState::Thinking);
    clock.advance(1);
    summoner.tick();
    assert_eq!(summoner.state(&kitchen), SummoningState::Refusing);
    let reasons: Vec<SummoningReason> = log.entries().into_iter().map(|e| e.reason).collect();
    assert!(reasons.contains(&SummoningReason::SpeakerMatchTimedOut));
    assert!(reasons.contains(&SummoningReason::UnrecognisedRefused));
}

#[test]
fn false_wake_opens_no_conversation() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    summoner.on_wake(&hall, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&hall, false);
    assert!(!summoner.conversation_open(&hall));
}

#[test]
fn a_conversation_stays_open_until_the_long_silence_of_the_device() {
    let (mut summoner, clock, log) = setup();
    let hall = device("hall");
    open_conversation_on(&mut summoner, &clock, &hall);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    clock.advance(29_999);
    summoner.tick();
    assert!(summoner.conversation_open(&hall));
    assert!(summoner.take_closed().is_empty());
    clock.advance(1);
    summoner.tick();
    assert!(!summoner.conversation_open(&hall));
    assert_eq!(summoner.take_closed(), std::slice::from_ref(&hall));
    assert_eq!(
        log.entries().last().unwrap().reason,
        SummoningReason::ConversationClosed
    );

    summoner.set_conversation_rules(
        &hall,
        ConversationRules {
            silence_ms: 90_000,
            ..ConversationRules::default()
        },
    );
    open_conversation_on(&mut summoner, &clock, &hall);
    clock.advance(89_999);
    summoner.tick();
    assert!(summoner.conversation_open(&hall));
    clock.advance(1);
    summoner.tick();
    assert!(!summoner.conversation_open(&hall));
}

/// The device listens on after each answer.
fn make_continuous(summoner: &mut Summoner, device: &DeviceId) {
    summoner.set_conversation_rules(
        device,
        ConversationRules {
            mode: ConversationMode::Continuous,
            ..ConversationRules::default()
        },
    );
}

#[test]
fn a_continuous_conversation_matches_every_new_voice_again() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    make_continuous(&mut summoner, &hall);
    open_conversation_on(&mut summoner, &clock, &hall);
    let conversation = summoner.open_conversation_serial(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);
    assert_eq!(summoner.speaker(&hall), None);

    // Another voice, with no wake word: a guest, with nothing of the first person's.
    clock.advance(20_000);
    summoner.tick();
    summoner.on_speech(&hall);
    assert_eq!(summoner.speaker(&hall), None);
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &guests());
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Guest));
    summoner.on_answer_ready(&hall, &guests());
    summoner.on_speaking_done(&hall, false);

    // A voice that may not be a guest is refused, and the conversation goes on.
    summoner.on_speech(&hall);
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &no_guests());
    assert_eq!(summoner.state(&hall), SummoningState::Refusing);
    summoner.on_refusal_spoken(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);
    assert_eq!(summoner.open_conversation_serial(&hall), conversation);

    // The person who comes back is recognised again.
    summoner.on_speech(&hall);
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &no_guests());
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Person(person())));
}

#[test]
fn a_reported_wrong_match_holds_for_the_whole_continuous_conversation() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    make_continuous(&mut summoner, &hall);
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.on_wrong_match(&hall);
    for _ in 0..2 {
        clock.advance(25_000);
        summoner.tick();
        summoner.on_speech(&hall);
        summoner.on_request_end(&hall, true);
        summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &guests());
        assert_eq!(summoner.speaker(&hall), Some(&Speaker::Guest));
        summoner.on_answer_ready(&hall, &guests());
        summoner.on_speaking_done(&hall, false);
    }
    // Only a new conversation recognises them again.
    clock.advance(30_000);
    summoner.tick();
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    open_conversation_on(&mut summoner, &clock, &hall);
}

#[test]
fn stop_over_an_answer_ends_the_listening_on_somebodys_own_computer() {
    for is_own_computer in [true, false] {
        let (mut summoner, clock, _log) = setup();
        let desk = device("desk");
        summoner.set_conversation_rules(
            &desk,
            ConversationRules {
                mode: ConversationMode::Continuous,
                is_own_computer,
                ..ConversationRules::default()
            },
        );
        open_conversation_on(&mut summoner, &clock, &desk);
        summoner.on_speech(&desk);
        summoner.on_speaker(&desk, SpeakerMatch::Person(person()), &no_guests());
        summoner.on_request_end(&desk, true);
        summoner.on_answer_ready(&desk, &no_guests());
        summoner.on_stop_word(&desk);
        // Elsewhere only the answer is cut (decision 2223).
        let after = if is_own_computer {
            SummoningState::Idle
        } else {
            SummoningState::FollowUp
        };
        assert_eq!(summoner.state(&desk), after);
        assert_eq!(summoner.conversation_open(&desk), !is_own_computer);
    }
}

#[test]
fn a_continuous_conversation_ends_by_silence_by_goodbye_or_by_stop() {
    let (mut summoner, clock, log) = setup();
    let hall = device("hall");
    make_continuous(&mut summoner, &hall);

    // A card in use, and a sentence that begins in time, are no silence.
    open_conversation_on(&mut summoner, &clock, &hall);
    clock.advance(29_000);
    summoner.on_card_in_use(&hall);
    clock.advance(29_000);
    summoner.on_speech_began(&hall);
    clock.advance(29_000);
    summoner.tick();
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);
    clock.advance(1_000);
    summoner.on_speech_without_words(&hall);
    summoner.tick();
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(!summoner.conversation_open(&hall));

    // An answer with `[[end]]`.
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.on_speech(&hall);
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &no_guests());
    summoner.on_request_end(&hall, true);
    summoner.on_answer_ready(&hall, &no_guests());
    summoner.on_conversation_ended(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(!summoner.conversation_open(&hall));
    assert_eq!(
        log.entries().last().unwrap().reason,
        SummoningReason::ConversationEnded
    );

    // "Stop" over an answer cuts it. Said to a device that listens, it ends.
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.on_speech(&hall);
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &no_guests());
    summoner.on_request_end(&hall, true);
    summoner.on_answer_ready(&hall, &no_guests());
    summoner.on_stop_word(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);
    summoner.on_stop_word(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert_eq!(summoner.take_closed().len(), 3);
}

#[test]
fn a_removed_person_is_no_speaker_in_any_open_conversation() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    let kitchen = device("kitchen");
    let bo = Speaker::Person(PersonId("bo".to_string()));
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.on_typed(&kitchen, heem(), bo.clone());
    summoner.take_closed();

    assert_eq!(
        summoner.on_person_removed(&person()),
        std::slice::from_ref(&hall)
    );
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert_eq!(summoner.speaker(&hall), None);
    assert!(!summoner.conversation_open(&hall));
    assert_eq!(summoner.take_closed(), std::slice::from_ref(&hall));
    // The conversation of somebody else goes on.
    assert_eq!(summoner.speaker(&kitchen), Some(&bo));
    // Nothing of them is left to find.
    assert!(summoner.on_person_removed(&person()).is_empty());
}

#[test]
fn speech_without_a_wake_word_on_an_idle_device_is_not_logged() {
    let (mut summoner, _clock, log) = setup();
    let hall = device("hall");
    summoner.on_speech_began(&hall);
    summoner.on_speech(&hall);
    summoner.on_speech_without_words(&hall);
    summoner.on_stop_word(&hall);
    summoner.on_snooze_word(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(log.entries().is_empty());
}

#[test]
fn a_voice_that_is_refused_does_not_keep_the_conversation_open() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    make_continuous(&mut summoner, &hall);
    open_conversation_on(&mut summoner, &clock, &hall);
    clock.advance(29_000);
    summoner.on_speech_began(&hall);
    summoner.on_speech(&hall);
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &no_guests());
    clock.advance(1_000);
    summoner.on_refusal_spoken(&hall);
    summoner.tick();
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(!summoner.conversation_open(&hall));
}

/// A turn of a conversation that listens on, answered with a question or not.
fn turn(
    summoner: &mut Summoner,
    hall: &DeviceId,
    matched: SpeakerMatch,
    asks: bool,
) -> Option<Speaker> {
    summoner.on_speech(hall);
    summoner.on_request_end(hall, true);
    summoner.on_speaker(hall, matched, &guests());
    let speaker = summoner.speaker(hall).cloned();
    summoner.on_answer_ready(hall, &guests());
    summoner.on_speaking_done(hall, asks);
    speaker
}

#[test]
fn three_turns_in_a_row_from_unknown_voices_end_a_continuous_conversation() {
    let (mut summoner, clock, log) = setup();
    let hall = device("hall");
    make_continuous(&mut summoner, &hall);
    open_conversation_on(&mut summoner, &clock, &hall);
    let unknown = SpeakerMatch::Unrecognised;
    turn(&mut summoner, &hall, unknown.clone(), false);
    turn(&mut summoner, &hall, unknown.clone(), false);
    // A person who is recognised starts the count again.
    turn(&mut summoner, &hall, SpeakerMatch::Person(person()), true);
    // A television that answers the questions counts too, though it speaks for the person.
    turn(&mut summoner, &hall, unknown.clone(), true);
    turn(&mut summoner, &hall, unknown.clone(), true);
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);
    turn(&mut summoner, &hall, unknown, true);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(!summoner.conversation_open(&hall));
    assert_eq!(
        log.entries().last().unwrap().reason,
        SummoningReason::UnknownVoicesOnly
    );
}

#[test]
fn a_television_that_talks_over_every_answer_ends_a_continuous_conversation() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    make_continuous(&mut summoner, &hall);
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.on_speech(&hall);
    for _ in 0..3 {
        assert_eq!(summoner.state(&hall), SummoningState::Listening);
        summoner.on_request_end(&hall, true);
        summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &guests());
        summoner.on_answer_ready(&hall, &guests());
        summoner.on_talked_over(&hall);
    }
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(!summoner.conversation_open(&hall));
}

#[test]
fn the_follow_up_of_an_announcement_matches_the_voice_and_keeps_the_limits() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    make_continuous(&mut summoner, &hall);
    summoner.on_notification_spoken(&hall, heem());
    // The follow-up of an announcement is nobody's: whoever speaks is matched.
    summoner.on_speech(&hall);
    assert!(summoner.voice_is_checked(&hall));
    assert_eq!(summoner.speaker(&hall), None);
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &guests());
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Guest));
    summoner.on_answer_ready(&hall, &guests());
    summoner.on_speaking_done(&hall, false);
    // That was the first of three turns.
    turn(&mut summoner, &hall, SpeakerMatch::Unrecognised, false);
    assert!(summoner.conversation_open(&hall));
    turn(&mut summoner, &hall, SpeakerMatch::Unrecognised, false);
    assert!(!summoner.conversation_open(&hall));

    // Nobody answers the next one: the silence closes what it opened.
    summoner.on_notification_spoken(&hall, heem());
    clock.advance(30_000);
    summoner.tick();
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(!summoner.conversation_open(&hall));
}

#[test]
fn only_a_question_to_the_one_who_started_is_answered_with_their_rights_by_another_voice() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    let sam = || SpeakerMatch::Person(PersonId("sam".to_string()));
    make_continuous(&mut summoner, &hall);
    // Alex starts, Sam joins and is asked something: an unknown voice answers as a guest.
    open_conversation_on(&mut summoner, &clock, &hall);
    turn(&mut summoner, &hall, sam(), true);
    let answered = turn(&mut summoner, &hall, SpeakerMatch::Unrecognised, false);
    assert_eq!(answered, Some(Speaker::Guest));
    // Alex, who started, is asked: whoever answers speaks for Alex.
    turn(&mut summoner, &hall, SpeakerMatch::Person(person()), true);
    let answered = turn(&mut summoner, &hall, SpeakerMatch::Unrecognised, false);
    assert_eq!(answered, Some(Speaker::Person(person())));

    // The same holds for a voice that talks over Sam's answer.
    summoner.on_speech(&hall);
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, sam(), &guests());
    summoner.on_answer_ready(&hall, &guests());
    summoner.on_talked_over(&hall);
    assert_eq!(summoner.speaker(&hall), None);
}

#[test]
fn a_sentence_longer_than_the_silence_is_heard_to_its_end() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    summoner.set_conversation_rules(
        &hall,
        ConversationRules {
            mode: ConversationMode::Continuous,
            silence_ms: 5_000,
            ..ConversationRules::default()
        },
    );
    open_conversation_on(&mut summoner, &clock, &hall);
    clock.advance(4_000);
    summoner.on_speech_began(&hall);
    clock.advance(20_000);
    summoner.tick();
    summoner.on_speech(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Listening);

    // Sound without words is no reason to stay open once it is over.
    summoner.on_request_end(&hall, false);
    summoner.on_speech_began(&hall);
    summoner.tick();
    assert!(summoner.conversation_open(&hall));
    summoner.on_speech_without_words(&hall);
    summoner.tick();
    assert!(!summoner.conversation_open(&hall));
}

#[test]
fn a_mute_ends_with_the_conversation_and_an_unmute_starts_the_silence_again() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.set_muted(&hall, true);
    clock.advance(600_000);
    summoner.tick();
    assert!(summoner.conversation_open(&hall));
    summoner.set_muted(&hall, false);
    clock.advance(29_999);
    summoner.tick();
    assert!(summoner.conversation_open(&hall));
    clock.advance(1);
    summoner.tick();
    assert!(!summoner.conversation_open(&hall));

    make_continuous(&mut summoner, &hall);
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.set_muted(&hall, true);
    summoner.on_stop_word(&hall);
    assert!(!summoner.muted(&hall));
}

#[test]
fn a_question_in_a_continuous_conversation_is_answered_for_the_person_it_was_asked() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    make_continuous(&mut summoner, &hall);
    let ask = |summoner: &mut Summoner| {
        summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &no_guests());
        summoner.on_request_end(&hall, true);
        summoner.on_answer_ready(&hall, &no_guests());
        summoner.on_speaking_done(&hall, true);
    };
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.on_speech(&hall);
    ask(&mut summoner);
    summoner.on_speech(&hall);
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Person(person())));
    ask(&mut summoner);
    // Once the time to answer is over, the device listens on to anyone.
    clock.advance(8_000);
    summoner.tick();
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);
    summoner.on_speech(&hall);
    assert_eq!(summoner.speaker(&hall), None);
}

#[test]
fn a_held_key_does_not_leave_the_device_listening() {
    let (mut summoner, _clock, _log) = setup();
    let hall = device("hall");
    make_continuous(&mut summoner, &hall);
    summoner.on_push_to_talk_pressed(&hall, heem());
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &no_guests());
    summoner.on_request_end(&hall, true);
    summoner.on_answer_ready(&hall, &no_guests());
    summoner.on_speaking_done(&hall, false);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(summoner.conversation_open(&hall));
}

#[test]
fn a_refused_request_closes_its_conversation() {
    let (mut summoner, clock, log) = setup();
    let hall = device("hall");
    summoner.on_wake(&hall, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &no_guests());
    assert_eq!(summoner.state(&hall), SummoningState::Refusing);
    assert!(!summoner.conversation_open(&hall));

    summoner.on_refusal_spoken(&hall);
    clock.advance(30_000);
    summoner.tick();
    assert!(
        !log.entries()
            .iter()
            .any(|e| e.reason == SummoningReason::ConversationClosed)
    );
    // The device showed the refusal: it is told that this is over.
    assert_eq!(summoner.take_closed(), [hall]);
}

#[test]
fn a_closed_connection_ends_any_state_in_idle_and_logs_it_once() {
    let (mut summoner, clock, log) = setup();
    let hall = device("hall");
    // Already Idle: nothing changes, nothing is logged.
    summoner.on_connection_closed(&hall);
    assert!(log.entries().is_empty());

    // Choosing: the device leaves the round, so the round picks nobody.
    summoner.on_wake(&hall, wake("heem", 0.9));
    summoner.on_connection_closed(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    clock.advance(200);
    summoner.tick();
    assert_eq!(summoner.state(&hall), SummoningState::Idle);

    // Listening, after a talk-over, ends in Idle too.
    summoner.on_wake(&hall, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    summoner.on_connection_closed(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);

    let closed = log
        .entries()
        .into_iter()
        .filter(|e| e.reason == SummoningReason::ConnectionClosed)
        .count();
    assert_eq!(closed, 2);
    summoner.on_connection_closed(&hall);
    let closed_after = log
        .entries()
        .into_iter()
        .filter(|e| e.reason == SummoningReason::ConnectionClosed)
        .count();
    assert_eq!(closed_after, 2);
}

/// An open conversation on an Idle device, last spoken to at the time now.
fn open_conversation_on(summoner: &mut Summoner, clock: &FakeClock, hall: &DeviceId) {
    summoner.on_wake(hall, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_speaker(hall, SpeakerMatch::Person(person()), &no_guests());
    summoner.on_request_end(hall, true);
    summoner.on_answer_ready(hall, &no_guests());
    summoner.on_speaking_done(hall, false);
    assert!(summoner.conversation_open(hall));
}

#[test]
fn a_call_listens_at_once_and_never_closes_for_silence() {
    let (mut summoner, clock, log) = setup();
    let hall = device("hall");
    summoner.on_call_started(&hall, heem(), Some(Speaker::Person(person())));
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Person(person())));
    assert!(summoner.conversation_open(&hall));
    assert_eq!(
        log.entries().last().unwrap().reason,
        SummoningReason::CallStarted
    );

    // The preset person stays when the match comes.
    summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &no_guests());
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Person(person())));
    summoner.on_request_end(&hall, true);
    summoner.on_answer_ready(&hall, &no_guests());
    summoner.on_speaking_done(&hall, false);

    // Muted or not, silence does not close the call.
    summoner.set_muted(&hall, true);
    clock.advance(600_000);
    summoner.tick();
    assert!(summoner.conversation_open(&hall));
    summoner.set_muted(&hall, false);
    summoner.tick();
    assert!(summoner.conversation_open(&hall));

    summoner.on_call_ended(&hall);
    assert!(!summoner.conversation_open(&hall));
}

#[test]
fn a_call_listens_again_after_an_answer_and_needs_no_wake_word() {
    let (mut summoner, _clock, log) = setup();
    let hall = device("hall");
    summoner.on_call_started(&hall, heem(), None);
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &no_guests());
    summoner.on_request_end(&hall, true);
    summoner.on_answer_ready(&hall, &no_guests());
    // Even with `listen`, a call has no follow-up window.
    summoner.on_speaking_done(&hall, true);
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert_eq!(summoner.speaker(&hall), None);
    assert_eq!(
        log.entries().last().unwrap().reason,
        SummoningReason::CallListensAgain
    );

    // The next request, a failed answer and a stop word all end back at Listening.
    summoner.on_request_end(&hall, true);
    assert_eq!(summoner.state(&hall), SummoningState::Thinking);
    summoner.on_answer_failed(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    summoner.on_request_end(&hall, false);
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert!(summoner.conversation_open(&hall));

    summoner.on_call_ended(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
}

#[test]
fn a_talk_over_in_a_call_keeps_the_speaker_for_one_turn_only() {
    let (mut summoner, _clock, _log) = setup();
    let hall = device("hall");
    let answered = |summoner: &mut Summoner| {
        summoner.on_request_end(&hall, true);
        summoner.on_answer_ready(&hall, &guests());
    };
    // On a household device.
    summoner.on_call_started(&hall, heem(), None);
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &guests());
    answered(&mut summoner);
    assert!(summoner.speaker_heard(&hall));
    summoner.on_talked_over(&hall);
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Person(person())));
    // The permissions stay, but the voice counts only when it is theirs.
    assert!(!summoner.speaker_heard(&hall));
    summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &guests());
    assert!(!summoner.speaker_heard(&hall));
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &guests());
    assert!(summoner.speaker_heard(&hall));
    answered(&mut summoner);
    summoner.on_speaking_done(&hall, false);
    summoner.on_speaker(&hall, SpeakerMatch::Unrecognised, &guests());
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Guest));
    summoner.on_call_ended(&hall);

    // On a person's own device they speak the whole call.
    summoner.on_call_started(&hall, heem(), Some(Speaker::Person(person())));
    answered(&mut summoner);
    summoner.on_talked_over(&hall);
    answered(&mut summoner);
    summoner.on_speaking_done(&hall, false);
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Person(person())));
}

#[test]
fn a_call_on_a_household_device_has_no_speaker_until_it_is_identified() {
    let (mut summoner, _clock, _log) = setup();
    let hall = device("hall");
    summoner.on_call_started(&hall, heem(), None);
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert_eq!(summoner.speaker(&hall), None);
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &no_guests());
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Person(person())));
}

#[test]
fn a_call_started_during_an_answer_listens_after_it() {
    let (mut summoner, _clock, log) = setup();
    let hall = device("hall");
    let other = AssistantId("other".to_string());
    summoner.on_typed(&hall, heem(), Speaker::Guest);
    let caller = Some(Speaker::Person(person()));
    assert!(!summoner.on_call_started(&hall, other.clone(), caller.clone()));
    assert_eq!(
        log.entries().last().unwrap().reason,
        SummoningReason::CallStartedDuringAnswer
    );
    // The answer goes on as it was: its assistant and its speaker stay.
    assert_eq!(summoner.state(&hall), SummoningState::Thinking);
    summoner.on_answer_ready(&hall, &no_guests());
    assert_eq!(summoner.state(&hall), SummoningState::Speaking);
    assert_eq!(summoner.assistant(&hall), Some(&heem()));
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Guest));

    // Then the call listens, with its own.
    summoner.on_speaking_done(&hall, false);
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert_eq!(summoner.assistant(&hall), Some(&other));
    assert_eq!(summoner.speaker(&hall), caller.as_ref());
    assert_eq!(summoner.open_conversation_assistant(&hall), Some(&other));

    // A call that ends during the answer leaves nothing behind.
    let den = device("den");
    summoner.on_typed(&den, heem(), Speaker::Guest);
    summoner.on_call_started(&den, other, None);
    summoner.on_call_ended(&den);
    assert_eq!(summoner.state(&den), SummoningState::Idle);
    summoner.on_push_to_talk_pressed(&den, heem());
    assert_eq!(summoner.assistant(&den), Some(&heem()));
    assert!(!summoner.in_call(&den));
}

#[test]
fn a_call_takes_over_a_held_key_and_the_release_does_not_end_it() {
    let (mut summoner, _clock, _log) = setup();
    let hall = device("hall");
    summoner.on_push_to_talk_pressed(&hall, heem());
    assert!(summoner.on_call_started(&hall, heem(), None));
    summoner.on_push_to_talk_ended(&hall, true);
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert!(summoner.in_call(&hall));
}

#[test]
fn late_words_of_a_hold_cut_the_answer_and_the_call_hears_them() {
    let (mut summoner, _clock, _log) = setup();
    let hall = device("hall");
    let other = AssistantId("other".to_string());
    summoner.on_typed(&hall, heem(), Speaker::Guest);
    // Held and let go while it thinks; Call comes before the words are recognised.
    summoner.on_push_to_talk_pressed(&hall, heem());
    summoner.on_call_started(&hall, other.clone(), None);
    summoner.on_push_to_talk_listening(&hall, heem());
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert_eq!(summoner.assistant(&hall), Some(&other));

    // The words are the call's first request, and it listens again after the answer.
    summoner.on_request_end(&hall, true);
    assert_eq!(summoner.state(&hall), SummoningState::Thinking);
    summoner.on_push_to_talk_ended(&hall, false);
    summoner.on_answer_failed(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert!(summoner.in_call(&hall));
}

#[test]
fn a_closed_connection_ends_the_call_so_the_conversation_can_close() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    summoner.on_call_started(&hall, heem(), None);
    summoner.on_connection_closed(&hall);
    clock.advance(30_000);
    summoner.tick();
    assert!(!summoner.conversation_open(&hall));
}

#[test]
fn ending_the_call_closes_the_conversation_and_clears_mute() {
    let (mut summoner, clock, log) = setup();
    let hall = device("hall");
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.on_notification_spoken(&hall, heem());
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);
    summoner.set_muted(&hall, true);

    summoner.on_call_ended(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(!summoner.conversation_open(&hall));
    assert!(!summoner.muted(&hall));
    assert_eq!(
        log.entries().last().unwrap().reason,
        SummoningReason::CallEnded
    );

    // Ending again changes and logs nothing.
    let logged = log.entries().len();
    summoner.on_call_ended(&hall);
    assert_eq!(log.entries().len(), logged);
}

#[test]
fn a_closed_connection_clears_mute() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    open_conversation_on(&mut summoner, &clock, &hall);
    summoner.set_muted(&hall, true);
    assert!(summoner.muted(&hall));
    summoner.on_connection_closed(&hall);
    assert!(!summoner.muted(&hall));
}

#[test]
fn a_device_can_have_its_own_speaker_wait() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    summoner.set_speaker_wait(&hall, Some(500));
    summoner.on_wake(&hall, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&hall, true);
    summoner.on_answer_ready(&hall, &no_guests());
    clock.advance(500);
    summoner.tick();
    assert_eq!(summoner.state(&hall), SummoningState::Refusing);
}

#[test]
fn a_press_listens_unless_a_reply_or_a_ring_is_busy_or_a_call_is_on() {
    let (mut summoner, _clock, log) = setup();
    let other = AssistantId("other".to_string());

    // Idle takes the given assistant.
    let kitchen = device("kitchen");
    assert!(summoner.on_push_to_talk_pressed(&kitchen, heem()));
    assert_eq!(summoner.state(&kitchen), SummoningState::Listening);
    assert_eq!(summoner.assistant(&kitchen), Some(&heem()));
    let entry = log.entries().pop().unwrap();
    assert_eq!(entry.from_state, SummoningState::Idle);
    assert_eq!(entry.reason, SummoningReason::PushToTalkPressed);
    // Listening already: nothing changes and nothing is logged.
    let logged = log.entries().len();
    summoner.on_push_to_talk_listening(&kitchen, heem());
    assert_eq!(log.entries().len(), logged);

    // A follow-up keeps its own assistant.
    let hall = device("hall");
    summoner.on_notification_spoken(&hall, heem());
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);
    assert!(summoner.on_push_to_talk_pressed(&hall, other.clone()));
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert_eq!(summoner.assistant(&hall), Some(&heem()));

    // A reply that speaks goes on: only the words of the hold make the device listen.
    let den = device("den");
    summoner.on_typed(&den, heem(), Speaker::Person(person()));
    summoner.on_answer_ready(&den, &no_guests());
    assert_eq!(summoner.state(&den), SummoningState::Speaking);
    assert!(summoner.on_push_to_talk_pressed(&den, other.clone()));
    assert_eq!(summoner.state(&den), SummoningState::Speaking);
    let entry = log.entries().pop().unwrap();
    assert_eq!(entry.reason, SummoningReason::PushToTalkPressed);
    assert_eq!(entry.to_state, SummoningState::Speaking);
    summoner.on_push_to_talk_listening(&den, other.clone());
    assert_eq!(summoner.state(&den), SummoningState::Listening);
    assert_eq!(
        log.entries().pop().unwrap().reason,
        SummoningReason::PushToTalkListening
    );
    // The assistant and the person of the turn stay.
    assert_eq!(summoner.assistant(&den), Some(&heem()));
    assert_eq!(summoner.speaker(&den), Some(&Speaker::Person(person())));

    // A call already listens: the press is ignored, and so is the listening.
    let study = device("study");
    summoner.on_call_started(&study, heem(), None);
    assert!(!summoner.on_push_to_talk_pressed(&study, heem()));
    assert_eq!(
        log.entries().pop().unwrap().reason,
        SummoningReason::PushToTalkIgnoredInCall
    );
    let logged = log.entries().len();
    summoner.on_push_to_talk_listening(&study, heem());
    assert_eq!(log.entries().len(), logged);

    // A ring goes on: what is said reaches the "stop" check only.
    let porch = device("porch");
    summoner.on_ring(&porch, RingKind::Timer);
    assert!(summoner.on_push_to_talk_pressed(&porch, heem()));
    assert_eq!(summoner.state(&porch), SummoningState::Ringing);
    let logged = log.entries().len();
    summoner.on_push_to_talk_listening(&porch, heem());
    assert_eq!(summoner.state(&porch), SummoningState::Ringing);
    assert_eq!(log.entries().len(), logged);
}

#[test]
fn a_card_in_use_keeps_its_conversation_open_and_never_opens_one() {
    let (mut summoner, clock, _log) = setup();
    let hall = device("hall");
    summoner.on_card_in_use(&hall);
    assert!(!summoner.conversation_open(&hall));

    summoner.on_typed(&hall, heem(), Speaker::Person(person()));
    summoner.on_answer_ready(&hall, &guests());
    summoner.on_speaking_done(&hall, false);
    // Longer than the 30 seconds of silence, with the card in use.
    for _ in 0..3 {
        clock.advance(20_000);
        summoner.tick();
        summoner.on_card_in_use(&hall);
    }
    assert!(summoner.conversation_open(&hall));
    clock.advance(30_000);
    summoner.tick();
    assert!(!summoner.conversation_open(&hall));
}

#[test]
fn a_reported_match_leaves_a_call_open_and_its_next_voice_a_guest() {
    let (mut summoner, _clock, log) = setup();
    let hall = device("hall");
    let matched = || SpeakerMatch::Person(person());
    summoner.on_call_started(&hall, heem(), None);
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, matched(), &guests());
    summoner.on_answer_ready(&hall, &guests());
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Person(person())));

    summoner.on_wrong_match(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::Listening);
    assert_eq!(summoner.speaker(&hall), None);
    // The log says whose match was reported.
    let reported = log
        .entries()
        .into_iter()
        .find(|entry| entry.reason == SummoningReason::WrongMatchReported)
        .unwrap();
    assert_eq!(reported.person, Some(person()));

    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, matched(), &guests());
    assert_eq!(summoner.speaker(&hall), Some(&Speaker::Guest));
    summoner.on_answer_ready(&hall, &guests());
    summoner.on_speaking_done(&hall, false);
    // Guests are switched off meanwhile: the next voice is refused.
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, matched(), &no_guests());
    assert_eq!(summoner.state(&hall), SummoningState::Refusing);
}

#[test]
fn a_match_reported_in_a_follow_up_ends_the_kept_permissions() {
    let (mut summoner, _clock, _log) = setup();
    let hall = device("hall");
    summoner.on_typed(&hall, heem(), Speaker::Person(person()));
    summoner.on_answer_ready(&hall, &no_guests());
    summoner.on_speaking_done(&hall, true);
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);

    summoner.on_wrong_match(&hall);
    assert_eq!(summoner.state(&hall), SummoningState::FollowUp);
    summoner.on_speech(&hall);
    summoner.on_request_end(&hall, true);
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &no_guests());
    assert_eq!(summoner.state(&hall), SummoningState::Refusing);
    // The refusal leaves the conversation open, so nobody is recognised in it again.
    assert!(summoner.conversation_open(&hall));
}

#[test]
fn a_key_let_go_with_nothing_said_ends_idle_and_is_no_false_wake() {
    let (mut summoner, _clock, log) = setup();
    let kitchen = device("kitchen");
    summoner.on_push_to_talk_pressed(&kitchen, heem());
    summoner.on_push_to_talk_ended(&kitchen, false);
    assert_eq!(summoner.state(&kitchen), SummoningState::Idle);
    assert_eq!(
        log.entries().pop().unwrap().reason,
        SummoningReason::PushToTalkNothingSaid
    );

    summoner.on_push_to_talk_pressed(&kitchen, heem());
    summoner.on_push_to_talk_ended(&kitchen, true);
    assert_eq!(
        log.entries().pop().unwrap().reason,
        SummoningReason::PushToTalkCancelled
    );

    // A tap over a reply leaves it speaking, and logs nothing at the end.
    let den = device("den");
    summoner.on_typed(&den, heem(), Speaker::Person(person()));
    summoner.on_answer_ready(&den, &no_guests());
    summoner.on_push_to_talk_pressed(&den, heem());
    let logged = log.entries().len();
    summoner.on_push_to_talk_ended(&den, false);
    assert_eq!(summoner.state(&den), SummoningState::Speaking);
    assert_eq!(log.entries().len(), logged);

    // The log measures the wake word: no press is a false wake.
    assert!(
        !log.entries()
            .iter()
            .any(|entry| entry.reason == SummoningReason::FalseWake)
    );
}
