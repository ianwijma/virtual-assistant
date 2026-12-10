//! Lists over real connections: an item the assistant's tool adds reaches a second,
//! connected device without it asking again, and a change that device makes after
//! it was cut off and reconnected is accepted and kept.

mod common;

use std::sync::Arc;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::ScriptedAiProvider;
use heem_core::lists::{ListView, change_item_change};
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_core::ports::lists::Lists;
use heem_protocol::ids::{ChangeId, ListId, LogId, Seq};
use heem_protocol::people::Role;
use heem_protocol::signin::Granted;
use heem_protocol::sync::{Events, Follow, LogEvent, LogPosition, Push, PushResult};
use heem_protocol::voice::{DeviceState, Typed, VoiceState};
use heem_server::assistants::NewAssistant;
use serde_json::json;

/// Read `sync.events` messages until `view` holds an event of this kind.
async fn events_until(client: &mut TestClient, kind: &str) -> Vec<LogEvent> {
    let mut all = Vec::new();
    loop {
        let (page, _) = client.expect::<Events>().await;
        assert_eq!(page.log, LogId::Household);
        all.extend(page.events);
        if all.iter().any(|event| event.kind == kind) {
            return all;
        }
    }
}

fn follow_from(after: u64) -> Follow {
    Follow {
        from: vec![LogPosition {
            log: LogId::Household,
            after: Seq(after),
        }],
    }
}

#[tokio::test]
async fn a_tool_added_item_reaches_a_connected_device_and_its_offline_tick_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let email = "admin@example.org";

    // Device a, which the assistant answers.
    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, email).await;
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
                    name: "lists.add_item".to_string(),
                    args: json!({ "list": "Shopping", "text": "eggs" }),
                }),
                AiEvent::Done {
                    stop: StopReason::ToolCalls,
                },
            ],
            vec![
                AiEvent::Text("Added.".to_string()),
                AiEvent::Done {
                    stop: StopReason::Finished,
                },
            ],
        ])),
    );

    // Device b connects over its own connection and catches up.
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    a.invite_person("member@example.org", Role::Member).await;
    let granted_b: Granted = b.sign_in_personal(&sink, "member@example.org").await;
    b.send(&follow_from(0)).await;
    let mut seen = events_until(&mut b, "list.created").await;
    assert!(!seen.iter().any(|event| event.kind == "list.item_added"));

    // The assistant's tool adds eggs, on device a's request.
    a.send(&Typed {
        assistant: assistant.id.clone(),
        text: "Add eggs to the shopping list".to_string(),
    })
    .await;

    // Device b is woken and gets the event on its open connection, unasked.
    seen.extend(events_until(&mut b, "list.item_added").await);
    let view = ListView::from_events(seen.clone());
    let list = view.list_named("Shopping").expect("the list").id.clone();
    let items = &view.list_named("Shopping").unwrap().items;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].text, "eggs");
    let item = items[0].clone();
    let last_seq = seen.last().unwrap().seq.0;

    // Let a's turn end so it does not run into the next steps.
    loop {
        let (state, _) = a.expect::<VoiceState>().await;
        if state.state == DeviceState::Idle {
            break;
        }
    }

    // Device b is cut off, then reconnects with its credential and follows from where it was.
    drop(b);
    let mut b = TestClient::connect(&server).await;
    b.hello(Some(&granted_b.credential)).await;
    b.send(&follow_from(last_seq)).await;
    let tick = change_item_change(
        ChangeId("b-tick".to_string()),
        LogId::Household,
        &list,
        &item.id,
        None,
        Some(true),
        item.version,
        None,
    );
    let result: PushResult = b
        .ask(&Push {
            changes: vec![tick],
        })
        .await;
    assert_eq!(result.accepted.len(), 1, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");

    // The server kept it.
    let actor = server
        .state
        .identity
        .actor(&granted_a.device, granted_a.person.as_ref())
        .unwrap();
    let on_server = server
        .state
        .lists
        .items(&actor, &ListId(list.0.clone()))
        .await
        .unwrap();
    assert_eq!(on_server.len(), 1);
    assert_eq!(on_server[0].text, "eggs");
    assert!(on_server[0].done);
}
