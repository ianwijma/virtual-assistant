//! The wake word and summoning on one path: a transcript finds the wake word,
//! summoning starts or drops the request, and a false wake is counted.

use std::sync::Arc;

use futures::StreamExt;
use heem_core::fakes::{FakeClock, FakeSpeechToText};
use heem_core::ports::boxed;
use heem_core::ports::speech_to_text::SttSettings;
use heem_core::ports::wake_word::{WakeDetection, WakePhrase, WakeWord};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, Timestamp};
use heem_server::summoning::{
    HeardBest, Summoner, SummoningLog, SummoningLogEntry, SummoningSettings, SummoningState,
};
use heem_voice::wake::{FalseWakeLog, TranscriptWakeWord};

struct NoLog;

impl SummoningLog for NoLog {
    fn record(&self, _entry: SummoningLogEntry) {}
}

/// The detections found in a clip whose transcript is `transcript`.
async fn detections_in(transcript: &str) -> Vec<WakeDetection> {
    let settings = SttSettings {
        language: "en".into(),
        early_end_ms: 300,
        end_ms: 600,
    };
    let wake_word =
        TranscriptWakeWord::new(Arc::new(FakeSpeechToText::new(transcript, 3)), settings);
    let phrases = vec![WakePhrase {
        assistant: AssistantId("jeff".into()),
        spellings: vec!["hey jeff".into()],
    }];
    let audio = boxed(futures::stream::iter(vec![AudioFrame::silence(); 5]));
    wake_word
        .watch(phrases, 0.8, audio)
        .await
        .unwrap()
        .collect()
        .await
}

fn summoner() -> (Summoner, Arc<FakeClock>, Arc<FalseWakeLog>) {
    let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
    let false_wakes = Arc::new(FalseWakeLog::default());
    let summoner = Summoner::new(
        SummoningSettings::new(5_000),
        clock.clone(),
        Arc::new(NoLog),
        Box::new(HeardBest),
        false_wakes.clone(),
    );
    (summoner, clock, false_wakes)
}

#[tokio::test]
async fn a_clip_with_the_wake_word_starts_a_request() {
    let (mut summoner, clock, false_wakes) = summoner();
    let kitchen = DeviceId("kitchen".into());
    let found = detections_in("hey jeff what time is it").await;
    assert_eq!(found.len(), 1);

    summoner.on_wake(&kitchen, found[0].clone());
    clock.advance(200);
    summoner.tick();
    assert_eq!(summoner.state(&kitchen), SummoningState::Listening);
    summoner.on_request_end(&kitchen, true);
    assert_eq!(summoner.state(&kitchen), SummoningState::Thinking);
    assert_eq!(false_wakes.count_since(&kitchen, Timestamp(0)), 0);
}

#[tokio::test]
async fn a_clip_without_the_wake_word_starts_nothing() {
    let (summoner, _clock, false_wakes) = summoner();
    let kitchen = DeviceId("kitchen".into());
    assert!(detections_in("what time is it").await.is_empty());
    assert_eq!(summoner.state(&kitchen), SummoningState::Idle);
    assert_eq!(false_wakes.count_since(&kitchen, Timestamp(0)), 0);
}

#[tokio::test]
async fn a_wake_with_nothing_said_is_a_counted_false_wake() {
    let (mut summoner, clock, false_wakes) = summoner();
    let kitchen = DeviceId("kitchen".into());
    let found = detections_in("hey jeff").await;
    assert_eq!(found.len(), 1);

    summoner.on_wake(&kitchen, found[0].clone());
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&kitchen, false);

    assert_eq!(summoner.state(&kitchen), SummoningState::Idle);
    assert_eq!(false_wakes.count_since(&kitchen, Timestamp(0)), 1);
    assert_eq!(
        false_wakes.count_since(&DeviceId("hall".into()), Timestamp(0)),
        0
    );
}
