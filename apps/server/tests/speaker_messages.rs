//! Who speaks on a household device over the connection: the device is told the
//! recognised person or the Guest chip, and a touch on the chip files a report.
//! The speech engines are fakes; the speaker matcher decides by how loud the audio is.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::client::{Received, TestClient};
use common::{SmtpSink, https_request, start_server_with_tools};
use futures::StreamExt;
use heem_core::approvals::{Answerer, ApprovalAnswer, ApprovalKind};
use heem_core::fakes::{FakeTextToSpeech, FakeTool, ScriptedAiProvider};
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_core::ports::permission::{Actor, Risk};
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::tool::{Tool, ToolSpec};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Message;
use heem_protocol::a2ui::{CardAnswer, CardAnswerOutcome, CardAnswerResult};
use heem_protocol::admin::{
    PersonChanged, SetPersonName, SettingOwner, SettingValue, SettingsWritten, WriteSettings,
};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::devices::{ApproveDevice, DeviceDone, ListWaitingDevices, WaitingDevices};
use heem_protocol::enrolment::{Done, EnrolmentRecording, RecordingKind, Submit};
use heem_protocol::ids::{AssistantId, CardId, DeviceId, PersonId};
use heem_protocol::notifications::{NotificationActed, NotificationAction, NotificationId};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind, Granted, Register, WaitingForApproval};
use heem_protocol::speaker::{ReportWrongMatch, SpeakerChipId, SpeakerGuest, SpeakerRecognised};
use heem_protocol::voice::{DeviceState, Played, ToolsUsed, VoiceState, VoiceText};
use heem_server::assistants::{AssistantWakePhrase, NewAssistant};
use heem_server::bootstrap::VoiceEngines;
use heem_server::voice::encode_speech;
use heem_voice::stream::LoudnessGate;
use serde_json::json;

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

/// A home with one person, an admin whose voice is enrolled, and an assistant that
/// answers after `script`.
struct Home {
    server: heem_server::RunningServer,
    admin: TestClient,
    admin_granted: Granted,
    person: PersonId,
    assistant: AssistantId,
    _folder: tempfile::TempDir,
    _sink: SmtpSink,
}

