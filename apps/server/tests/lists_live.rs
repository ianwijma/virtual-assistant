//! Lists over real connections: an item the assistant's tool adds reaches a second,
//! connected device without it asking again, and a change that device makes after
//! it was cut off and reconnected is accepted and kept.

mod common;

use std::sync::Arc;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::ScriptedAiProvider;
use heem_core::lists::{
    ListView, add_item_change, change_item_change, change_list_kind_change, create_list_change,
    delete_list_change, remove_item_change, rename_list_change,
};
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_core::ports::lists::{ListKind, Lists};
use heem_protocol::ids::{ChangeId, ListId, LogId, Seq, Version};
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

/// Push one change from `client` and say whether the server stored it.
async fn push_stored(client: &mut TestClient, change: heem_protocol::sync::Change) -> bool {
    let result: PushResult = client
        .ask(&Push {
            changes: vec![change],
        })
        .await;
    if result.accepted.len() == 1 {
        assert!(result.refused.is_empty(), "{result:?}");
        true
    } else {
        assert_eq!(result.refused.len(), 1, "{result:?}");
        false
    }
}

#[tokio::test]
async fn a_device_renames_a_list_removes_an_item_and_deletes_it_and_a_second_client_sees_each() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, "admin@example.org").await;
    a.invite_person("member@example.org", Role::Member).await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    b.sign_in_personal(&sink, "member@example.org").await;
    b.send(&follow_from(0)).await;
    let mut seen = events_until(&mut b, "list.created").await;
    let list = ListView::from_events(seen.clone())
        .list_named("Shopping")
        .expect("the Shopping list")
        .id
        .clone();
    let list_version = ListView::from_events(seen.clone())
        .list_named("Shopping")
        .unwrap()
        .version;

    let actor = server
        .state
        .identity
        .actor(&granted_a.device, granted_a.person.as_ref())
        .unwrap();

    // Device a adds two items; b sees them.
    for (change, item, text) in [("a-add-1", "i1", "eggs"), ("a-add-2", "i2", "milk")] {
        let added = add_item_change(
            ChangeId(change.to_string()),
            LogId::Household,
            &list,
            item,
            text,
        );
        assert!(push_stored(&mut a, added).await);
    }

    // Rename.
    let renamed = rename_list_change(
        ChangeId("a-rename".to_string()),
        LogId::Household,
        &list,
        "Groceries",
        list_version,
        None,
    );
    assert!(push_stored(&mut a, renamed).await);
    seen.extend(events_until(&mut b, "list.renamed").await);
    let view = ListView::from_events(seen.clone());
    let renamed_list = view.list_named("Groceries").expect("renamed");
    assert_eq!(renamed_list.items.len(), 2);
    let created_version = list_version;
    let list_version = renamed_list.version;
    let item_version = view.base_for(&list, "i1");
    let summaries = server.state.lists.lists(&actor).await.unwrap();
    assert!(summaries.iter().any(|summary| summary.name == "Groceries"));

    // A rename based on the old version is refused: the first change stands.
    let stale = rename_list_change(
        ChangeId("a-rename-stale".to_string()),
        LogId::Household,
        &list,
        "Food",
        created_version,
        None,
    );
    assert!(!push_stored(&mut a, stale).await);

    // Remove one item.
    let removed = remove_item_change(
        ChangeId("a-remove".to_string()),
        LogId::Household,
        &list,
        "i1",
        item_version,
        None,
    );
    assert!(push_stored(&mut a, removed).await);
    seen.extend(events_until(&mut b, "list.item_removed").await);
    let view = ListView::from_events(seen.clone());
    let items = &view.list_named("Groceries").unwrap().items;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id, "i2");
    let on_server = server.state.lists.items(&actor, &list).await.unwrap();
    assert_eq!(on_server.len(), 1);
    assert_eq!(on_server[0].text, "milk");

    // Delete the list: its items go with it.
    let deleted = delete_list_change(
        ChangeId("a-delete".to_string()),
        LogId::Household,
        &list,
        list_version,
        None,
    );
    assert!(push_stored(&mut a, deleted).await);
    seen.extend(events_until(&mut b, "list.deleted").await);
    assert!(
        ListView::from_events(seen.clone())
            .list_named("Groceries")
            .is_none()
    );
    let summaries = server.state.lists.lists(&actor).await.unwrap();
    assert!(!summaries.iter().any(|summary| summary.id == list));
    // Its items are gone with it: the list is not found any more.
    assert!(server.state.lists.items(&actor, &list).await.is_err());

    // A later event for the deleted list is refused.
    let late = add_item_change(
        ChangeId("a-late".to_string()),
        LogId::Household,
        &list,
        "i3",
        "late",
    );
    assert!(!push_stored(&mut a, late).await);

    server.shutdown().await;
}

#[tokio::test]
async fn a_list_made_edited_and_emptied_offline_lands_in_one_push() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, "admin@example.org").await;
    a.invite_person("member@example.org", Role::Member).await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    b.sign_in_personal(&sink, "member@example.org").await;
    b.send(&follow_from(0)).await;
    let mut seen = events_until(&mut b, "list.created").await;

    // One offline push: make a list, add two items, remove one, rename the list, make it
    // a note. Each edit names the device's own latest change to the record.
    let list = ListId("offline-list".to_string());
    let id = |text: &str| ChangeId(text.to_string());
    let changes = vec![
        create_list_change(
            id("o-create"),
            LogId::Household,
            &list,
            "Trip",
            ListKind::Checklist,
        ),
        add_item_change(id("o-add-1"), LogId::Household, &list, "i1", "tent"),
        add_item_change(id("o-add-2"), LogId::Household, &list, "i2", "stove"),
        remove_item_change(
            id("o-remove"),
            LogId::Household,
            &list,
            "i1",
            Version(0),
            Some(id("o-add-1")),
        ),
        rename_list_change(
            id("o-rename"),
            LogId::Household,
            &list,
            "Camping",
            Version(0),
            Some(id("o-create")),
        ),
        change_list_kind_change(
            id("o-kind"),
            LogId::Household,
            &list,
            ListKind::Note,
            Version(0),
            Some(id("o-rename")),
        ),
    ];
    let result: PushResult = a.ask(&Push { changes }).await;
    assert_eq!(result.accepted.len(), 6, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");

    seen.extend(events_until(&mut b, "list.kind_changed").await);
    let view = ListView::from_events(seen);
    let camping = view.list_named("Camping").expect("renamed list");
    assert_eq!(camping.kind, ListKind::Note);
    assert_eq!(camping.items.len(), 1);
    assert_eq!(camping.items[0].text, "stove");

    let actor = server
        .state
        .identity
        .actor(&granted_a.device, granted_a.person.as_ref())
        .unwrap();
    let on_server = server.state.lists.items(&actor, &list).await.unwrap();
    assert_eq!(on_server.len(), 1);
    assert_eq!(on_server[0].text, "stove");

    // An edit that names an older change than the latest is refused.
    let stale = rename_list_change(
        id("o-rename-stale"),
        LogId::Household,
        &list,
        "Nope",
        Version(0),
        Some(id("o-create")),
    );
    assert!(!push_stored(&mut a, stale).await);

    server.shutdown().await;
}
