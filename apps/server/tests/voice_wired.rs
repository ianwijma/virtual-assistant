//! A device's voice, end to end over the connection: binary frames of sound
//! go in, text, state, tags and speech come back. The speech engines are fakes.

mod common;

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use common::client::{Received, TestClient};
use common::{SmtpSink, start_server};
use futures::StreamExt;
use heem_core::fakes::{FakeSpeakerMatcher, FakeTextToSpeech, ScriptedAiProvider};
use heem_core::notifications::{NotificationSender, SendRequest, SendTarget};
use heem_core::ports::ai::{AiEvent, StopReason};
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream, boxed};
use heem_core::settings::SettingOwner;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SPEECH_FRAME_SAMPLES};
use heem_protocol::character::TagEvent;
use heem_protocol::enrolment::{Done, EnrolmentRecording, EnrolmentRefused, RecordingKind, Submit};
use heem_protocol::ids::{Credential, DeviceId};
use heem_protocol::notifications::{Arrival, NotificationDelivered, NotificationKind};
use heem_protocol::session::{Capabilities, CapabilitiesChanged, CharacterView};
use heem_protocol::voice::{DeviceState, Played, Speaker, VoiceState, VoiceText};
use heem_server::RunningServer;
use heem_server::assistants::{AssistantFigure, AssistantWakePhrase, NewAssistant};
use heem_server::bootstrap::VoiceEngines;
use heem_server::enrolment::VoiceStore;
use heem_server::voice::encode_speech;
use heem_voice::stream::LoudnessGate;

/// How many frames a scripted turn waits for before it is heard.
const FRAMES_PER_TURN: usize = 3;

/// A recogniser that hears the n-th text it is opened for (the last one again
/// after that): each turn starts speech, then ends after a few frames.
struct ScriptedStt {
    texts: Vec<&'static str>,
    opened: AtomicUsize,
}

impl ScriptedStt {
    fn new(texts: Vec<&'static str>) -> Self {
        Self {
            texts,
            opened: AtomicUsize::new(0),
        }
    }
}

#[async_trait::async_trait]
impl SpeechToText for ScriptedStt {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let turn = self.opened.fetch_add(1, Ordering::SeqCst);
        let text = self.texts[turn.min(self.texts.len() - 1)].to_string();
        let waiting: VecDeque<SttEvent> =
            VecDeque::from([SttEvent::SpeechStarted, SttEvent::EndOfTurn { text }]);
        // The stream goes on reading the audio after the turn, until the audio ends.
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

/// The fake speech maker, with every frame filled with the first letter of the voice id,
/// so a test hears which voice spoke.
struct MarkedSpeech(FakeTextToSpeech);

#[async_trait::async_trait]
impl TextToSpeech for MarkedSpeech {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let marker = i16::from(voice.id.as_bytes()[0]);
        let chunks = self.0.speak(voice, clauses).await?;
        Ok(boxed(chunks.map(move |mut chunk| {
            chunk.frames = chunk
                .frames
                .iter()
                .map(|_| AudioFrame {
                    samples: vec![marker; SPEECH_FRAME_SAMPLES],
                })
                .collect();
            chunk
        })))
    }
}

struct Setup {
    server: RunningServer,
    client: TestClient,
    /// The device's credential, to connect again as the same device.
    credential: Credential,
    device: DeviceId,
    _folder: tempfile::TempDir,
    _sink: SmtpSink,
}

