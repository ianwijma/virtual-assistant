//! Lists over real connections: an item the assistant's tool adds reaches a second,
//! connected device without it asking again, and a change that device makes after
//! it was cut off and reconnected is accepted and kept.

mod common;

use std::sync::Arc;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::ScriptedAiProvider;
use heem_core::lists::view::with_based_on_log;
use heem_core::lists::{
    ListView, add_item_change, change_item_change, change_list_kind_change, create_list_change,
    delete_list_change, move_out_list_change, remove_item_change, rename_list_change,
};
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_core::ports::lists::{ListKind, Lists};
use heem_protocol::devices::{HouseholdDevices, HouseholdDevicesRead};
use heem_protocol::enrolment::Done;
use heem_protocol::ids::{ChangeId, ListId, LogId, Seq, Version};
use heem_protocol::lists::{
    ListsEndShare, ListsSend, ListsSendTargets, ListsSendTargetsRead, ListsShare,
};
use heem_protocol::notifications::{ListRef, NotificationDelivered};
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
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
        about_email: None,
        conversation: None,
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

/// Read `sync.events` pages, of any log, until `done` says the events so far are enough.
async fn log_events_until(
    client: &mut TestClient,
    done: impl Fn(&[(LogId, LogEvent)]) -> bool,
) -> Vec<(LogId, LogEvent)> {
    let mut all = Vec::new();
    loop {
        let (page, _) = client.expect::<Events>().await;
        let log = page.log;
        all.extend(page.events.into_iter().map(|event| (log.clone(), event)));
        if done(&all) {
            return all;
        }
    }
}

/// The lists of one log, folded from the events of that log.
fn view_of_log(events: &[(LogId, LogEvent)], log: &LogId) -> ListView {
    ListView::from_events(
        events
            .iter()
            .filter(|(of, _)| of == log)
            .map(|(_, event)| event.clone()),
    )
}

fn has_event(events: &[(LogId, LogEvent)], log: &LogId, kind: &str) -> bool {
    events
        .iter()
        .any(|(of, event)| of == log && event.kind == kind)
}

