//! Who speaks on a household device over the connection: the device is told the
//! recognised person or the Guest chip, and a touch on the chip files a report.
//! The speech engines are fakes; the speaker matcher decides by how loud the audio is.

mod common;

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::client::{Received, TestClient};
use common::{SmtpSink, https_request, start_server};
use futures::StreamExt;
use heem_core::fakes::{FakeTextToSpeech, ScriptedAiProvider};
use heem_core::ports::ai::{AiEvent, StopReason};
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Message;
use heem_protocol::admin::{PersonChanged, SetPersonName};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::devices::{ApproveDevice, DeviceDone, ListWaitingDevices, WaitingDevices};
use heem_protocol::enrolment::{Done, EnrolmentRecording, RecordingKind, Submit};
use heem_protocol::ids::PersonId;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind, Granted, Register, WaitingForApproval};
use heem_protocol::speaker::{ReportWrongMatch, SpeakerGuest, SpeakerRecognised};
use heem_protocol::voice::{DeviceState, VoiceState};
use heem_server::assistants::{AssistantWakePhrase, NewAssistant};
use heem_server::bootstrap::VoiceEngines;
use heem_server::voice::encode_speech;
use heem_voice::stream::LoudnessGate;

/// How many frames a scripted turn waits for before it is heard.
/// More than the 100 frames a kept snippet used to be cut to.
const FRAMES_PER_TURN: usize = 150;

/// The sample value of the enrolled person's voice.
const ENROLLED_VOICE: i16 = 5000;

/// The sample value of a voice nobody enrolled. Loud enough to count as speech.
const UNKNOWN_VOICE: i16 = 3000;

/// A tiny photo.
const PHOTO: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3, 4];

/// Recognises the enrolled voice by its sample value, and nothing else.
struct LoudnessMatcher;

#[async_trait::async_trait]
impl SpeakerMatcher for LoudnessMatcher {
    async fn enrol(
        &self,
        person: &PersonId,
        _recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        Ok(Voiceprint {
            person: person.clone(),
            data: person.0.clone().into_bytes(),
        })
    }

    async fn identify(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        _strictness: f32,
    ) -> Result<SpeakerMatch, PortError> {
        let enrolled_voice = utterance
            .iter()
            .any(|frame| frame.samples.first() == Some(&ENROLLED_VOICE));
        Ok(match (enrolled_voice, enrolled.first()) {
            (true, Some(voiceprint)) => SpeakerMatch::Person(voiceprint.person.clone()),
            _ => SpeakerMatch::Unrecognised,
        })
    }
}

/// A recogniser that hears the same text for every turn it is opened for.
struct FixedStt {
    text: &'static str,
}

#[async_trait::async_trait]
impl SpeechToText for FixedStt {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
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
fn frame_bytes(level: i16) -> Vec<u8> {
    encode_speech(&AudioFrame {
        samples: vec![level; FRAME_SAMPLES],
    })
}

/// Say something in a voice: loud frames, then quiet ones.
async fn say(client: &mut TestClient, voice: i16, loud_frames: usize, quiet_frames: usize) {
    for _ in 0..loud_frames {
        client.send_binary(frame_bytes(voice)).await;
    }
    for _ in 0..quiet_frames {
        client.send_binary(frame_bytes(0)).await;
    }
}

/// Read what the server sends until a message of type `M` arrives, or the time is up.
/// Gives it, and every voice state seen on the way.
async fn wait_for<M: Message>(
    client: &mut TestClient,
    limit: Duration,
    states: &mut Vec<DeviceState>,
) -> Option<M> {
    let until = Instant::now() + limit;
    loop {
        let left = until.checked_duration_since(Instant::now())?;
        match client.next_frame(left).await {
            Received::Envelope(envelope) => {
                if let Some(Ok(state)) = envelope.decode::<VoiceState>() {
                    states.push(state.state);
                }
                if let Some(Ok(found)) = envelope.decode::<M>() {
                    return Some(found);
                }
            }
            Received::Binary(_) => {}
            Received::Quiet | Received::Closed => return None,
        }
    }
}

/// A household device the admin approved, connected with its credential.
async fn household_device(
    server: &heem_server::RunningServer,
    admin: &mut TestClient,
    name: &str,
) -> TestClient {
    let mut device = TestClient::connect(server).await;
    device.hello(None).await;
    let _: WaitingForApproval = device
        .ask(&Register {
            kind: DeviceKind::Household,
            form: DeviceForm::Desktop,
            name: name.to_string(),
            room: None,
            capabilities: Capabilities::default(),
            waiting_token: None,
        })
        .await;
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: waiting.devices[0].device.clone(),
        })
        .await;
    let (granted, _) = device.expect::<Granted>().await;
    drop(device);
    let mut device = TestClient::connect(server).await;
    device.hello(Some(&granted.credential)).await;
    device
}

