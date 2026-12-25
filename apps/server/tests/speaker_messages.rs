//! Who speaks on a household device over the connection: the device is told the
//! recognised person or the Guest chip, and a touch on the chip files a report.
//! The speech engines are fakes; the speaker matcher decides by how loud the audio is.

mod common;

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
use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind, Granted, Register, WaitingForApproval};
use heem_protocol::speaker::{ReportWrongMatch, SpeakerChipId, SpeakerGuest, SpeakerRecognised};
use heem_protocol::voice::{DeviceState, Played, VoiceState};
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

/// The voice of the enrolled person saying the wake phrase alone.
const LONE_WAKE_VOICE: i16 = 5002;

/// The voice of an unknown level that says the request after a lone wake phrase. Only
/// the wake phrase before it is of the enrolled person.
const REQUEST_AFTER_WAKE_VOICE: i16 = 3001;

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
        let enrolled_voice = utterance.iter().any(|frame| {
            matches!(
                frame.samples.first(),
                Some(&ENROLLED_VOICE) | Some(&LONE_WAKE_VOICE)
            )
        });
        Ok(match (enrolled_voice, enrolled.first()) {
            (true, Some(voiceprint)) => SpeakerMatch::Person(voiceprint.person.clone()),
            _ => SpeakerMatch::Unrecognised,
        })
    }
}

/// What a voice says: the text follows from the level of the first frame it hears.
fn text_for(level: i16) -> &'static str {
    match level {
        LONE_WAKE_VOICE => "hey jeff",
        REQUEST_AFTER_WAKE_VOICE => "what time is it",
        _ => "hey jeff what time is it",
    }
}

/// A recogniser that says speech started at the first frame and the turn ended after
/// `FRAMES_PER_TURN` frames, with the text of the voice it heard.
struct ScriptedStt;