#[tokio::test]
async fn a_list_is_made_private_and_shared_again_and_every_device_sees_it_once() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let id = |text: &str| ChangeId(text.to_string());

    // Person a on two devices, person b on one.
    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, "admin@example.org").await;
    let person_a = granted_a.person.clone().expect("a person");
    a.invite_person("member@example.org", Role::Member).await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    let granted_b = b.sign_in_personal(&sink, "member@example.org").await;
    let mut a2 = TestClient::connect(&server).await;
    a2.hello(None).await;
    a2.sign_in_personal(&sink, "admin@example.org").await;
    let household = LogId::Household;
    let private_log = LogId::Person(person_a.clone());
    a2.send(&Follow {
        from: vec![
            LogPosition {
                log: household.clone(),
                after: Seq(0),
            },
            LogPosition {
                log: private_log.clone(),
                after: Seq(0),
            },
        ],
    })
    .await;
    b.send(&follow_from(0)).await;
    let mut seen_by_b = events_until(&mut b, "list.created").await;

    // Person a makes a household list with two items.
    let list = ListId("gifts".to_string());
    let made = vec![
        create_list_change(
            id("a-create"),
            household.clone(),
            &list,
            "Gifts",
            ListKind::Checklist,
        ),
        add_item_change(id("a-add-1"), household.clone(), &list, "i1", "book"),
        add_item_change(id("a-add-2"), household.clone(), &list, "i2", "scarf"),
    ];
    let result: PushResult = a.ask(&Push { changes: made }).await;
    assert_eq!(result.accepted.len(), 3, "{result:?}");

    // Person b may not make it private: it is not theirs.
    let others = move_out_list_change(
        id("b-private"),
        household.clone(),
        &list,
        LogId::Person(granted_b.person.clone().unwrap()),
    );
    assert!(!push_stored(&mut b, others).await);

    // Person a makes it private.
    let private = move_out_list_change(
        id("a-private"),
        household.clone(),
        &list,
        private_log.clone(),
    );
    assert!(push_stored(&mut a, private).await);

    // Person b's device gets it removed, and never sees the person log.
    seen_by_b.extend(events_until(&mut b, "list.moved_out").await);
    assert!(
        ListView::from_events(seen_by_b.clone())
            .list_named("Gifts")
            .is_none()
    );
    let actor_b = server
        .state
        .identity
        .actor(&granted_b.device, granted_b.person.as_ref())
        .unwrap();
    assert!(
        !server
            .state
            .lists
            .lists(&actor_b)
            .await
            .unwrap()
            .iter()
            .any(|summary| summary.id == list)
    );
    // A change by b to the list that is not theirs to see is refused.
    let late_b = add_item_change(id("b-late"), household.clone(), &list, "i9", "sock");
    assert!(!push_stored(&mut b, late_b).await);

    // Person a's other device was offline: its item goes to the old log, and is kept
    // in the log the list is in now.
    let mut seen_by_a2 = log_events_until(&mut a2, |all| {
        has_event(all, &private_log, "list.moved_in")
            && has_event(all, &household, "list.moved_out")
    })
    .await;
    let late_a = add_item_change(id("a2-late"), household.clone(), &list, "i3", "card");
    assert!(push_stored(&mut a2, late_a).await);
    seen_by_a2.extend(
        log_events_until(&mut a2, |all| {
            has_event(all, &private_log, "list.item_added")
        })
        .await,
    );
    assert!(
        view_of_log(&seen_by_a2, &household)
            .list_named("Gifts")
            .is_none()
    );
    let in_private = view_of_log(&seen_by_a2, &private_log);
    let gifts = in_private.list_named("Gifts").expect("the private list");
    assert_eq!(in_private.lists().len(), 1);
    let texts: Vec<&str> = gifts.items.iter().map(|item| item.text.as_str()).collect();
    assert_eq!(texts, ["book", "scarf", "card"]);
    let actor_a = server
        .state
        .identity
        .actor(&granted_a.device, granted_a.person.as_ref())
        .unwrap();
    assert_eq!(
        server
            .state
            .lists
            .items(&actor_a, &list)
            .await
            .unwrap()
            .len(),
        3
    );

    // Share it with the household again: b gets it with every item.
    let share = move_out_list_change(id("a-share"), private_log.clone(), &list, household.clone());
    assert!(push_stored(&mut a, share).await);
    seen_by_b.extend(events_until(&mut b, "list.moved_in").await);
    let shared = ListView::from_events(seen_by_b);
    assert_eq!(
        shared
            .list_named("Gifts")
            .expect("shared again")
            .items
            .len(),
        3
    );
    assert!(
        server
            .state
            .lists
            .lists(&actor_b)
            .await
            .unwrap()
            .iter()
            .any(|summary| summary.id == list)
    );

    server.shutdown().await;
}

