use std::sync::Arc;

use futures::StreamExt;
use heem_core::fakes::{FakeClock, FakeSpeakerMatcher, FakeWakeWord};
use heem_core::ports::boxed;
use heem_core::ports::speaker_match::SpeakerMatch;
use heem_core::ports::wake_word::{WakeDetection, WakePhrase, WakeWord};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

use super::*;

fn device(name: &str) -> DeviceId {
    DeviceId(name.to_string())
}

fn person() -> PersonId {
    PersonId("alex".to_string())
}

fn setup() -> (Summoner, Arc<FakeClock>, Arc<MemorySummoningLog>) {
    let clock = Arc::new(FakeClock::new(Timestamp(0)));
    let log = Arc::new(MemorySummoningLog::new(1_000));
    let summoner = Summoner::new(
        SummoningSettings::new(5_000),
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

    let entries = log.entries();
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
    summoner.on_answer_ready(&kitchen);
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
    summoner.on_answer_ready(&kitchen);
    summoner.on_speaking_done(&kitchen, true);
    clock.advance(1_000);
    summoner.on_speech(&kitchen);
    assert_eq!(summoner.state(&kitchen), SummoningState::Listening);
    summoner.on_speaker(&kitchen, SpeakerMatch::Unrecognised, &no_guests());
    assert_eq!(summoner.state(&kitchen), SummoningState::Listening);
    assert_eq!(summoner.speaker(&kitchen), Some(&Speaker::Person(person())));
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
    summoner.on_answer_ready(&kitchen);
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
fn memory_log_drops_the_oldest_when_full() {
    let log = MemorySummoningLog::new(2);
    for n in 0..3 {
        log.record(SummoningLogEntry {
            at: Timestamp(n),
            device: device("kitchen"),
            assistant: None,
            person: None,
            from_state: SummoningState::Idle,
            to_state: SummoningState::Idle,
            reason: SummoningReason::WordIgnored,
        });
    }
    let at: Vec<Timestamp> = log.entries().iter().map(|e| e.at).collect();
    assert_eq!(at, vec![Timestamp(1), Timestamp(2)]);
}

/// One full turn that ends Idle, then silence until the conversation closes.
/// Returns the reasons logged by the two ticks.
fn silent_conversation(kind: DeviceKind) -> (Vec<SummoningReason>, Summoner) {
    let (mut summoner, clock, log) = setup();
    let hall = device("hall");
    summoner.add_device(&hall, kind);
    summoner.on_wake(&hall, wake("heem", 0.9));
    clock.advance(200);
    summoner.tick();
    summoner.on_speaker(&hall, SpeakerMatch::Person(person()), &no_guests());
    summoner.on_request_end(&hall, true);
    summoner.on_answer_ready(&hall);
    summoner.on_speaking_done(&hall, false);
    assert_eq!(summoner.state(&hall), SummoningState::Idle);
    assert!(summoner.conversation_open(&hall) || kind == DeviceKind::Personal);

    clock.advance(25_000);
    summoner.tick();
    let winding = summoner.winding_down(&hall);
    assert_eq!(winding, kind == DeviceKind::Household);
    clock.advance(5_000);
    summoner.tick();
    let reasons = log.entries().into_iter().map(|e| e.reason).collect();
    (reasons, summoner)
}

#[test]
fn household_conversation_winds_down_then_closes_but_personal_does_not() {
    let (reasons, summoner) = silent_conversation(DeviceKind::Household);
    assert!(reasons.contains(&SummoningReason::WindingDown));
    assert!(reasons.contains(&SummoningReason::ConversationClosed));
    assert!(!summoner.conversation_open(&device("hall")));
    assert!(!summoner.winding_down(&device("hall")));

    let (reasons, _) = silent_conversation(DeviceKind::Personal);
    assert!(!reasons.contains(&SummoningReason::WindingDown));
    assert!(!reasons.contains(&SummoningReason::ConversationClosed));
}
