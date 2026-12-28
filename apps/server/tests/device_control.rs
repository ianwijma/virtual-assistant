//! Device control against the real server: "open the settings", said to one
//! device, reaches that device only. The turn is a real one: the typed words
//! start it, the scripted model calls the module's tool, and the gateway runs it.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::client::{Received, TestClient};
use common::{SmtpSink, start_server};
use heem_core::fakes::ScriptedAiProvider;
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_protocol::device_control::{
    DeviceCommand, DeviceCommandKind, DeviceCommandOutcome, DeviceCommandResult,
};
use heem_protocol::session::Capabilities;
use heem_protocol::voice::{DeviceState, Typed, VoiceState};
use heem_server::assistants::NewAssistant;
use serde_json::json;

#[tokio::test]
async fn open_the_settings_reaches_only_the_device_that_was_spoken_to() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    // Device A is the desktop that is spoken to; device B is a second paired
    // device of the same person.
    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a
        .sign_in_personal_with(
            &sink,
            "admin@example.org",
            Capabilities {
                open_settings: true,
                ..Capabilities::default()
            },
        )
        .await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    let granted_b = b.sign_in_personal(&sink, "admin@example.org").await;
    assert_ne!(granted_a.device, granted_b.device);

    let assistant = server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Heem",
            "scripted",
            "test-model",
        ))
        .unwrap();
    server.state.conversations.providers().insert(
        "scripted",
        Arc::new(ScriptedAiProvider::new(vec![
            vec![
                AiEvent::ToolCall(ToolCall {
                    id: "call-1".to_string(),
                    name: "open_device_settings".to_string(),
                    args: json!({}),
                }),
                AiEvent::Done {
                    stop: StopReason::ToolCalls,
                },
            ],
            vec![
                AiEvent::Text("The settings are open.".to_string()),
                AiEvent::Done {
                    stop: StopReason::Finished,
                },
            ],
        ])),
    );

    a.send(&Typed {
        about_email: None,
        conversation: None,
        assistant: assistant.id.clone(),
        text: "Open the settings".to_string(),
    })
    .await;
    let mut commands = Vec::new();
    loop {
        let envelope = a.next_envelope().await.expect("still connected");
        if let Some(Ok(received)) = envelope.decode::<DeviceCommand>() {
            commands.push(received.command);
            // The desktop opened its settings and says so.
            a.send(&DeviceCommandOutcome {
                command_key: received.command_key,
                outcome: DeviceCommandResult::Done,
            })
            .await;
        }
        if let Some(Ok(state)) = envelope.decode::<VoiceState>()
            && state.state == DeviceState::Idle
        {
            break;
        }
    }

    assert_eq!(commands, vec![DeviceCommandKind::OpenSettings]);
    // Device B gets everything that is waiting for it, and none of it is the command.
    while !matches!(
        b.next_frame(Duration::from_millis(500)).await,
        Received::Quiet
    ) {}
    assert!(!b.has_seen::<DeviceCommand>(), "{:?}", b.seen());
}