#[tokio::test]
async fn a_list_made_private_renamed_and_added_to_offline_lands_in_one_push() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let id = |text: &str| ChangeId(text.to_string());

    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, "admin@example.org").await;
    let private_log = LogId::Person(granted_a.person.clone().expect("a person"));
    let household = LogId::Household;
    let list = ListId("gifts".to_string());
    let made = vec![
        create_list_change(
            id("a-create"),
            household.clone(),
            &list,
            "Gifts",
            ListKind::Checklist,
        ),
        add_item_change(id("a-add-1"), household.clone(), &list, "i1", "book"),
    ];
    let result: PushResult = a.ask(&Push { changes: made }).await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");

    // The maker's second device follows both logs.
    let mut a2 = TestClient::connect(&server).await;
    a2.hello(None).await;
    a2.sign_in_personal(&sink, "admin@example.org").await;
    a2.send(&Follow {
        from: vec![
            LogPosition {
                log: household.clone(),
                after: Seq(0),
            },
            LogPosition {
                log: private_log.clone(),
                after: Seq(0),
            },
        ],
    })
    .await;

    // Offline: make it private, then rename it (in the log it is in now, naming the
    // move) and add an item, in one push.
    let changes = vec![
        move_out_list_change(
            id("a-private"),
            household.clone(),
            &list,
            private_log.clone(),
        ),
        rename_list_change(
            id("a-rename"),
            private_log.clone(),
            &list,
            "Secret gifts",
            Version(0),
            Some(id("a-private")),
        ),
        add_item_change(id("a-add-2"), private_log.clone(), &list, "i2", "scarf"),
    ];
    let result: PushResult = a.ask(&Push { changes }).await;
    assert_eq!(result.accepted.len(), 3, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");

    let seen = log_events_until(&mut a2, |all| {
        has_event(all, &private_log, "list.renamed")
            && has_event(all, &private_log, "list.item_added")
    })
    .await;
    let view = view_of_log(&seen, &private_log);
    let secret = view.list_named("Secret gifts").expect("renamed list");
    assert_eq!(secret.items.len(), 2);

    server.shutdown().await;
}

/// Person a on one device that follows both of their logs, signed in and ready.
async fn person_following_both_logs(
    server: &heem_server::RunningServer,
    sink: &SmtpSink,
) -> (TestClient, heem_protocol::signin::Granted) {
    let mut a = TestClient::connect(server).await;
    a.hello(None).await;
    a.set_mail_account(sink).await;
    let granted = a.sign_in_personal(sink, "admin@example.org").await;
    a.send(&Follow {
        from: vec![
            LogPosition {
                log: LogId::Household,
                after: Seq(0),
            },
            LogPosition {
                log: LogId::Person(granted.person.clone().expect("a person")),
                after: Seq(0),
            },
        ],
    })
    .await;
    (a, granted)
}

#[tokio::test]
async fn a_tick_made_offline_before_the_list_went_private_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let id = |text: &str| ChangeId(text.to_string());
    let (mut a, granted) = person_following_both_logs(&server, &sink).await;
    let private_log = LogId::Person(granted.person.clone().unwrap());
    let household = LogId::Household;
    let list = ListId("gifts".to_string());

    let made = vec![
        create_list_change(
            id("a-create"),
            household.clone(),
            &list,
            "Gifts",
            ListKind::Checklist,
        ),
        add_item_change(id("a-add-1"), household.clone(), &list, "i1", "book"),
    ];
    let result: PushResult = a.ask(&Push { changes: made }).await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");
    let seen = log_events_until(&mut a, |all| has_event(all, &household, "list.item_added")).await;
    let saw = view_of_log(&seen, &household)
        .item(&list, "i1")
        .expect("the item")
        .version;

    // The list goes private, then the tick arrives, based on the version the device saw
    // in the household log.
    let private = move_out_list_change(
        id("a-private"),
        household.clone(),
        &list,
        private_log.clone(),
    );
    assert!(push_stored(&mut a, private).await);
    let tick = change_item_change(
        id("a-tick"),
        household.clone(),
        &list,
        "i1",
        None,
        Some(true),
        saw,
        None,
    );
    assert!(push_stored(&mut a, tick).await);

    let actor = server
        .state
        .identity
        .actor(&granted.device, granted.person.as_ref())
        .unwrap();
    let on_server = server.state.lists.items(&actor, &list).await.unwrap();
    assert_eq!(on_server.len(), 1);
    assert!(on_server[0].done);

    server.shutdown().await;
}