#[tokio::test]
async fn a_household_device_is_told_who_spoke_and_a_touch_files_a_report() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let admin_granted = admin.sign_in_personal(&sink, "admin@example.org").await;
    let person = admin_granted.person.clone().expect("the admin is a person");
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
    let answer = || {
        vec![
            AiEvent::Text("It is half past three.".to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ]
    };
    server.state.conversations.providers().insert(
        "scripted",
        Arc::new(ScriptedAiProvider::new(vec![answer(), answer()])),
    );
    server.state.voice.set_engines(VoiceEngines {
        speech_to_text: Arc::new(FixedStt {
            text: "hey jeff what time is it",
        }),
        text_to_speech: Arc::new(FakeTextToSpeech::new()),
        speaker_matcher: Arc::new(LoudnessMatcher),
        speech_gate: Arc::new(|| Box::new(LoudnessGate)),
    });

    // The admin enrols a voice, and has a photo.
    let sound = vec![AudioFrame {
        samples: vec![1000; FRAME_SAMPLES],
    }];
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
    let _: Done = admin.ask(&Submit { recordings }).await;
    let bearer = format!("Bearer {}", admin_granted.credential.0);
    let put = https_request(
        &server,
        &server.ca_certificate_pem,
        "PUT",
        &format!("/people/{}/photo", person.0),
        &[("Authorization", &bearer), ("Content-Type", "image/png")],
        PHOTO,
    )
    .await;
    assert_eq!(put.status, 204);
    let _: PersonChanged = admin
        .ask(&SetPersonName {
            person: person.clone(),
            name: "Ada".to_string(),
        })
        .await;

    let mut kitchen = household_device(&server, &mut admin, "Kitchen tablet").await;

    // 1. The enrolled voice says the wake word and a request: the device is told who.
    say(&mut kitchen, ENROLLED_VOICE, FRAMES_PER_TURN, 4).await;
    let mut states = Vec::new();
    let recognised =
        wait_for::<SpeakerRecognised>(&mut kitchen, Duration::from_secs(5), &mut states)
            .await
            .expect("speaker.recognised arrives");
    assert_eq!(recognised.person, person);
    assert_eq!(recognised.name.as_deref(), Some("Ada"));
    assert!(recognised.has_photo);

    // 2. A touch on the chip files a report with the wake word snippet.
    kitchen.send(&ReportWrongMatch {}).await;
    let mut reports = 0;
    let mut snippet_bytes = 0;
    for _ in 0..50 {
        (reports, snippet_bytes) = server
            .state
            .database
            .with(|connection| {
                connection.query_row(
                    "SELECT (SELECT COUNT(*) FROM wrong_match_reports WHERE matched_person_id = ?1),
                            (SELECT COALESCE(SUM(LENGTH(snippet_frames)), 0) FROM wrong_match_snippets)",
                    [&person.0],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
                )
            })
            .unwrap();
        if reports > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(reports, 1, "one report is filed");
    // Each stored frame is its length (4 bytes) and its samples (2 bytes each).
    let stored_frame_bytes = (4 + FRAME_SAMPLES * 2) as i64;
    assert_eq!(
        snippet_bytes,
        FRAMES_PER_TURN as i64 * stored_frame_bytes,
        "its snippet is the whole utterance said"
    );

    // 3. An unknown voice on another device: the Guest chip. (The speaker of an open
    // conversation stays, so this is a device of its own.)
    let mut hall = household_device(&server, &mut admin, "Hall tablet").await;
    say(&mut hall, UNKNOWN_VOICE, FRAMES_PER_TURN, 4).await;
    let mut states = Vec::new();
    let guest = wait_for::<SpeakerGuest>(&mut hall, Duration::from_secs(5), &mut states).await;
    assert!(guest.is_some(), "speaker.guest arrives: {states:?}");
    server.shutdown().await;
}
