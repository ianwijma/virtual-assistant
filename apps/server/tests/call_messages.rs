//! A call over the connection: start it, mute it, end it. The speech engines are fakes.

mod common;

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use common::client::{Received, TestClient};
use common::{SmtpSink, start_server};
use futures::StreamExt;
use heem_core::fakes::{FakeSpeakerMatcher, FakeTextToSpeech, ScriptedAiProvider};
use heem_core::ports::ai::{AiEvent, StopReason};
use heem_core::ports::speaker_match::SpeakerMatch;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::call::{EndCall, MuteCall, StartCall};
use heem_protocol::voice::{Closed, DeviceState, Played, Speaker, VoiceState, VoiceText};
use heem_protocol::{Envelope, Message, MessageId};
use heem_server::assistants::{AssistantWakePhrase, NewAssistant};
use heem_server::bootstrap::VoiceEngines;
use heem_server::voice::encode_speech;
use heem_voice::stream::LoudnessGate;

/// How many frames a scripted turn waits for before it is heard.
const FRAMES_PER_TURN: usize = 3;

/// A recogniser that hears the same text for every turn it is opened for, and counts them.
struct CountingStt {
    text: &'static str,
    opened: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl SpeechToText for CountingStt {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        let text = self.text.to_string();
        let waiting: VecDeque<SttEvent> =
            VecDeque::from([SttEvent::SpeechStarted, SttEvent::EndOfTurn { text }]);
        Ok(boxed(futures::stream::unfold(
            (audio, 0usize, waiting),
            |(mut audio, mut seen, mut waiting)| async move {
                loop {
                    if seen >= FRAMES_PER_TURN
                        && let Some(event) = waiting.pop_front()
                    {
                        return Some((event, (audio, seen, waiting)));
                    }
                    audio.next().await?;
                    seen += 1;
                }
            },
        )))
    }
}

/// A 20 ms frame as the device sends it.
fn frame_bytes(loud: bool) -> Vec<u8> {
    let level = if loud { 5000 } else { 0 };
    encode_speech(&AudioFrame {
        samples: vec![level; FRAME_SAMPLES],
    })
}

async fn say(client: &mut TestClient, loud_frames: usize, quiet_frames: usize) {
    for _ in 0..loud_frames {
        client.send_binary(frame_bytes(true)).await;
    }
    for _ in 0..quiet_frames {
        client.send_binary(frame_bytes(false)).await;
    }
}

/// What the device was sent, so far.
#[derive(Default)]
struct Heard {
    states: Vec<VoiceState>,
    texts: Vec<VoiceText>,
    closed: bool,
    /// What the `voice.closed` answers.
    closed_re: Option<MessageId>,
    /// Messages and frames of speech that came after `voice.closed`.
    after_closed: usize,
}

impl Heard {
    fn assistant_text(&self) -> String {
        self.texts
            .iter()
            .filter(|text| text.from == Speaker::Assistant)
            .map(|text| text.append.as_str())
            .collect()
    }

    fn heard_text(&self) -> String {
        self.texts
            .iter()
            .filter(|text| text.from == Speaker::Heard)
            .map(|text| text.append.as_str())
            .collect()
    }
}

/// Read what the server sends until `done` says enough, or `limit` has passed.
async fn collect(
    client: &mut TestClient,
    heard: &mut Heard,
    limit: Duration,
    done: impl Fn(&Heard) -> bool,
) {
    let until = Instant::now() + limit;
    while !done(heard) {
        let Some(left) = until.checked_duration_since(Instant::now()) else {
            return;
        };
        match client.next_frame(left).await {
            Received::Envelope(envelope) => note(heard, &envelope),
            Received::Binary(_) => heard.after_closed += usize::from(heard.closed),
            Received::Quiet | Received::Closed => return,
        }
    }
}

fn note(heard: &mut Heard, envelope: &Envelope) {
    if heard.closed {
        heard.after_closed += 1;
        return;
    }
    if let Some(Ok(state)) = envelope.decode::<VoiceState>() {
        heard.states.push(state);
    } else if let Some(Ok(text)) = envelope.decode::<VoiceText>() {
        heard.texts.push(text);
    } else if envelope.kind == Closed::TYPE {
        heard.closed = true;
        heard.closed_re = envelope.re;
    }
}