#[tokio::test]
async fn a_private_edit_queued_before_a_round_trip_does_not_overwrite_a_household_edit() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let id = |text: &str| ChangeId(text.to_string());
    let (mut a, granted) = person_following_both_logs(&server, &sink).await;
    let private_log = LogId::Person(granted.person.clone().unwrap());
    let household = LogId::Household;
    let list = ListId("gifts".to_string());

    // The list and its item start private: the item is at version 2 there.
    let made = vec![
        create_list_change(
            id("a-create"),
            private_log.clone(),
            &list,
            "Gifts",
            ListKind::Checklist,
        ),
        add_item_change(id("a-add"), private_log.clone(), &list, "i1", "book"),
        change_item_change(
            id("a-retext"),
            private_log.clone(),
            &list,
            "i1",
            Some("book"),
            None,
            Version(2),
            None,
        ),
    ];
    let result: PushResult = a.ask(&Push { changes: made }).await;
    assert_eq!(result.accepted.len(), 3, "{result:?}");
    let seen = log_events_until(&mut a, |all| {
        has_event(all, &private_log, "list.item_changed")
    })
    .await;
    let queued_base = view_of_log(&seen, &private_log)
        .item(&list, "i1")
        .expect("the item")
        .version;

    // It is shared, a household edit lands at the same number, and it goes private again.
    let share = move_out_list_change(id("a-share"), private_log.clone(), &list, household.clone());
    assert!(push_stored(&mut a, share).await);
    let seen = log_events_until(&mut a, |all| has_event(all, &household, "list.moved_in")).await;
    let arrived = view_of_log(&seen, &household)
        .item(&list, "i1")
        .expect("the item")
        .version;
    let household_edit = change_item_change(
        id("a-household-tick"),
        household.clone(),
        &list,
        "i1",
        None,
        Some(true),
        arrived,
        None,
    );
    assert!(push_stored(&mut a, household_edit).await);
    let mut seen = seen;
    seen.extend(
        log_events_until(&mut a, |all| {
            has_event(all, &household, "list.item_changed")
        })
        .await,
    );
    let household_version = view_of_log(&seen, &household)
        .item(&list, "i1")
        .expect("the item")
        .version;
    assert_eq!(household_version, queued_base, "the numbers must meet");
    let unshare = move_out_list_change(
        id("a-private"),
        household.clone(),
        &list,
        private_log.clone(),
    );
    assert!(push_stored(&mut a, unshare).await);

    // The edit queued before all of it comes in, based on the old private version.
    let stale = change_item_change(
        id("a-stale"),
        private_log.clone(),
        &list,
        "i1",
        Some("stale"),
        None,
        queued_base,
        None,
    );
    assert!(!push_stored(&mut a, stale).await);

    // The same edit naming the log its version comes from: the numbers of the two logs
    // meet, and it is still stale, for the household edit made in between.
    let stale_named = with_based_on_log(
        change_item_change(
            id("a-stale-named"),
            private_log.clone(),
            &list,
            "i1",
            Some("stale"),
            None,
            queued_base,
            None,
        ),
        Some(private_log.clone()),
    );
    assert!(!push_stored(&mut a, stale_named).await);

    let actor = server
        .state
        .identity
        .actor(&granted.device, granted.person.as_ref())
        .unwrap();
    let on_server = server.state.lists.items(&actor, &list).await.unwrap();
    assert_eq!(on_server[0].text, "book");
    assert!(on_server[0].done);

    server.shutdown().await;
}

