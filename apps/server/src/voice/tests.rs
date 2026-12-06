//! A device connection in memory: the sink collects what the server sends.
//! Nothing here waits for a clock. The tests wait for what the server sends,
//! and the timeout is only a guard against a hang.

use std::sync::Arc;
use std::time::Duration;

use heem_core::fakes::{FakeClock, FakeSpeechToText, FakeTextToSpeech};
use heem_core::ports::sound::PlaybackPosition;
use heem_core::ports::speech_to_text::SttSettings;
use heem_core::ports::text_to_speech::Voice;
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::ids::Timestamp;
use heem_protocol::voice::{DeviceState, Speaker, VoiceState, VoiceText};
use heem_voice::stream::{AnswerOutcome, InterruptionSettings, LoudnessGate, VoiceAssistant};
use tokio::sync::mpsc;

use super::*;

/// What the server sent to the device.
#[derive(Debug)]
enum Sent {
    Binary(Vec<u8>),
    Message(Envelope),
}

struct CollectingSink(mpsc::UnboundedSender<Sent>);

impl VoiceSink for CollectingSink {
    fn send_binary(&self, bytes: Vec<u8>) {
        let _ = self.0.send(Sent::Binary(bytes));
    }

    fn send(&self, envelope: Envelope) {
        let _ = self.0.send(Sent::Message(envelope));
    }
}

/// Answers with fixed pieces and reports how each answer ended.
struct ScriptedAssistant(mpsc::UnboundedSender<AnswerOutcome>);

#[async_trait::async_trait]
impl VoiceAssistant for ScriptedAssistant {
    async fn answer(&self, _request_text: String) -> Result<Stream<'static, String>, PortError> {
        Ok(boxed(futures::stream::iter(vec![
            "One two. ".to_owned(),
            "Three four.".to_owned(),
        ])))
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        let _ = self.0.send(outcome);
    }
}

struct Device {
    session: VoiceSession,
    sent: mpsc::UnboundedReceiver<Sent>,
    outcomes: mpsc::UnboundedReceiver<AnswerOutcome>,
    seen: Vec<Sent>,
}

fn device() -> Device {
    let (sent_tx, sent) = mpsc::unbounded_channel();
    let (outcome_tx, outcomes) = mpsc::unbounded_channel();
    let session = VoiceSession::start(
        VoiceParts {
            stt: Arc::new(FakeSpeechToText::new("hello", 3)),
            tts: Arc::new(FakeTextToSpeech::new()),
            voice: Voice {
                id: "test".into(),
                language: "en".into(),
            },
            stt_settings: SttSettings {
                language: "en".into(),
                early_end_ms: 300,
                end_ms: 700,
            },
            assistant: Arc::new(ScriptedAssistant(outcome_tx)),
            gate: Box::new(LoudnessGate),
            clock: Arc::new(FakeClock::new(Timestamp(0))),
            // Small numbers, so the test stays short.
            interruption: InterruptionSettings {
                interrupt_speech_ms: 500,
                speech_gap_ms: 200,
                false_interruption_silence_ms: 1000,
            },
        },
        Arc::new(CollectingSink(sent_tx)),
    );
    Device {
        session,
        sent,
        outcomes,
        seen: Vec::new(),
    }
}

impl Device {
    /// Send one 20 ms frame of a 400 Hz tone, as a binary message.
    fn say(&self, frames: usize) {
        for _ in 0..frames {
            let samples = (0..FRAME_SAMPLES)
                .map(|n| {
                    let seconds = n as f32 / 16_000.0;
                    (8000.0 * (std::f32::consts::TAU * 400.0 * seconds).sin()) as i16
                })
                .collect();
            self.session
                .on_binary(&encode_speech(&AudioFrame { samples }));
        }
    }

    fn play(&self, samples_played: u64) {
        self.session.on_played(PlaybackPosition {
            samples_played,
            output_delay_ms: 0,
        });
    }

    /// Collect what is sent until `done` says the collection is enough.
    async fn wait_until(&mut self, done: impl Fn(&[Sent]) -> bool) {
        while !done(&self.seen) {
            let next = tokio::time::timeout(Duration::from_secs(10), self.sent.recv())
                .await
                .expect("the server sent what was expected")
                .expect("the sink stays open");
            self.seen.push(next);
        }
    }