/// A server with a signed-in device, an assistant with the wake phrase "Hey Jeff"
/// that answers with two sentences and a tag, and fake speech engines.
async fn setup(heard: Vec<&'static str>) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    let shows_the_character = Capabilities {
        character: Some(CharacterView::Live),
        ..Capabilities::default()
    };
    let granted = client
        .sign_in_personal_with(&sink, "admin@example.org", shows_the_character)
        .await;
    // It is a computer whose owner has no recorded voice: it is idle after an answer, and
    // needs the wake word again.
    server
        .state
        .assistants
        .create(NewAssistant {
            wake_phrases: vec![AssistantWakePhrase {
                phrase: "Hey Jeff".to_string(),
                other_spellings: Vec::new(),
            }],
            // The bee's manifest gives the offer its tags, such as `smile`.
            figure: Some(AssistantFigure {
                figure_id: "bee".to_string(),
                choices: BTreeMap::new(),
            }),
            ..NewAssistant::default_household("Jeff", "scripted", "test-model")
        })
        .unwrap();
    let answer = |piece: &str| AiEvent::Text(piece.to_string());
    let provider = Arc::new(ScriptedAiProvider::new(vec![
        vec![
            answer("It is half past three. "),
            answer("[[smile]]"),
            answer("[[pause:500]]"),
            answer("Enjoy the rest of the afternoon. "),
            answer("The sun is out today, and the garden looks lovely. "),
            answer("Do take a long walk before it gets dark outside."),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ],
        // The answer to a request that talks over the first one.
        vec![
            answer("Tomorrow looks sunny."),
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
    server.state.voice.set_engines(VoiceEngines {
        speech_to_text: Arc::new(ScriptedStt::new(heard)),
        text_to_speech: Arc::new(FakeTextToSpeech::new()),
        speaker_matcher: Arc::new(FakeSpeakerMatcher::of_first_enrolled()),
        speech_gate: Arc::new(|| Box::new(LoudnessGate)),
    });
    Setup {
        server,
        client,
        credential: granted.credential,
        device: granted.device,
        _folder: folder,
        _sink: sink,
    }
}

/// A 20 ms frame as the device sends it.
fn frame_bytes(loud: bool) -> Vec<u8> {
    let level = if loud { 5000 } else { 0 };
    encode_speech(&AudioFrame {
        samples: vec![level; FRAME_SAMPLES],
    })
}

/// What the device was sent, so far.
#[derive(Default)]
struct Heard {
    states: Vec<DeviceState>,
    texts: Vec<VoiceText>,
    tags: Vec<TagEvent>,
    binaries: usize,
    /// The first sample of each speech frame: [`MarkedSpeech`] sets it to the voice.
    speech_markers: Vec<i16>,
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
            Received::Envelope(envelope) => {
                if let Some(Ok(state)) = envelope.decode::<VoiceState>() {
                    heard.states.push(state.state);
                } else if let Some(Ok(text)) = envelope.decode::<VoiceText>() {
                    heard.texts.push(text);
                } else if let Some(Ok(tag)) = envelope.decode::<TagEvent>() {
                    heard.tags.push(tag);
                }
            }
            Received::Binary(bytes) => {
                heard.binaries += 1;
                heard
                    .speech_markers
                    .push(i16::from_le_bytes([bytes[0], bytes[1]]));
            }
            Received::Quiet | Received::Closed => return,
        }
    }
}

async fn say(client: &mut TestClient, loud_frames: usize, quiet_frames: usize) {
    for _ in 0..loud_frames {
        client.send_binary(frame_bytes(true)).await;
    }
    for _ in 0..quiet_frames {
        client.send_binary(frame_bytes(false)).await;
    }
}

#[tokio::test]
async fn wake_word_speech_gets_a_spoken_reply() {
    let mut setup = setup(vec!["Hey Jeff, what time is it", ""]).await;
    say(&mut setup.client, 6, 4).await;
    let mut heard = Heard::default();
    // The voice makes one frame of 20 ms for each of the 31 words, and `[[pause:500]]` is
    // 25 frames of silence.
    let whole_answer = 31 + 25;
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(5),
        |heard| {
            heard.binaries >= whole_answer
                && heard.tags.iter().any(|tag| tag.tag == "smile")
                && heard
                    .texts
                    .iter()
                    .any(|text| text.from == Speaker::Assistant && text.done)
        },
    )
    .await;

    assert_eq!(heard.heard_text(), "what time is it");
    let answer = heard.assistant_text();
    assert!(answer.contains("It is half past three."), "{answer}");
    assert!(!answer.contains("[["), "no tag text in the lines: {answer}");
    assert!(heard.states.contains(&DeviceState::Thinking));
    assert!(heard.states.contains(&DeviceState::Speaking));
    assert_eq!(heard.binaries, whole_answer, "the words and the pause");
    // The pause is in the sound, so the device is not told of it.
    assert!(!heard.tags.iter().any(|tag| tag.tag == "pause"));
    // The figure's own tag arrives too: the offer was built from the bee's manifest.
    assert!(
        heard.tags.iter().any(|tag| tag.tag == "smile"),
        "{:?}",
        heard.tags
    );
    setup.server.shutdown().await;
}