/// A tick based on the household's version of an item, after the list went private,
/// back to the household and private again. `named` is the log the tick says its base
/// comes from.
async fn tick_after_moves_naming(named: impl Fn(&LogId, &LogId) -> LogId) -> bool {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let id = |text: &str| ChangeId(text.to_string());
    let (mut a, granted) = person_following_both_logs(&server, &sink).await;
    let private_log = LogId::Person(granted.person.clone().unwrap());
    let household = LogId::Household;
    let list = ListId("gifts".to_string());
    let made = vec![
        create_list_change(
            id("a-create"),
            household.clone(),
            &list,
            "Gifts",
            ListKind::Checklist,
        ),
        add_item_change(id("a-add"), household.clone(), &list, "i1", "book"),
    ];
    let result: PushResult = a.ask(&Push { changes: made }).await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");
    let seen = log_events_until(&mut a, |all| has_event(all, &household, "list.item_added")).await;
    let saw = view_of_log(&seen, &household)
        .item(&list, "i1")
        .expect("the item")
        .version;
    // Private, household, private: the device was offline for all of it.
    for (name, from, to) in [
        ("m1", &household, &private_log),
        ("m2", &private_log, &household),
        ("m3", &household, &private_log),
    ] {
        let moved = move_out_list_change(id(name), from.clone(), &list, to.clone());
        assert!(push_stored(&mut a, moved).await);
    }
    let tick = with_based_on_log(
        change_item_change(
            id("a-tick"),
            private_log.clone(),
            &list,
            "i1",
            None,
            Some(true),
            saw,
            None,
        ),
        Some(named(&household, &private_log)),
    );
    let kept = push_stored(&mut a, tick).await;
    server.shutdown().await;
    kept
}

#[tokio::test]
async fn an_untouched_item_is_ticked_after_several_moves_and_only_for_a_log_the_sender_may_name() {
    // The household log it was seen in: kept, whichever departure it matches.
    assert!(tick_after_moves_naming(|household, _| household.clone()).await);
    // Another person's log cannot confirm a version.
    assert!(
        !tick_after_moves_naming(|_, _| LogId::Person(heem_protocol::ids::PersonId(
            "someone-else".to_string()
        )))
        .await
    );
}

#[tokio::test]
async fn a_resent_add_after_the_list_moved_and_the_item_was_removed_stays_removed() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let id = |text: &str| ChangeId(text.to_string());
    let (mut a, granted) = person_following_both_logs(&server, &sink).await;
    let private_log = LogId::Person(granted.person.clone().unwrap());
    let household = LogId::Household;
    let list = ListId("gifts".to_string());

    let made = vec![
        create_list_change(
            id("a-create"),
            household.clone(),
            &list,
            "Gifts",
            ListKind::Checklist,
        ),
        add_item_change(id("a-add-1"), household.clone(), &list, "i1", "book"),
    ];
    let result: PushResult = a.ask(&Push { changes: made }).await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");

    // The list goes private and the item is removed there.
    let private = move_out_list_change(
        id("a-private"),
        household.clone(),
        &list,
        private_log.clone(),
    );
    assert!(push_stored(&mut a, private).await);
    let seen = log_events_until(&mut a, |all| has_event(all, &private_log, "list.moved_in")).await;
    let saw = view_of_log(&seen, &private_log)
        .item(&list, "i1")
        .expect("the item")
        .version;
    let remove = remove_item_change(id("a-remove"), private_log.clone(), &list, "i1", saw, None);
    assert!(push_stored(&mut a, remove).await);

    // The first add's acknowledgement was lost, so the device sends it again.
    let again = add_item_change(id("a-add-1"), household.clone(), &list, "i1", "book");
    let result: PushResult = a
        .ask(&Push {
            changes: vec![again],
        })
        .await;
    assert!(result.refused.is_empty(), "{result:?}");

    let actor = server
        .state
        .identity
        .actor(&granted.device, granted.person.as_ref())
        .unwrap();
    assert!(
        server
            .state
            .lists
            .items(&actor, &list)
            .await
            .unwrap()
            .is_empty()
    );

    server.shutdown().await;
}