/// An answer of the model in words.
fn words(text: &str) -> Vec<AiEvent> {
    vec![
        AiEvent::Text(text.to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]
}

async fn home(script: Vec<Vec<AiEvent>>, tools: Vec<Arc<dyn Tool>>) -> Home {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server_with_tools(folder.path(), tools).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let admin_granted = admin.sign_in_personal(&sink, "admin@example.org").await;
    let person = admin_granted.person.clone().expect("the admin is a person");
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
        .unwrap()
        .id;
    server
        .state
        .conversations
        .providers()
        .insert("scripted", Arc::new(ScriptedAiProvider::new(script)));
    server.state.voice.set_engines(VoiceEngines {
        speech_to_text: Arc::new(ScriptedStt),
        text_to_speech: Arc::new(FakeTextToSpeech::new()),
        speaker_matcher: Arc::new(LoudnessMatcher),
        speech_gate: Arc::new(|| Box::new(LoudnessGate)),
    });

    // The admin enrols a voice.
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
    Home {
        server,
        admin,
        admin_granted,
        person,
        assistant,
        _folder: folder,
        _sink: sink,
    }
}

/// The enrolled voice asks something on the device. Gives the chip it then shows.
async fn speak_as_enrolled(device: &mut TestClient) -> SpeakerRecognised {
    say(device, ENROLLED_VOICE, FRAMES_PER_TURN, 4).await;
    wait_for::<SpeakerRecognised>(device, Duration::from_secs(5), &mut Vec::new())
        .await
        .expect("speaker.recognised arrives")
}

/// Report the chip as wrong, and wait until the device is told that a guest speaks.
async fn report_wrong_match(device: &mut TestClient, chip: SpeakerChipId) {
    device.send(&ReportWrongMatch { chip }).await;
    wait_for::<SpeakerGuest>(device, Duration::from_secs(5), &mut Vec::new())
        .await
        .expect("speaker.guest arrives");
}

/// How many rows a query counts, once there is one.
async fn counted(server: &heem_server::RunningServer, sql: &str) -> i64 {
    let mut count = 0;
    for _ in 0..100 {
        count = server
            .state
            .database
            .with(|connection| connection.query_row(sql, [], |row| row.get(0)))
            .unwrap();
        if count > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    count
}

/// The device says that it has stopped playing.
async fn playback_stopped(device: &mut TestClient, samples_played: u64) {
    device
        .send(&Played {
            samples_played,
            output_delay_ms: 0,
            playback_stopped: true,
        })
        .await;
}

const CARD: &str = "root = Column([name, ok])\n\
name = TextField(\"Name\", $/form/name)\n\
ok = Button(okText, Event(\"save\", {name: $/form/name}))\n\
okText = Text(\"Save\")\n\
$/form/name = \"\"\n";

#[tokio::test]
async fn only_a_person_with_the_advanced_mode_is_told_the_tools_where_they_are_known() {
    let tool = Arc::new(FakeTool::new(
        ToolSpec {
            name: "test.look_up".to_string(),
            module: "test".to_string(),
            description: "Look something up.".to_string(),
            parameters: json!({}),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        },
        Ok(json!({ "found": true })),
    ));
    let looks_up = vec![
        AiEvent::ToolCall(ToolCall {
            id: "call-1".to_string(),
            name: "test.look_up".to_string(),
            args: json!({}),
        }),
        AiEvent::Done {
            stop: StopReason::ToolCalls,
        },
    ];
    // A goodbye: the conversation closes with this answer.
    let mut home = home(vec![looks_up, words("Goodbye. [[end]]")], vec![tool]).await;
    let (mut kitchen, kitchen_granted) =
        household_device(&home.server, &mut home.admin, "Kitchen tablet").await;

    let conversations = home.server.state.conversations.clone();
    let may_be_told = |device: &DeviceId, person: Option<&PersonId>| {
        conversations.may_be_told_tools(&Actor {
            device: device.clone(),
            person: person.cloned(),
            role: None,
        })
    };
    let (own, tablet, ada) = (
        &home.admin_granted.device,
        &kitchen_granted.device,
        &home.person,
    );
    assert!(!may_be_told(own, Some(ada)), "the setting is off at first");
    let written: SettingsWritten = home
        .admin
        .ask(&WriteSettings {
            owner: SettingOwner::Person {
                person: ada.clone(),
            },
            values: vec![SettingValue {
                setting_key: "chat_history_advanced_mode".to_string(),
                value: json!(true),
            }],
        })
        .await;
    assert!(written.denied.is_empty());
    assert!(may_be_told(own, Some(ada)));
    assert!(!may_be_told(own, None), "a guest");
    assert!(!may_be_told(tablet, Some(ada)), "nobody is recognised yet");

    speak_as_enrolled(&mut kitchen).await;
    assert!(may_be_told(tablet, Some(ada)));
    assert!(!may_be_told(tablet, None));

    // The answer sounds and is played to its end.
    loop {
        match kitchen.next_frame(Duration::from_secs(5)).await {
            Received::Binary(_) => break,
            Received::Envelope(_) => {}
            Received::Quiet | Received::Closed => panic!("the answer is spoken"),
        }
    }
    playback_stopped(&mut kitchen, 10_000_000).await;
    let used = wait_for::<ToolsUsed>(&mut kitchen, Duration::from_secs(5), &mut Vec::new())
        .await
        .expect("the tools are named");
    assert_eq!(used.tool_names, ["test.look_up"]);
    assert_eq!(used.assistant, Some(home.assistant.clone()));
    home.server.shutdown().await;
}

#[tokio::test]
async fn a_recognised_persons_card_is_answered_on_the_tablet_until_a_report() {
    let mut home = home(vec![words("Here it is."), words("Thank you.")], Vec::new()).await;
    let (mut kitchen, kitchen_granted) =
        household_device(&home.server, &mut home.admin, "Kitchen tablet").await;
    let recognised = speak_as_enrolled(&mut kitchen).await;
    assert_eq!(
        speakers_of_conversations(&home.server, 1).await,
        vec![Some(home.person.0.clone())]
    );
    // Three cards of her conversation are out on the tablet.
    home.server
        .state
        .database
        .with(|connection| {
            for card_id in ["first", "second", "third"] {
                connection.execute(
                    "INSERT INTO composed_cards (card_id, conversation_id, device_id,
                                                 card_text, from_outside, shown_at)
                     SELECT ?1, conversation_id, ?2, ?3, 0, 1 FROM conversations",
                    [card_id, &kitchen_granted.device.0, CARD],
                )?;
            }
            Ok(())
        })
        .unwrap();
    // The answer sounds and is played to its end, so its turn is over.
    loop {
        match kitchen.next_frame(Duration::from_secs(5)).await {
            Received::Binary(_) => break,
            Received::Envelope(_) => {}
            Received::Quiet | Received::Closed => panic!("the answer is spoken"),
        }
    }
    playback_stopped(&mut kitchen, 10_000_000).await;
    let press = |card_id: &str| {
        let object = |value: serde_json::Value| value.as_object().unwrap().clone();
        CardAnswer {
            card_id: CardId(card_id.to_string()),
            assistant: home.assistant.clone(),
            action_name: "save".to_string(),
            action_values: object(json!({ "name": "Ada" })),
            entered_values: object(json!({ "form": { "name": "Ada" } })),
        }
    };

    kitchen.send(&press("first")).await;
    let result = wait_for::<CardAnswerResult>(&mut kitchen, Duration::from_secs(5), &mut vec![])
        .await
        .expect("the press is answered");
    assert_eq!(result.outcome, CardAnswerOutcome::Accepted);

    // The second press waits for another turn of hers when the match is reported: once
    // that turn is over, nothing of the press is taken.
    let other_turn = home
        .server
        .state
        .conversations
        .speaker_turn(&home.assistant, Some(&home.person))
        .await;
    kitchen.send(&press("second")).await;
    let early =
        wait_for::<CardAnswerResult>(&mut kitchen, Duration::from_millis(500), &mut vec![]).await;
    assert!(early.is_none(), "the press waits");
    kitchen
        .send(&ReportWrongMatch {
            chip: recognised.chip,
        })
        .await;
    // The report has taken effect once it is stored.
    counted(&home.server, "SELECT count(*) FROM wrong_match_reports").await;
    drop(other_turn);
    // A press after the report is refused at once.
    let third = press("third");
    for waited in [true, false] {
        if !waited {
            kitchen.send(&third).await;
        }
        let result =
            wait_for::<CardAnswerResult>(&mut kitchen, Duration::from_secs(5), &mut vec![])
                .await
                .expect("the press is answered");
        assert_eq!(result.outcome, CardAnswerOutcome::CardUnknown);
    }
    let answered: i64 = home
        .server
        .state
        .database
        .with(|connection| {
            connection.query_row(
                "SELECT count(*) FROM composed_cards WHERE answer_entry_number IS NOT NULL",
                [],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!(answered, 1, "only the first press is saved");
    home.server.shutdown().await;
}

/// A tool that needs the person's approval, and the model's reply that calls it.
fn tool_that_needs_approval() -> (Arc<FakeTool>, Vec<AiEvent>) {
    let tool = Arc::new(FakeTool::new(
        ToolSpec {
            name: "test.water_plants".to_string(),
            module: "test".to_string(),
            description: "Water the plants.".to_string(),
            parameters: json!({}),
            risk: Risk::Change,
            approval: Some(ApprovalKind::Personal),
            touches_admin_matters: false,
        },
        Ok(json!({ "watered": true })),
    ));
    let asks = vec![
        AiEvent::ToolCall(ToolCall {
            id: "call-1".to_string(),
            name: "test.water_plants".to_string(),
            args: json!({}),
        }),
        AiEvent::Done {
            stop: StopReason::ToolCalls,
        },
    ];
    (tool, asks)
}

#[tokio::test]
async fn without_a_device_of_their_own_nothing_is_asked_and_the_assistant_is_told_why() {
    let (tool, asks) = tool_that_needs_approval();
    let mut home = home(vec![asks, words("I cannot do that.")], vec![tool.clone()]).await;
    let (mut kitchen, _) = household_device(&home.server, &mut home.admin, "Kitchen tablet").await;
    // The person's only device is removed.
    home.server
        .state
        .identity
        .revoke_device(&home.admin_granted.device)
        .unwrap();
    speak_as_enrolled(&mut kitchen).await;
    assert_eq!(
        counted(
            &home.server,
            "SELECT count(*) FROM conversation_entries
             WHERE role = 'tool' AND entry_text LIKE '%no device of their own%'"
        )
        .await,
        1
    );
    assert!(home.server.state.approvals.pending().unwrap().is_empty());
    assert!(tool.calls().is_empty());
    home.server.shutdown().await;
}

#[tokio::test]
async fn an_approval_of_a_wrong_match_is_answered_by_the_person_and_not_shown_on_the_tablet() {
    let (tool, asks) = tool_that_needs_approval();
    let mut home = home(
        vec![asks, words("I have asked."), words("All plants watered.")],
        vec![tool],
    )
    .await;
    let (mut kitchen, _) = household_device(&home.server, &mut home.admin, "Kitchen tablet").await;
    let recognised = speak_as_enrolled(&mut kitchen).await;
    assert_eq!(
        counted(&home.server, "SELECT count(*) FROM approval_notifications").await,
        1
    );
    // The assistant is told where it is answered.
    assert_eq!(
        counted(
            &home.server,
            "SELECT count(*) FROM conversation_entries
             WHERE role = 'tool' AND entry_text LIKE '%not on this device%'"
        )
        .await,
        1
    );
    // It goes to the person's own computer.
    let own_device = home.admin_granted.device.0.clone();
    assert!(
        counted(
            &home.server,
            &format!(
                "SELECT count(*) FROM notification_deliveries WHERE device_id = '{own_device}'"
            )
        )
        .await
            > 0
    );

    // A tap on the tablet does not answer it: not while the chip shows, not after a report.
    let notification: String = home
        .server
        .state
        .database
        .with(|connection| {
            connection.query_row(
                "SELECT notification_id FROM approval_notifications",
                [],
                |row| row.get(0),
            )
        })
        .unwrap();
    let tap = NotificationActed {
        notification_id: NotificationId(notification),
        action: NotificationAction::Approve,
        acted_at: None,
    };
    kitchen.send(&tap).await;
    wait_for::<PermissionDenied>(&mut kitchen, Duration::from_secs(5), &mut vec![])
        .await
        .expect("the tap is refused while the chip shows");
    report_wrong_match(&mut kitchen, recognised.chip).await;
    // The answer that was being spoken is cut.
    playback_stopped(&mut kitchen, 0).await;
    kitchen.send(&tap).await;
    wait_for::<PermissionDenied>(&mut kitchen, Duration::from_secs(5), &mut vec![])
        .await
        .expect("the tap is refused after the report");

    let approval = home.server.state.approvals.pending().unwrap().remove(0);
    home.server
        .state
        .approvals
        .answer(
            &approval.approval_id,
            &Answerer {
                person: Some(home.person.clone()),
                is_admin: true,
                on_household_device: false,
            },
            &home.admin_granted.device,
            ApprovalAnswer::Yes,
        )
        .await
        .unwrap();
    // The answer is in her own conversation, and nothing of it reaches the tablet.
    assert_eq!(
        counted(
            &home.server,
            "SELECT count(*) FROM conversation_entries WHERE entry_text = 'All plants watered.'"
        )
        .await,
        1
    );
    loop {
        match kitchen.next_frame(Duration::from_millis(500)).await {
            Received::Envelope(envelope) => {
                if let Some(Ok(text)) = envelope.decode::<VoiceText>() {
                    assert!(!text.append.contains("watered"), "{}", text.append);
                }
            }
            Received::Binary(_) => {}
            Received::Quiet | Received::Closed => break,
        }
    }
    home.server.shutdown().await;
}

#[tokio::test]
async fn a_household_device_is_told_who_spoke_and_a_touch_files_a_report() {
    let answer = || words("It is half past three.");
    let Home {
        server,
        mut admin,
        admin_granted,
        person,
        _folder,
        _sink,
        ..
    } = home(vec![answer(), answer(), answer(), answer()], Vec::new()).await;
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