/// Announce "Dinner is ready" on the device of the test's client.
async fn announce(setup: &Setup) {
    let request = SendRequest {
        target: SendTarget::Device(setup.device.0.clone()),
        title: "Dinner is ready".to_string(),
        body: String::new(),
        announcement: true,
        kind: NotificationKind::Notification,
        timer_ring: None,
        list_ref: None,
        sent_by_assistant: None,
    };
    let actor = setup.server.state.identity.actor(&setup.device, None);
    let service = &setup.server.state.notifications;
    service.send(&actor.unwrap(), request).await.unwrap();
}

/// How the next notification arrives, and the speech frames that come until `limit`.
async fn arrival_and_speech(client: &mut TestClient, limit: Duration) -> (Vec<Arrival>, usize) {
    let until = Instant::now() + limit;
    let (mut arrivals, mut frames) = (Vec::new(), 0);
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match client.next_frame(left).await {
            Received::Envelope(envelope) => {
                if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>() {
                    arrivals.push(delivered.arrival);
                }
            }
            Received::Binary(_) => frames += 1,
            Received::Quiet | Received::Closed => break,
        }
    }
    (arrivals, frames)
}

#[tokio::test]
async fn an_announcement_is_spoken_over_the_voice_path() {
    let mut setup = setup(vec![""]).await;
    // A device without a speaker is not spoken to: it makes its normal sound.
    announce(&setup).await;
    let short = Duration::from_millis(500);
    assert_eq!(
        arrival_and_speech(&mut setup.client, short).await,
        (vec![Arrival::Sound], 0)
    );

    // The desktop has a speaker, and its microphone is closed: it is spoken to all the same.
    setup
        .server
        .state
        .database
        .with(|connection| {
            connection.execute(
                "UPDATE devices SET capabilities_json = '{\"speaker\":true}'",
                [],
            )
        })
        .unwrap();
    announce(&setup).await;
    // The fake voice makes a frame for each of the three words.
    assert_eq!(
        arrival_and_speech(&mut setup.client, short).await,
        (vec![Arrival::Spoken], 3)
    );
    let state = setup.server.state.clone();
    setup
        .client
        .send(&Played {
            samples_played: 3 * SPEECH_FRAME_SAMPLES as u64,
            output_delay_ms: 0,
            playback_stopped: true,
        })
        .await;
    // Spoken to the end: it does not come again with a sound.
    assert_eq!(
        arrival_and_speech(&mut setup.client, Duration::from_millis(1500)).await,
        (vec![], 0)
    );

    // With its sounds off the device is quiet.
    let owner = SettingOwner::Device(setup.device.clone());
    state
        .settings
        .values()
        .put_value(&owner, "other_sounds", &serde_json::json!(false))
        .unwrap();
    announce(&setup).await;
    assert_eq!(
        arrival_and_speech(&mut setup.client, short).await,
        (vec![Arrival::Sound], 0)
    );
    setup.server.shutdown().await;
}

#[tokio::test]
async fn lone_wake_word_returns_to_idle() {
    let mut setup = setup(vec!["Hey Jeff", ""]).await;
    // The only assistant listens for 1 second after its wake word, the least allowed.
    setup
        .server
        .state
        .database
        .with(|connection| {
            connection.execute(
                "INSERT INTO assistant_listening_windows (assistant_id, listen_after_wake_ms)
                 SELECT assistant_id, 1000 FROM assistants",
                [],
            )
        })
        .unwrap();
    say(&mut setup.client, 6, 4).await;
    let mut heard = Heard::default();
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(3),
        |heard| {
            heard.states.contains(&DeviceState::Listening)
                && heard.states.last() == Some(&DeviceState::Idle)
        },
    )
    .await;

    assert!(
        heard.states.contains(&DeviceState::Listening),
        "{:?}",
        heard.states
    );
    assert_eq!(heard.states.last(), Some(&DeviceState::Idle));
    setup.server.shutdown().await;
}

#[tokio::test]
async fn speech_without_the_wake_word_gets_nothing() {
    let mut setup = setup(vec!["what time is it"]).await;
    say(&mut setup.client, 6, 4).await;
    let mut heard = Heard::default();
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_millis(800),
        |_| false,
    )
    .await;

    // Overheard speech shows nothing: no text, no state, no sound.
    assert!(
        heard.texts.is_empty(),
        "nothing is shown for overheard speech"
    );
    assert!(heard.states.is_empty(), "{:?}", heard.states);
    assert_eq!(heard.binaries, 0);
    setup.server.shutdown().await;
}

