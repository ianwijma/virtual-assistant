//! The model's instructions, seen in the requests a real server sends.

mod common;

use std::sync::Arc;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::ScriptedAiProvider;
use heem_core::ports::ai::{AiEvent, ChatRole, StopReason};
use heem_protocol::Envelope;
use heem_protocol::session::Capabilities;
use heem_protocol::voice::{DeviceState, Typed, VoiceState};
use heem_server::assistants::NewAssistant;
use heem_server::harness::instructions::instructions;

fn finished_turn(words: &str) -> Vec<AiEvent> {
    vec![
        AiEvent::Text(words.to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]
}

#[tokio::test]
async fn a_turn_carries_the_harness_instructions_with_the_assistants_personality() {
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
            personality: Some("You talk like a famous chef and help in the kitchen.".into()),
            ..NewAssistant::default_household("Heem", "scripted", "test-model")
        })
        .unwrap();
    let provider = Arc::new(ScriptedAiProvider::new(vec![
        finished_turn("Hello."),
        finished_turn("Still here."),
    ]));
    server
        .state
        .conversations
        .providers()
        .insert("scripted", provider.clone());

    for text in ["Hi", "Are you there?"] {
        client
            .send(&Typed {
                assistant: assistant.id.clone(),
                text: text.to_string(),
            })
            .await;
        loop {
            let envelope: Envelope = client.next_envelope().await.expect("still connected");
            if let Some(Ok(state)) = envelope.decode::<VoiceState>()
                && state.state == DeviceState::Idle
            {
                break;
            }
        }
    }

    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    // The test client says hello with no capabilities.
    let expected = instructions(&assistant, &Capabilities::default());
    for request in &requests {
        let first = &request.messages[0];
        assert_eq!(first.role, ChatRole::System);
        assert_eq!(first.text, expected);
        assert!(!first.text.contains("Device capabilities:"));
    }
    assert!(expected.contains(
        "Your personality and purpose:\nYou talk like a famous chef and help in the kitchen."
    ));
    assert_eq!(requests[0].messages[0].text, requests[1].messages[0].text);
}
