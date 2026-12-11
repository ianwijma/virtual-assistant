//! Timers over a real connection: a timer the assistant's tool sets rings on the
//! device that asked, as a notification of the timer kind.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::ScriptedAiProvider;
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_protocol::notifications::{NotificationDelivered, NotificationKind};
use heem_protocol::voice::Typed;
use heem_server::assistants::NewAssistant;
use serde_json::json;

#[tokio::test]
async fn a_timer_the_tool_sets_rings_on_the_device_as_a_timer_notification() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut device = TestClient::connect(&server).await;
    device.hello(None).await;
    device.set_mail_account(&sink).await;
    device.sign_in_personal(&sink, "admin@example.org").await;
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
                    name: "timers.set_timer".to_string(),
                    args: json!({ "duration_seconds": 1, "label": "Eggs" }),
                }),
                AiEvent::Done {
                    stop: StopReason::ToolCalls,
                },
            ],
            vec![
                AiEvent::Text("Timer set.".to_string()),
                AiEvent::Done {
                    stop: StopReason::Finished,
                },
            ],
        ])),
    );

    device
        .send(&Typed {
            assistant: assistant.id.clone(),
            text: "Set a timer for one second".to_string(),
        })
        .await;

    let (delivered, _) = tokio::time::timeout(
        Duration::from_secs(15),
        device.expect::<NotificationDelivered>(),
    )
    .await
    .expect("the timer rings");
    assert_eq!(delivered.notification.kind, NotificationKind::Timer);
    let ring = delivered
        .notification
        .timer_ring
        .expect("the ring names its timer");
    assert!(!ring.timer_id.0.is_empty());
    assert!(ring.due_at.0 > 0);
}
