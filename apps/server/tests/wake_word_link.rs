//! The wake word and summoning on one path: a transcript finds the wake word,
//! summoning starts or drops the request, and a false wake is counted.

use std::sync::Arc;

use futures::StreamExt;
use heem_core::fakes::{FakeClock, FakeSpeechToText};
use heem_core::ports::boxed;
use heem_core::ports::speaker_match::SpeakerMatch;
use heem_core::ports::speech_to_text::SttSettings;
use heem_core::ports::wake_word::{WakeDetection, WakePhrase, WakeWord};
use heem_protocol::audio::AudioFrame;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_server::summoning::{
    GuestPolicy, HeardBest, Summoner, SummoningLog, SummoningLogEntry, SummoningSettings,
    SummoningState,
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

/// The detections in the recorded clip of the speech-to-text model, for one
/// wake phrase, found with the real local model.
async fn detections_in_recorded_clip(spelling: &str) -> Vec<WakeDetection> {
    use heem_protocol::audio::SAMPLE_RATE;
    use heem_voice::audio::{f32_to_i16, i16_to_f32, read_wav, resample, to_frames};
    use heem_voice::stt::LocalSpeechToText;

    let models = std::path::PathBuf::from(
        std::env::var_os("HEEM_VOICE_MODELS")
            .expect("set HEEM_VOICE_MODELS (see crates/voice/README.md)"),
    );
    let moonshine = models.join("sherpa-onnx-moonshine-tiny-en-int8");
    let speech_to_text =
        LocalSpeechToText::new(&moonshine, &models.join("silero_vad.onnx")).unwrap();
    let wav = read_wav(&moonshine.join("test_wavs/0.wav")).unwrap();
    let samples = resample(&i16_to_f32(&wav.samples), wav.sample_rate, SAMPLE_RATE);
    let mut frames = to_frames(&f32_to_i16(&samples));
    frames.extend(std::iter::repeat_n(AudioFrame::silence(), 50));

    let settings = SttSettings {
        language: "en".into(),
        early_end_ms: 300,
        end_ms: 600,
    };
    let wake_word = TranscriptWakeWord::new(Arc::new(speech_to_text), settings);
    let phrases = vec![WakePhrase {
        assistant: AssistantId("jeff".into()),
        spellings: vec![spelling.into()],
    }];
    wake_word
        .watch(phrases, 0.8, boxed(futures::stream::iter(frames)))
        .await
        .unwrap()
        .collect()
        .await
}

#[tokio::test]
#[ignore = "needs models: see crates/voice/README.md"]
async fn a_recorded_clip_with_its_wake_word_starts_a_request() {
    let (mut summoner, clock, _false_wakes) = summoner();
    let kitchen = DeviceId("kitchen".into());
    let found = detections_in_recorded_clip("nightfall").await;
    assert!(!found.is_empty());
    summoner.on_wake(&kitchen, found[0].clone());
    clock.advance(200);
    summoner.tick();
    assert_eq!(summoner.state(&kitchen), SummoningState::Listening);

    // A wake word the clip does not contain starts nothing.
    let (summoner, _clock, _false_wakes) = self::summoner();
    assert!(detections_in_recorded_clip("hey jeff").await.is_empty());
    assert_eq!(summoner.state(&kitchen), SummoningState::Idle);
}

#[tokio::test]
async fn a_follow_up_that_ends_empty_is_not_a_false_wake() {
    let (mut summoner, clock, false_wakes) = summoner();
    let kitchen = DeviceId("kitchen".into());
    let found = detections_in("hey jeff what time is it").await;
    summoner.on_wake(&kitchen, found[0].clone());
    clock.advance(200);
    summoner.tick();
    summoner.on_request_end(&kitchen, true);
    let policy = GuestPolicy {
        guest_assistant: false,
        guests_allowed_on_device: true,
        guests_allowed_in_household: true,
    };
    summoner.on_speaker(
        &kitchen,
        SpeakerMatch::Person(PersonId("alex".into())),
        &policy,
    );
    summoner.on_answer_ready(&kitchen, &policy);
    summoner.on_speaking_done(&kitchen, true);
    assert_eq!(summoner.state(&kitchen), SummoningState::FollowUp);

    // The follow-up hears speech, then the request ends with nothing said.
    summoner.on_speech(&kitchen);
    summoner.on_request_end(&kitchen, false);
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
    // It is stamped with the time of the wake, not of the classifying.
    assert_eq!(
        false_wakes.for_device(&kitchen)[0].woke_at,
        Timestamp(1_000)
    );
    assert_eq!(
        false_wakes.count_since(&DeviceId("hall".into()), Timestamp(0)),
        0
    );
}