#[tokio::test]
async fn wake_word_alone_then_the_request_gets_a_reply() {
    let mut setup = setup(vec!["Hey Jeff", "what time is it", ""]).await;
    say(&mut setup.client, 6, 4).await;
    // A pause of silence, then the request without the wake word.
    say(&mut setup.client, 0, 25).await;
    say(&mut setup.client, 6, 4).await;
    let mut heard = Heard::default();
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(5),
        |heard| {
            heard.binaries > 0
                && heard
                    .texts
                    .iter()
                    .any(|text| text.from == Speaker::Assistant && text.done)
        },
    )
    .await;

    assert_eq!(heard.heard_text(), "what time is it");
    assert!(
        heard.assistant_text().contains("It is half past three."),
        "{}",
        heard.assistant_text()
    );
    assert!(heard.states.contains(&DeviceState::Listening));
    assert!(heard.states.contains(&DeviceState::Thinking));
    setup.server.shutdown().await;
}

// Talking over the answer for a long time interrupts it (2000 ms of sound, then the
// decision). The recogniser hears the talk-over words, which are not a stop word: they
// are the next request, and the device's stop report lets it be answered.
#[tokio::test]
async fn talking_over_the_answer_interrupts() {
    // Not a stop word, so this proves the talk-over path.
    let mut setup = setup(vec!["Hey Jeff, what time is it", "and what about tomorrow"]).await;
    say(&mut setup.client, 6, 4).await;
    let mut heard = Heard::default();
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(5),
        |heard| heard.states.contains(&DeviceState::Speaking) && heard.binaries > 0,
    )
    .await;
    assert!(heard.states.contains(&DeviceState::Speaking));

    // The person talks over the answer long enough to count as an interruption.
    say(&mut setup.client, 160, 0).await;
    let spoke_from = heard
        .states
        .iter()
        .position(|state| *state == DeviceState::Speaking)
        .unwrap();
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(5),
        |heard| {
            heard.states[spoke_from..]
                .iter()
                .any(|state| *state != DeviceState::Speaking)
        },
    )
    .await;
    assert!(
        heard.states[spoke_from..]
            .iter()
            .any(|state| *state != DeviceState::Speaking),
        "the device is told to stop speaking: {:?}",
        heard.states
    );

    // The device has stopped playing, as a device does soon after it is told.
    setup
        .client
        .send(&Played {
            samples_played: 0,
            output_delay_ms: 0,
            playback_stopped: true,
        })
        .await;
    // The talk-over words are answered: a second assistant line comes.
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(5),
        |heard| heard.assistant_text().contains("Tomorrow looks sunny."),
    )
    .await;
    assert!(
        heard.heard_text().contains("and what about tomorrow"),
        "{}",
        heard.heard_text()
    );
    assert!(
        heard.assistant_text().contains("Tomorrow looks sunny."),
        "the talk-over request is answered: {}",
        heard.assistant_text()
    );
    setup.server.shutdown().await;
}

// The connection drops while the answer plays. The same device connects again: nothing is
// left open for it, so speech without the wake word gets nothing.
#[tokio::test]
async fn closed_connection_mid_answer_leaves_no_window() {
    let mut setup = setup(vec!["Hey Jeff, what time is it", "we should buy milk"]).await;
    say(&mut setup.client, 6, 4).await;
    let mut heard = Heard::default();
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(5),
        |heard| heard.states.contains(&DeviceState::Speaking) && heard.binaries > 0,
    )
    .await;
    assert!(heard.states.contains(&DeviceState::Speaking));
    drop(setup.client);
    tokio::time::sleep(Duration::from_millis(500)).await;

    let mut again = TestClient::connect(&setup.server).await;
    again.hello(Some(&setup.credential)).await;
    say(&mut again, 6, 4).await;
    let mut overheard = Heard::default();
    collect(
        &mut again,
        &mut overheard,
        Duration::from_millis(800),
        |_| false,
    )
    .await;
    assert!(overheard.texts.is_empty(), "{:?}", overheard.texts.len());
    assert!(overheard.states.is_empty(), "{:?}", overheard.states);
    setup.server.shutdown().await;
}