#[async_trait::async_trait]
impl SpeechToText for ScriptedStt {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        Ok(boxed(futures::stream::unfold(
            (audio, 0usize, "", 0u8),
            |(mut audio, mut seen, mut text, mut stage)| async move {
                loop {
                    if stage == 1 && seen >= FRAMES_PER_TURN {
                        stage = 2;
                        let event = SttEvent::EndOfTurn {
                            text: text.to_string(),
                        };
                        return Some((event, (audio, seen, text, stage)));
                    }
                    let frame = audio.next().await?;
                    seen += 1;
                    if stage == 0 {
                        text = text_for(frame.samples[0]);
                        stage = 1;
                        return Some((SttEvent::SpeechStarted, (audio, seen, text, stage)));
                    }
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

/// A household device the admin approved, connected with its credential. Gives what it
/// was granted too.
async fn household_device(
    server: &heem_server::RunningServer,
    admin: &mut TestClient,
    name: &str,
) -> (TestClient, Granted) {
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
    (device, granted)
}

/// The kept snippet of each report of a device, oldest first, once there are `count`.
async fn snippets_of_device(
    server: &heem_server::RunningServer,
    device: &DeviceId,
    count: usize,
) -> Vec<Vec<u8>> {
    let mut snippets = Vec::new();
    for _ in 0..50 {
        snippets = server
            .state
            .database
            .with(|connection| {
                let mut statement = connection.prepare(
                    "SELECT snippets.snippet_frames
                     FROM wrong_match_reports AS reports
                     JOIN wrong_match_snippets AS snippets
                       ON snippets.report_id = reports.report_id
                     WHERE reports.device_id = ?1
                     ORDER BY reports.report_id",
                )?;
                statement
                    .query_map([&device.0], |row| row.get::<_, Vec<u8>>(0))?
                    .collect::<Result<Vec<_>, _>>()
            })
            .unwrap();
        if snippets.len() >= count {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    snippets
}

/// Whose conversations are stored, oldest first (`None` is the guests'), once there are
/// `count`.
async fn speakers_of_conversations(
    server: &heem_server::RunningServer,
    count: usize,
) -> Vec<Option<String>> {
    let mut speakers = Vec::new();
    for _ in 0..100 {
        speakers = server
            .state
            .database
            .with(|connection| {
                connection
                    .prepare("SELECT person_id FROM conversations ORDER BY rowid")?
                    .query_map([], |row| row.get(0))?
                    .collect::<Result<Vec<_>, _>>()
            })
            .unwrap();
        if speakers.len() >= count {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    speakers
}

/// The frames of speech as the server stores them: each is its length and its samples.
fn stored_frames(levels: &[(i16, usize)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (level, frames) in levels {
        for _ in 0..*frames {
            bytes.extend_from_slice(&(FRAME_SAMPLES as u32).to_le_bytes());
            for _ in 0..FRAME_SAMPLES {
                bytes.extend_from_slice(&level.to_le_bytes());
            }
        }
    }
    bytes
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
        Arc::new(ScriptedAiProvider::new(vec![
            answer(),
            answer(),
            answer(),
            answer(),
        ])),
    );
    server.state.voice.set_engines(VoiceEngines {
        speech_to_text: Arc::new(ScriptedStt),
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

    let (mut kitchen, kitchen_granted) =
        household_device(&server, &mut admin, "Kitchen tablet").await;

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
    // The household device downloads the photo with its own credential.
    let device_bearer = format!("Bearer {}", kitchen_granted.credential.0);
    let photo = https_request(
        &server,
        &server.ca_certificate_pem,
        "GET",
        &format!("/people/{}/photo", person.0),
        &[("Authorization", &device_bearer)],
        &[],
    )
    .await;
    assert_eq!(photo.status, 200);
    assert_eq!(photo.body_bytes, PHOTO);

    // The turn is that person's: it is kept in their own conversation.
    assert_eq!(
        speakers_of_conversations(&server, 1).await,
        vec![Some(person.0.clone())]
    );

    // 2. A touch on a chip the device was never sent files nothing, and changes nothing.
    kitchen
        .send(&ReportWrongMatch {
            chip: SpeakerChipId(recognised.chip.0 + 1000),
        })
        .await;
    let guest =
        wait_for::<SpeakerGuest>(&mut kitchen, Duration::from_millis(500), &mut states).await;
    assert!(guest.is_none(), "a stale report sends nothing back");
    assert!(
        snippets_of_device(&server, &kitchen_granted.device, 0)
            .await
            .is_empty(),
        "a report with a wrong chip id files nothing"
    );
    // A touch on the chip files a report whose snippet is the whole utterance said.
    kitchen
        .send(&ReportWrongMatch {
            chip: recognised.chip,
        })
        .await;
    let snippets = snippets_of_device(&server, &kitchen_granted.device, 1).await;
    assert_eq!(snippets.len(), 1, "one report is filed with its snippet");
    assert_eq!(
        snippets[0],
        stored_frames(&[(ENROLLED_VOICE, FRAMES_PER_TURN)])
    );
    let reported_person: String = server
        .state
        .database
        .with(|connection| {
            connection.query_row(
                "SELECT matched_person_id FROM wrong_match_reports WHERE device_id = ?1",
                [&kitchen_granted.device.0],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!(reported_person, person.0);
    // The device is told that a guest speaks from here on, and the answer stops.
    let guest = wait_for::<SpeakerGuest>(&mut kitchen, Duration::from_secs(5), &mut states).await;
    assert!(guest.is_some(), "speaker.guest arrives: {states:?}");
    kitchen
        .send(&Played {
            samples_played: 0,
            output_delay_ms: 0,
            playback_stopped: true,
        })
        .await;
    // The same voice in the same conversation is a guest now.
    say(&mut kitchen, ENROLLED_VOICE, FRAMES_PER_TURN, 4).await;
    let guest = wait_for::<SpeakerGuest>(&mut kitchen, Duration::from_secs(5), &mut states).await;
    assert!(guest.is_some(), "the voice is not recognised again");
    assert_eq!(
        speakers_of_conversations(&server, 2).await,
        vec![Some(person.0.clone()), None]
    );

    // 3. An unknown voice on another device: the Guest chip. (The speaker of an open
    // conversation stays, so this is a device of its own.)
    let (mut hall, _) = household_device(&server, &mut admin, "Hall tablet").await;
    say(&mut hall, UNKNOWN_VOICE, FRAMES_PER_TURN, 4).await;
    let mut states = Vec::new();
    let guest = wait_for::<SpeakerGuest>(&mut hall, Duration::from_secs(5), &mut states).await;
    assert!(guest.is_some(), "speaker.guest arrives: {states:?}");

    // 4. The wake phrase alone, then the request: the voice is matched on both, and the
    // report keeps both utterances.
    let (mut porch, porch_granted) = household_device(&server, &mut admin, "Porch tablet").await;
    say(&mut porch, LONE_WAKE_VOICE, FRAMES_PER_TURN, 0).await;
    let mut states = Vec::new();
    let _: Option<VoiceState> =
        wait_for::<VoiceState>(&mut porch, Duration::from_secs(5), &mut states).await;
    // The fresh recogniser opens after the wake.
    tokio::time::sleep(Duration::from_millis(300)).await;
    say(&mut porch, REQUEST_AFTER_WAKE_VOICE, FRAMES_PER_TURN, 4).await;
    let recognised = wait_for::<SpeakerRecognised>(&mut porch, Duration::from_secs(5), &mut states)
        .await
        .expect("speaker.recognised arrives after the wake phrase alone");
    assert_eq!(recognised.person, person);
    porch
        .send(&ReportWrongMatch {
            chip: recognised.chip,
        })
        .await;
    let snippets = snippets_of_device(&server, &porch_granted.device, 1).await;
    assert_eq!(snippets.len(), 1);
    assert_eq!(
        snippets[0],
        stored_frames(&[
            (LONE_WAKE_VOICE, FRAMES_PER_TURN),
            (REQUEST_AFTER_WAKE_VOICE, FRAMES_PER_TURN),
        ])
    );
    server.shutdown().await;
}