#[tokio::test]
async fn a_household_add_redirected_to_the_private_log_stays_removed_after_the_list_is_shared_again()
 {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let id = |text: &str| ChangeId(text.to_string());
    let (mut a, granted) = person_following_both_logs(&server, &sink).await;
    let private_log = LogId::Person(granted.person.clone().unwrap());
    let household = LogId::Household;
    let list = ListId("gifts".to_string());

    let made = create_list_change(
        id("a-create"),
        household.clone(),
        &list,
        "Gifts",
        ListKind::Checklist,
    );
    assert!(push_stored(&mut a, made).await);
    let private = move_out_list_change(
        id("a-private"),
        household.clone(),
        &list,
        private_log.clone(),
    );
    assert!(push_stored(&mut a, private).await);

    // The add was written for the household log before the device knew the list was
    // private: the server puts it in the private log.
    let add = add_item_change(id("a-add-1"), household.clone(), &list, "i1", "book");
    assert!(push_stored(&mut a, add.clone()).await);
    let seen = log_events_until(&mut a, |all| {
        has_event(all, &private_log, "list.item_added")
    })
    .await;
    assert!(!has_event(&seen, &household, "list.item_added"));

    // The list is shared again and the item is removed in the household log.
    let share = move_out_list_change(id("a-share"), private_log.clone(), &list, household.clone());
    assert!(push_stored(&mut a, share).await);
    let seen = log_events_until(&mut a, |all| has_event(all, &household, "list.moved_in")).await;
    let saw = view_of_log(&seen, &household)
        .item(&list, "i1")
        .expect("the item")
        .version;
    let remove = remove_item_change(id("a-remove"), household.clone(), &list, "i1", saw, None);
    assert!(push_stored(&mut a, remove).await);

    // The first add's acknowledgement was lost, so the device sends it again.
    let result: PushResult = a.ask(&Push { changes: vec![add] }).await;
    assert!(result.refused.is_empty(), "{result:?}");

    let actor = server
        .state
        .identity
        .actor(&granted.device, granted.person.as_ref())
        .unwrap();
    assert!(
        server
            .state
            .lists
            .items(&actor, &list)
            .await
            .unwrap()
            .is_empty()
    );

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

#[tokio::test]
async fn a_shared_list_is_changed_over_the_connection_only_while_its_owner_lets_the_person() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let id = |text: &str| ChangeId(text.to_string());

    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, "admin@example.org").await;
    let person_a = granted_a.person.clone().expect("a person");
    let person_b = a.invite_person("member@example.org", Role::Member).await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    b.sign_in_personal(&sink, "member@example.org").await;

    let list = ListId("gifts".to_string());
    let log = LogId::Person(person_a);
    let kind = ListKind::Checklist;
    let made = create_list_change(id("create"), log.clone(), &list, "Gifts", kind);
    let result: PushResult = a
        .ask(&Push {
            changes: vec![made],
        })
        .await;
    assert_eq!(result.accepted.len(), 1, "{result:?}");

    // Person b adds an item. Gives the refusal, without the id of the change.
    let mut add = async |change: &str, list: &ListId| {
        let item = format!("item-{change}");
        let change = add_item_change(id(change), log.clone(), list, &item, "pen");
        let push = Push {
            changes: vec![change],
        };
        let mut result: PushResult = b.ask(&push).await;
        assert_eq!(result.accepted.len() + result.refused.len(), 1);
        let refused = result.refused.pop();
        refused.map(|refused| (refused.current, refused.version, refused.reason))
    };
    let share = |may_change: bool| ListsShare {
        list_id: list.clone(),
        person_id: person_b.clone(),
        may_change,
    };
    // The notices of the list that person b has not lost.
    let notices = || {
        let names_a_list = |n: &heem_protocol::notifications::Notification| n.list_ref.is_some();
        server.state.notifications.ids_where(names_a_list).len()
    };

    // Not shared: the same answer as for a list that does not exist.
    let not_shared = add("c1", &list).await;
    assert!(not_shared.is_some());
    assert_eq!(not_shared, add("c2", &ListId("nowhere".to_string())).await);

    // To look at.
    let _: Done = a.ask(&share(false)).await;
    assert_eq!(notices(), 1);
    assert_eq!(add("c3", &list).await, not_shared);

    // To change.
    let _: Done = a.ask(&share(true)).await;
    assert_eq!(notices(), 1);
    assert_eq!(add("c4", &list).await, None);

    // Ended: refused, and the notice, which nobody saw, is taken back.
    let _: Done = a
        .ask(&ListsEndShare {
            list_id: list.clone(),
            person_id: person_b.clone(),
        })
        .await;
    assert_eq!(add("c5", &list).await, not_shared);
    assert_eq!(notices(), 0);

    // The change that was stored is sent again, as when its answer was lost: it stands.
    assert_eq!(add("c4", &list).await, None);
    let actor = server
        .state
        .identity
        .actor(&granted_a.device, granted_a.person.as_ref())
        .unwrap();
    let items = server.state.lists.items(&actor, &list).await.unwrap();
    assert_eq!(items.len(), 1);

    server.shutdown().await;
}