    async fn outcome(&mut self) -> AnswerOutcome {
        tokio::time::timeout(Duration::from_secs(10), self.outcomes.recv())
            .await
            .expect("the answer ended")
            .expect("the assistant stays open")
    }

    fn texts(&self) -> Vec<VoiceText> {
        self.seen
            .iter()
            .filter_map(|sent| match sent {
                Sent::Message(envelope) => envelope.decode::<VoiceText>()?.ok(),
                Sent::Binary(_) => None,
            })
            .collect()
    }
}

fn binaries(seen: &[Sent]) -> usize {
    seen.iter()
        .filter(|sent| matches!(sent, Sent::Binary(_)))
        .count()
}

fn states(seen: &[Sent]) -> Vec<DeviceState> {
    seen.iter()
        .filter_map(|sent| match sent {
            Sent::Message(envelope) => envelope.decode::<VoiceState>()?.ok().map(|s| s.state),
            Sent::Binary(_) => None,
        })
        .collect()
}

/// The device was told it is speaking, and then that it is listening again.
fn listening_after_speaking(seen: &[Sent]) -> bool {
    let states = states(seen);
    states.contains(&DeviceState::Speaking) && states.last() == Some(&DeviceState::Listening)
}

#[test]
fn a_frame_is_640_bytes_and_survives_the_round_trip() {
    let frame = AudioFrame {
        samples: (0..FRAME_SAMPLES as i16).map(|n| n * 90 - 12_000).collect(),
    };
    let bytes = encode_speech(&frame);
    assert_eq!(bytes.len(), FRAME_BYTES);
    assert_eq!(decode_microphone(&bytes), Ok(frame));
    assert_eq!(
        decode_microphone(&bytes[..639]),
        Err(FrameError { length: 639 })
    );
    assert!(decode_microphone(&[]).is_err());
}

#[tokio::test]
async fn a_spoken_request_is_answered_in_text_and_sound() {
    let mut device = device();
    device.say(5);
    // The fake voice gives one frame per word: four words.
    device.wait_until(|seen| binaries(seen) == 4).await;
    device.play(4 * FRAME_SAMPLES as u64);
    device.wait_until(listening_after_speaking).await;

    assert_eq!(
        device.outcome().await,
        AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }
    );
    let texts = device.texts();
    assert_eq!(texts[0].from, Speaker::Heard);
    assert_eq!((texts[0].line, texts[0].append.as_str()), (1, "hello"));
    assert!(texts[0].done);
    let answer: Vec<&VoiceText> = texts
        .iter()
        .filter(|t| t.from == Speaker::Assistant)
        .collect();
    assert!(answer.iter().all(|piece| piece.line == 2));
    assert!(answer.last().unwrap().done);
    let answer_text: String = answer.iter().map(|piece| piece.append.as_str()).collect();
    assert_eq!(answer_text, "One two. Three four.");
    assert!(device.seen.iter().all(|sent| match sent {
        Sent::Binary(bytes) => bytes.len() == FRAME_BYTES,
        Sent::Message(_) => true,
    }));

    // The timeline is handed out once the request is finished.
    tokio::time::timeout(Duration::from_secs(10), async {
        while device.session.timelines().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the timeline was kept");
}

#[tokio::test]
async fn words_over_the_answer_stop_it_and_keep_what_was_heard() {
    let mut device = device();
    device.say(3);
    device.wait_until(|seen| binaries(seen) == 4).await;
    // Clause 0 ("One two.") is played, clause 1 is not.
    device.play(2 * FRAME_SAMPLES as u64);
    device.say(30);
    device.wait_until(listening_after_speaking).await;

    assert_eq!(
        device.outcome().await,
        AnswerOutcome::Interrupted {
            heard_text: "One two.".into()
        }
    );
}

#[tokio::test]
async fn words_over_the_answer_cut_it_at_the_last_word_played() {
    let mut device = device();
    device.say(3);
    device.wait_until(|seen| binaries(seen) == 4).await;
    // The fake voice speaks a word per frame: three frames played means
    // "One two." and "Three" were heard, and "four." was not.
    device.play(3 * FRAME_SAMPLES as u64);
    device.say(30);
    device.wait_until(listening_after_speaking).await;

    assert_eq!(
        device.outcome().await,
        AnswerOutcome::Interrupted {
            heard_text: "One two. Three".into()
        }
    );
}