// The device reconnects while its old connection is still open, and then the old one ends
// late. The new connection's voice is not touched: a wake word turn is answered, and
// speech without the wake word afterwards gets nothing.
#[tokio::test]
async fn an_old_connections_late_end_leaves_the_new_connection_alone() {
    // The first recogniser is the old connection's, which hears nothing.
    let mut setup = setup(vec!["", "Hey Jeff, what time is it", "we should buy milk"]).await;
    // The voice loop of a connection starts with its first sound.
    say(&mut setup.client, 0, 1).await;
    let mut reconnected = TestClient::connect(&setup.server).await;
    reconnected.hello(Some(&setup.credential)).await;
    say(&mut reconnected, 0, 1).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    // The old connection ends only now.
    drop(setup.client);
    tokio::time::sleep(Duration::from_millis(500)).await;

    say(&mut reconnected, 6, 4).await;
    let mut heard = Heard::default();
    collect(
        &mut reconnected,
        &mut heard,
        Duration::from_secs(8),
        |heard| {
            heard
                .texts
                .iter()
                .any(|text| text.from == Speaker::Assistant && text.done)
        },
    )
    .await;
    // The device has played all of it.
    reconnected
        .send(&Played {
            samples_played: 100_000_000,
            output_delay_ms: 0,
            playback_stopped: true,
        })
        .await;
    collect(
        &mut reconnected,
        &mut heard,
        Duration::from_secs(5),
        |heard| heard.states.last() == Some(&DeviceState::Idle),
    )
    .await;
    let answer = heard.assistant_text();
    assert!(answer.contains("It is half past three."), "{answer}");
    assert_eq!(heard.states.last(), Some(&DeviceState::Idle));

    say(&mut reconnected, 6, 4).await;
    let mut overheard = Heard::default();
    collect(
        &mut reconnected,
        &mut overheard,
        Duration::from_millis(800),
        |_| false,
    )
    .await;
    assert!(overheard.texts.is_empty(), "{:?}", overheard.texts.len());
    assert!(overheard.states.is_empty(), "{:?}", overheard.states);
    assert_eq!(overheard.binaries, 0);
    setup.server.shutdown().await;
}

// The device reconnects while its answer still plays, before the server sees the old socket
// close: the new connection starts Idle, so speech without the wake word gets nothing and a
// wake word turn is answered.
#[tokio::test]
async fn a_reconnect_while_the_answer_plays_starts_the_new_connection_idle() {
    let mut setup = setup(vec![
        "Hey Jeff, what time is it",
        // The old connection's next recogniser, which hears nothing.
        "",
        // Ten frames open three recognisers: one for every three frames.
        "we should buy milk",
        "we should buy milk",
        "we should buy milk",
        "Hey Jeff, and tomorrow",
    ])
    .await;
    say(&mut setup.client, 6, 4).await;
    let mut heard = Heard::default();
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(5),
        |heard| heard.states.contains(&DeviceState::Speaking) && heard.binaries > 0,
    )
    .await;
    assert!(heard.states.contains(&DeviceState::Speaking));

    // The device reconnects while the answer plays; the old socket is still open.
    let mut reconnected = TestClient::connect(&setup.server).await;
    reconnected.hello(Some(&setup.credential)).await;
    say(&mut reconnected, 6, 4).await;
    let mut overheard = Heard::default();
    collect(
        &mut reconnected,
        &mut overheard,
        Duration::from_millis(800),
        |_| false,
    )
    .await;
    assert!(overheard.texts.is_empty(), "{:?}", overheard.texts);

    // The old socket closes only now, and the new connection is left alone.
    drop(setup.client);
    tokio::time::sleep(Duration::from_millis(500)).await;
    say(&mut reconnected, 6, 4).await;
    let mut answered = Heard::default();
    collect(
        &mut reconnected,
        &mut answered,
        Duration::from_secs(5),
        |heard| {
            heard
                .texts
                .iter()
                .any(|text| text.from == Speaker::Assistant && text.done)
        },
    )
    .await;
    assert_eq!(answered.assistant_text(), "Tomorrow looks sunny.");
    setup.server.shutdown().await;
}

