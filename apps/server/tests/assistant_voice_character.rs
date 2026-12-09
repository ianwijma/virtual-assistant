//! An assistant keeps its wake phrases, voice and figure across a restart, and
//! a device is told its wake phrases.

mod common;

use std::collections::BTreeMap;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::assistants::{AssignedWakePhrase, AssistantsAssigned};
use heem_server::assistants::{AssistantFigure, AssistantWakePhrase, NewAssistant};

#[tokio::test]
async fn an_assistant_keeps_its_voice_and_character_and_a_device_is_told_its_phrases() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    let granted = client.sign_in_personal(&sink, "admin@example.org").await;

    let created = server
        .state
        .assistants
        .create(NewAssistant {
            wake_phrases: vec![
                AssistantWakePhrase {
                    phrase: "Hey Jeff".to_string(),
                    other_spellings: vec!["Hay Jeff".to_string()],
                },
                AssistantWakePhrase {
                    phrase: "Okay Jeff".to_string(),
                    other_spellings: Vec::new(),
                },
            ],
            voice_id: Some("voice-one".to_string()),
            figure: Some(AssistantFigure {
                figure_id: "axolotl".to_string(),
                choices: BTreeMap::from([("colour".to_string(), "gold".to_string())]),
            }),
            ..NewAssistant::default_household("Jeff", "scripted", "test-model")
        })
        .unwrap();
    drop(client);
    server.shutdown().await;

    let server = start_server(folder.path()).await;
    let kept = server.state.assistants.get(&created.id).unwrap();
    assert_eq!(kept, Some(created.clone()));

    let mut device = TestClient::connect(&server).await;
    device.hello(Some(&granted.credential)).await;
    let (assigned, _) = device.expect::<AssistantsAssigned>().await;
    let entry = assigned
        .assistants
        .iter()
        .find(|assistant| assistant.assistant == created.id)
        .expect("the device is told the assistant");
    assert_eq!(
        entry.wake_phrases,
        vec![
            AssignedWakePhrase {
                spellings: vec!["Hey Jeff".to_string(), "Hay Jeff".to_string()],
            },
            AssignedWakePhrase {
                spellings: vec!["Okay Jeff".to_string()],
            },
        ]
    );
    server.shutdown().await;
}