#[tokio::test]
async fn a_call_is_started_muted_unmuted_and_ended() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    client.sign_in_personal(&sink, "admin@example.org").await;
    let assistant = server
        .state
        .assistants
        .create(NewAssistant {
            wake_phrases: vec![AssistantWakePhrase {
                phrase: "Hey Jeff".to_string(),
                other_spellings: Vec::new(),
            }],
            ..NewAssistant::default_household("Jeff", "scripted", "test-model")
        })
        .unwrap();
    let provider = Arc::new(ScriptedAiProvider::new(vec![
        vec![
            AiEvent::Text("It is half past three.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ],
        vec![
            AiEvent::Text("It is four o'clock.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ],
        vec![
            AiEvent::Text("It is noon.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ],
    ]));
    server
        .state
        .conversations
        .providers()
        .insert("scripted", provider);
    let opened = Arc::new(AtomicUsize::new(0));
    server.state.voice.set_engines(VoiceEngines {
        speech_to_text: Arc::new(CountingStt {
            text: "what time is it",
            opened: opened.clone(),
        }),
        text_to_speech: Arc::new(FakeTextToSpeech::new()),
        speaker_matcher: Arc::new(FakeSpeakerMatcher::new(SpeakerMatch::Unrecognised)),
        speech_gate: Arc::new(|| Box::new(LoudnessGate)),
    });

    // 1. Starting the call answers it: the device listens, with no wake word.
    let call_start = client
        .send(&StartCall {
            assistant: assistant.id.clone(),
        })
        .await;
    let mut heard = Heard::default();
    collect(&mut client, &mut heard, Duration::from_secs(5), |heard| {
        !heard.states.is_empty()
    })
    .await;
    let first = heard.states.first().expect("the call is answered");
    assert_eq!(first.state, DeviceState::Listening);
    assert!(!first.muted);

    // 2. Muted: the device says so, and its sound reaches no turn.
    client.send(&MuteCall { muted: true }).await;
    collect(&mut client, &mut heard, Duration::from_secs(5), |heard| {
        heard.states.last().is_some_and(|state| state.muted)
    })
    .await;
    assert!(heard.states.last().unwrap().muted, "{:?}", heard.states);
    let opened_before_speech = opened.load(Ordering::SeqCst);
    say(&mut client, 6, 4).await;
    collect(&mut client, &mut heard, Duration::from_millis(800), |_| {
        false
    })
    .await;
    assert!(heard.texts.is_empty(), "nothing is heard while muted");
    assert_eq!(
        opened.load(Ordering::SeqCst),
        opened_before_speech,
        "no turn was opened"
    );

    // 3. Unmuted: the next speech is the request, and it is answered.
    client.send(&MuteCall { muted: false }).await;
    collect(&mut client, &mut heard, Duration::from_secs(5), |heard| {
        heard.states.last().is_some_and(|state| !state.muted)
    })
    .await;
    say(&mut client, 6, 4).await;
    collect(&mut client, &mut heard, Duration::from_secs(5), |heard| {
        heard
            .texts
            .iter()
            .any(|text| text.from == Speaker::Assistant && text.done)
    })
    .await;
    assert_eq!(heard.heard_text(), "what time is it");
    assert!(
        heard.assistant_text().contains("It is half past three."),
        "{}",
        heard.assistant_text()
    );

    // 3b. The device has played all of it. The call listens again: a second request
    // needs no wake word.
    client
        .send(&Played {
            samples_played: 100_000_000,
            output_delay_ms: 0,
            playback_stopped: true,
        })
        .await;
    collect(&mut client, &mut heard, Duration::from_secs(5), |heard| {
        heard
            .states
            .last()
            .is_some_and(|state| state.state == DeviceState::Listening)
    })
    .await;
    assert_eq!(
        heard.states.last().map(|state| state.state),
        Some(DeviceState::Listening),
        "{:?}",
        heard.states
    );
    say(&mut client, 6, 4).await;
    collect(&mut client, &mut heard, Duration::from_secs(5), |heard| {
        heard
            .texts
            .iter()
            .filter(|text| text.from == Speaker::Assistant && text.done)
            .count()
            == 2
    })
    .await;
    assert!(
        heard.assistant_text().contains("It is four o'clock."),
        "{}",
        heard.assistant_text()
    );

    // 4. Ending the call closes the conversation.
    client.send(&EndCall {}).await;
    collect(&mut client, &mut heard, Duration::from_secs(5), |heard| {
        heard.closed
    })
    .await;
    assert!(heard.closed, "voice.closed arrives");
    assert_eq!(heard.closed_re, Some(call_start), "it names its call");
    // The answer was still being spoken: nothing of it follows `voice.closed`.
    collect(&mut client, &mut heard, Duration::from_millis(800), |_| {
        false
    })
    .await;
    assert_eq!(heard.after_closed, 0, "nothing follows voice.closed");

    // 5. The old answer never reported its end, yet a new call starts, listens and
    // answers.
    client
        .send(&StartCall {
            assistant: assistant.id.clone(),
        })
        .await;
    let mut second = Heard::default();
    collect(&mut client, &mut second, Duration::from_secs(5), |heard| {
        heard
            .states
            .iter()
            .any(|state| state.state == DeviceState::Listening)
    })
    .await;
    assert!(
        second
            .states
            .iter()
            .any(|state| state.state == DeviceState::Listening),
        "{:?}",
        second.states
    );
    say(&mut client, 6, 4).await;
    collect(&mut client, &mut second, Duration::from_secs(5), |heard| {
        heard
            .texts
            .iter()
            .any(|text| text.from == Speaker::Assistant && text.done)
    })
    .await;
    assert_eq!(second.heard_text(), "what time is it");
    assert!(
        second.assistant_text().contains("It is noon."),
        "{}",
        second.assistant_text()
    );
    server.shutdown().await;
}