#[tokio::test]
async fn a_list_is_sent_to_the_persons_other_device_and_a_private_list_is_not_sent_by_others() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let id = |text: &str| ChangeId(text.to_string());

    // Person a on two devices, person b on one.
    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, "admin@example.org").await;
    let person_a = granted_a.person.clone().expect("a person");
    server
        .state
        .identity
        .set_person_name(&person_a, "Ada")
        .unwrap();
    a.invite_person("member@example.org", Role::Member).await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    b.sign_in_personal(&sink, "member@example.org").await;
    let mut a2 = TestClient::connect(&server).await;
    a2.hello(None).await;
    let granted_a2 = a2.sign_in_personal(&sink, "admin@example.org").await;

    // A household list and a private list of person a.
    let household_list = ListId("gifts".to_string());
    let private_list = ListId("secret".to_string());
    let private_log = LogId::Person(person_a.clone());
    let result: PushResult = a
        .ask(&Push {
            changes: vec![
                create_list_change(
                    id("create-gifts"),
                    LogId::Household,
                    &household_list,
                    "Gifts",
                    ListKind::Checklist,
                ),
                create_list_change(
                    id("create-secret"),
                    private_log,
                    &private_list,
                    "Secret",
                    ListKind::Checklist,
                ),
            ],
        })
        .await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");

    // Device a reads the targets: its person's other device only, for either list.
    for list in [&household_list, &private_list] {
        let targets: ListsSendTargets = a
            .ask(&ListsSendTargetsRead {
                list_id: list.clone(),
            })
            .await;
        assert_eq!(targets.devices.len(), 1, "{targets:?}");
        assert_eq!(targets.devices[0].device_id, granted_a2.device);
    }

    // Both are a person's own, so none is named as a device of the household.
    let household: HouseholdDevices = a.ask(&HouseholdDevicesRead {}).await;
    assert!(household.household_devices.is_empty(), "{household:?}");

    // Device a sends the household list to its other device, which gets a notice that
    // names the list and the sender, and opens the list.
    let _: Done = a
        .ask(&ListsSend {
            list_id: household_list.clone(),
            device_id: granted_a2.device.clone(),
        })
        .await;
    let (delivered, _) = a2.expect::<NotificationDelivered>().await;
    let notice = delivered.notification;
    assert_eq!(notice.title, "Gifts");
    assert_eq!(
        notice.body, "Sent by Ada from admin@example.org laptop",
        "{notice:?}"
    );
    assert_eq!(
        notice.list_ref,
        Some(ListRef {
            list_id: household_list.clone()
        })
    );

    // Person b cannot read or send person a's private list.
    let denied: PermissionDenied = b
        .ask(&ListsSend {
            list_id: private_list.clone(),
            device_id: granted_a2.device.clone(),
        })
        .await;
    assert!(!denied.reason.is_empty());
    let denied: PermissionDenied = b
        .ask(&ListsSendTargetsRead {
            list_id: private_list.clone(),
        })
        .await;
    assert!(!denied.reason.is_empty());

    // Person b may not send even a household list to another person's device.
    let denied: PermissionDenied = b
        .ask(&ListsSend {
            list_id: household_list,
            device_id: granted_a2.device,
        })
        .await;
    assert!(!denied.reason.is_empty());

    server.shutdown().await;
}