// Two assistants on one device answer each as itself: the voice that speaks and the tags
// that pass are its own (decision 1436).
#[tokio::test]
async fn each_assistant_answers_with_its_own_voice_and_tags() {
    let mut setup = setup(vec![
        "Hey Jeff, what time is it",
        "Hey Mia, what time is it",
    ])
    .await;
    // Jeff keeps the household voice (amy) and the bee; Mia has her own voice and the axolotl.
    setup
        .server
        .state
        .assistants
        .create(NewAssistant {
            wake_phrases: vec![AssistantWakePhrase {
                phrase: "Hey Mia".to_string(),
                other_spellings: Vec::new(),
            }],
            figure: Some(AssistantFigure {
                figure_id: "axolotl".to_string(),
                choices: BTreeMap::new(),
            }),
            voice_id: Some("bravo".to_string()),
            ..NewAssistant::default_household("Mia", "scripted", "test-model")
        })
        .unwrap();
    // Each answer writes the tag of the bee and the tag of the axolotl.
    let answer = |piece: &str| AiEvent::Text(piece.to_string());
    let turn = || {
        vec![
            answer("It is half past three. "),
            answer("[[buzz]]"),
            answer("[[flare-gills]]"),
            answer("Enjoy the rest of the afternoon."),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ]
    };
    setup.server.state.conversations.providers().insert(
        "scripted",
        Arc::new(ScriptedAiProvider::new(vec![turn(), turn()])),
    );
    setup.server.state.voice.set_engines(VoiceEngines {
        speech_to_text: Arc::new(ScriptedStt::new(vec![
            "Hey Jeff, what time is it",
            "Hey Mia, what time is it",
        ])),
        text_to_speech: Arc::new(MarkedSpeech(FakeTextToSpeech::new())),
        speaker_matcher: Arc::new(FakeSpeakerMatcher::of_first_enrolled()),
        speech_gate: Arc::new(|| Box::new(LoudnessGate)),
    });

    // The answer is received whole, the device reports it played, and it ends Idle.
    async fn heard_whole_answer(client: &mut TestClient, heard: &mut Heard) {
        collect(client, heard, Duration::from_secs(5), |heard| {
            heard.binaries > 0
                && heard
                    .texts
                    .iter()
                    .any(|text| text.from == Speaker::Assistant && text.done)
        })
        .await;
        client
            .send(&Played {
                samples_played: 10_000_000,
                output_delay_ms: 0,
                playback_stopped: true,
            })
            .await;
        collect(client, heard, Duration::from_secs(3), |heard| {
            heard.states.last() == Some(&DeviceState::Idle)
        })
        .await;
    }
    let tag_names =
        |heard: &Heard| -> Vec<String> { heard.tags.iter().map(|tag| tag.tag.clone()).collect() };

    say(&mut setup.client, 6, 4).await;
    let mut jeff = Heard::default();
    heard_whole_answer(&mut setup.client, &mut jeff).await;
    assert!(jeff.binaries > 0, "Jeff is heard");
    assert!(
        jeff.speech_markers
            .iter()
            .all(|marker| *marker == i16::from(b'a')),
        "Jeff speaks in the household voice: {:?}",
        jeff.speech_markers
    );
    assert!(
        tag_names(&jeff).contains(&"buzz".to_string()),
        "{:?}",
        tag_names(&jeff)
    );
    assert!(
        !tag_names(&jeff).contains(&"flare-gills".to_string()),
        "{:?}",
        tag_names(&jeff)
    );

    say(&mut setup.client, 6, 4).await;
    let mut mia = Heard::default();
    heard_whole_answer(&mut setup.client, &mut mia).await;
    assert!(
        mia.binaries > 0,
        "Mia is heard: {:?} {:?} jeff {:?}",
        mia.states,
        mia.texts,
        jeff.states
    );
    assert!(
        mia.speech_markers
            .iter()
            .all(|marker| *marker == i16::from(b'b')),
        "Mia speaks in her own voice: {:?}",
        mia.speech_markers
    );
    assert!(
        tag_names(&mia).contains(&"flare-gills".to_string()),
        "{:?}",
        tag_names(&mia)
    );
    assert!(
        !tag_names(&mia).contains(&"buzz".to_string()),
        "{:?}",
        tag_names(&mia)
    );
    setup.server.shutdown().await;
}

// The device says during its voice session that it no longer shows the character: the next
// answer is not offered the figure's tags, and one the model writes anyway is removed.
#[tokio::test]
async fn a_device_that_stops_showing_the_character_gets_no_figure_tags() {
    let mut setup = setup(vec!["Hey Jeff, what time is it"]).await;
    let model = Arc::new(ScriptedAiProvider::new(vec![vec![
        AiEvent::Text("It is [[smile]]half past three.[[listen]]".to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]]));
    setup
        .server
        .state
        .conversations
        .providers()
        .insert("scripted", model.clone());
    // The first frame starts the voice session, while the character is still shown.
    say(&mut setup.client, 0, 1).await;
    setup
        .client
        .send(&CapabilitiesChanged {
            capabilities: Capabilities::default(),
        })
        .await;
    say(&mut setup.client, 6, 4).await;
    let mut heard = Heard::default();
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(5),
        |heard| {
            heard.tags.iter().any(|tag| tag.tag == "listen")
                && heard
                    .texts
                    .iter()
                    .any(|text| text.from == Speaker::Assistant && text.done)
        },
    )
    .await;

    assert_eq!(heard.assistant_text(), "It is half past three.");
    let tags: Vec<&str> = heard.tags.iter().map(|tag| tag.tag.as_str()).collect();
    assert_eq!(tags, ["listen"]);
    let system = &model.requests()[0].messages[0].text;
    assert!(!system.contains("[[smile]]"), "{system}");
    assert!(system.contains("[[listen]]"), "{system}");
    assert!(system.contains("[[pause:ms]]"), "{system}");
    setup.server.shutdown().await;
}

// A voice slot that changed marks the running loop stale: once the device is idle, the next
// frame closes it and starts a new one on the engines now held.
#[tokio::test]
async fn a_stale_loop_is_recycled_at_the_next_frame_when_idle() {
    let mut setup = setup(vec!["Hey Jeff, what time is it", "Hey Jeff, old engine"]).await;
    say(&mut setup.client, 6, 4).await;
    let mut first = Heard::default();
    collect(
        &mut setup.client,
        &mut first,
        Duration::from_secs(5),
        |heard| {
            heard
                .texts
                .iter()
                .any(|text| text.from == Speaker::Assistant && text.done)
        },
    )
    .await;
    setup
        .client
        .send(&Played {
            samples_played: 10_000_000,
            output_delay_ms: 0,
            playback_stopped: true,
        })
        .await;
    collect(
        &mut setup.client,
        &mut first,
        Duration::from_secs(3),
        |heard| heard.states.last() == Some(&DeviceState::Idle),
    )
    .await;

    // Cleared, then restored with another recogniser.
    setup.server.state.voice.clear_engines();
    setup.server.state.voice.set_engines(VoiceEngines {
        speech_to_text: Arc::new(ScriptedStt::new(vec!["Hey Jeff, new engine"])),
        text_to_speech: Arc::new(FakeTextToSpeech::new()),
        speaker_matcher: Arc::new(FakeSpeakerMatcher::of_first_enrolled()),
        speech_gate: Arc::new(|| Box::new(LoudnessGate)),
    });
    say(&mut setup.client, 6, 4).await;
    let mut second = Heard::default();
    collect(
        &mut setup.client,
        &mut second,
        Duration::from_secs(5),
        |heard| {
            heard
                .texts
                .iter()
                .any(|text| text.from == Speaker::Assistant && text.done)
        },
    )
    .await;
    assert_eq!(second.heard_text(), "new engine", "{:?}", second.texts);
    setup.server.shutdown().await;
}

// A speech reload that finds no engines to build leaves a slot someone else filled alone.
#[tokio::test]
async fn a_reload_without_engines_leaves_engines_installed_by_others() {
    use heem_protocol::admin::{SettingOwner, SettingValue, SettingsWritten, WriteSettings};
    let mut setup = setup(vec!["Hey Jeff, what time is it"]).await;
    let before = setup.server.state.voice.slot_changes();
    // A speech setting without a provider: the reload runs and builds no engines.
    let _: SettingsWritten = setup
        .client
        .ask(&WriteSettings {
            owner: SettingOwner::Household,
            values: vec![SettingValue {
                setting_key: "speech_voice".to_string(),
                value: serde_json::json!("en_US-ljspeech-medium"),
            }],
        })
        .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(setup.server.state.voice.slot_changes(), before);
    assert!(setup.server.state.voice.enrolment().is_some());
    setup.server.shutdown().await;
}

// The install lands after the worker noted the slot: the compare and clear is one step, so
// the newer engines stay, and only a clear at the current revision takes effect.
#[tokio::test]
async fn a_clear_at_an_old_revision_leaves_newer_engines() {
    let setup = setup(vec!["Hey Jeff, what time is it"]).await;
    let voice = &setup.server.state.voice;
    let noted = voice.slot_changes();
    // Someone installs after the worker read `noted`.
    let installed = voice.set_engines(fake_engines());
    assert_eq!(installed, noted + 1);
    assert_eq!(voice.clear_if_revision(noted), None);
    assert!(voice.enrolment().is_some());
    assert_eq!(voice.clear_if_revision(installed), Some(installed + 1));
    assert!(voice.enrolment().is_none());
    setup.server.shutdown().await;
}

// A short "stop" (about 0.5 s of sound) while the answer plays stops it at once, and the
// device goes Idle: the word is not the start of a request (decision 1432).
#[tokio::test]
async fn stop_said_while_speaking_interrupts() {
    let mut setup = setup(vec!["Hey Jeff, what time is it", "stop"]).await;
    // With a recorded voice this computer listens on after an answer, but not after "stop".
    setup
        .server
        .state
        .database
        .with(|connection| {
            connection.execute(
                "INSERT INTO voiceprints (person_id, voiceprint_bytes)
                 SELECT person_id, x'01' FROM people",
                [],
            )
        })
        .unwrap();
    say(&mut setup.client, 6, 4).await;
    let mut heard = Heard::default();
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(5),
        |heard| heard.states.contains(&DeviceState::Speaking) && heard.binaries > 0,
    )
    .await;
    assert!(heard.states.contains(&DeviceState::Speaking));
    let spoke_from = heard
        .states
        .iter()
        .position(|state| *state == DeviceState::Speaking)
        .unwrap();

    say(&mut setup.client, 25, 0).await;
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_secs(3),
        |heard| {
            heard.states[spoke_from..]
                .iter()
                .any(|state| *state != DeviceState::Speaking)
        },
    )
    .await;
    assert!(
        heard.states[spoke_from..]
            .iter()
            .any(|state| *state != DeviceState::Speaking),
        "the device is told to stop speaking: {:?}",
        heard.states
    );

    setup
        .client
        .send(&Played {
            samples_played: 0,
            output_delay_ms: 0,
            playback_stopped: true,
        })
        .await;
    let before = heard.binaries;
    collect(
        &mut setup.client,
        &mut heard,
        Duration::from_millis(700),
        |_| false,
    )
    .await;
    assert_eq!(heard.binaries, before, "no speech after the stop");
    for listens in [DeviceState::Listening, DeviceState::FollowUp] {
        assert!(
            !heard.states[spoke_from..].contains(&listens),
            "{:?}",
            heard.states
        );
    }
    assert_eq!(heard.states.last(), Some(&DeviceState::Idle));
    setup.server.shutdown().await;
}

fn fake_engines() -> VoiceEngines {
    VoiceEngines {
        speech_to_text: Arc::new(ScriptedStt::new(vec![""])),
        text_to_speech: Arc::new(FakeTextToSpeech::new()),
        speaker_matcher: Arc::new(FakeSpeakerMatcher::of_first_enrolled()),
        speech_gate: Arc::new(|| Box::new(LoudnessGate)),
    }
}

#[tokio::test]
async fn enrolment_is_kept_after_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    client.sign_in_personal(&sink, "admin@example.org").await;
    server.state.voice.set_engines(fake_engines());
    server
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

    // Five recordings of one wake word and the five sentences.
    let sound = vec![AudioFrame {
        samples: vec![1000; FRAME_SAMPLES],
    }];
    // Sentences only: the wake word the server asks for is missing.
    let sentences_only = (0..5)
        .map(|index| EnrolmentRecording {
            kind: RecordingKind::Sentence { index },
            frames: sound.clone(),
        })
        .collect();
    let refused: EnrolmentRefused = client
        .ask(&Submit {
            recordings: sentences_only,
        })
        .await;
    assert_eq!(refused.reason, "too few recordings");
    let mut recordings = Vec::new();
    for _ in 0..5 {
        recordings.push(EnrolmentRecording {
            kind: RecordingKind::WakeWord {
                phrase: "Hey Jeff".to_string(),
            },
            frames: sound.clone(),
        });
    }
    for index in 0..5 {
        recordings.push(EnrolmentRecording {
            kind: RecordingKind::Sentence { index },
            frames: sound.clone(),
        });
    }
    let _: Done = client.ask(&Submit { recordings }).await;
    drop(client);
    server.shutdown().await;

    let server = start_server(folder.path()).await;
    let people = server.state.voice_store.people_with_recordings().unwrap();
    assert_eq!(people.len(), 1, "one person enrolled: {people:?}");
    let found = server.state.voice_store.voiceprint(&people[0]).unwrap();
    assert!(found.is_some(), "the voiceprint is kept");
    server.shutdown().await;
}
