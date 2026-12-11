//! Timers over a real connection: a timer the assistant's tool sets rings on the
//! device that asked, as a notification of the timer kind.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::ScriptedAiProvider;
use heem_core::lists::add_item_change;
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_protocol::ids::{ChangeId, ListId, LogId, Seq, Timestamp, Version};
use heem_protocol::notifications::{NotificationDelivered, NotificationKind};
use heem_protocol::people::Role;
use heem_protocol::signin::Granted;
use heem_protocol::sync::{Change, Events, Follow, LogEvent, LogPosition, Push, PushResult};
use heem_protocol::timers::{TimerKind, TimerSet};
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

/// Read `sync.events` messages of the household log until every kind in `kinds` is among
/// them. Returns all the events read.
async fn events_until_all(client: &mut TestClient, kinds: &[&str]) -> Vec<LogEvent> {
    let mut all = Vec::new();
    while !kinds
        .iter()
        .all(|kind| all.iter().any(|event: &LogEvent| event.kind == *kind))
    {
        let (page, _) = tokio::time::timeout(Duration::from_secs(15), client.expect::<Events>())
            .await
            .expect("the events arrive");
        assert_eq!(page.log, LogId::Household);
        all.extend(page.events);
    }
    all
}

fn follow_household_from(after: u64) -> Follow {
    Follow {
        from: vec![LogPosition {
            log: LogId::Household,
            after: Seq(after),
        }],
    }
}

fn timer_set_change(change: &str, temporary: &str, granted: &Granted, label: &str) -> Change {
    let device = &granted.device;
    let set = TimerSet {
        timer_id: heem_protocol::ids::TimerId(temporary.to_string()),
        temporary_timer_id: Some(temporary.to_string()),
        timer_kind: TimerKind::Timer,
        label: label.to_string(),
        owner_person_id: None,
        set_by_person_id: granted.person.clone(),
        set_on_device_id: device.clone(),
        ring_on_device_id: None,
        duration_ms: Some(600_000),
        minute_of_day: None,
        repeat_weekdays: Vec::new(),
        next_due_at: Some(Timestamp(4_000_000_000_000)),
        created_at: Timestamp(1),
    };
    Change {
        change: ChangeId(change.to_string()),
        log: LogId::Household,
        record_key: Some(format!("timer:{temporary}")),
        based_on: None,
        kind: "timer.set".to_string(),
        data: serde_json::to_value(set).unwrap(),
    }
}

#[tokio::test]
async fn a_timer_and_a_list_item_one_client_pushes_reach_a_second_even_after_a_cut_off() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, "admin@example.org").await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    a.invite_person("member@example.org", Role::Member).await;
    let granted_b: Granted = b.sign_in_personal(&sink, "member@example.org").await;
    b.send(&follow_household_from(0)).await;
    let mut seen = events_until_all(&mut b, &["list.created"]).await;

    // A sets a timer (offline id) and adds an item, in one push.
    let shopping = ListId("list-shopping".to_string());
    let result: PushResult = a
        .ask(&Push {
            changes: vec![
                timer_set_change("a-timer-1", "tmp-1", &granted_a, "Eggs"),
                add_item_change(
                    ChangeId("a-item-1".to_string()),
                    LogId::Household,
                    &shopping,
                    "item-1",
                    "milk",
                ),
            ],
        })
        .await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");

    // B gets both. The timer is under the id the server made, and names the temporary one.
    seen.extend(events_until_all(&mut b, &["timer.set", "list.item_added"]).await);
    let timer_set = seen.iter().find(|e| e.kind == "timer.set").unwrap();
    let real_key = timer_set.record_key.clone().unwrap();
    assert_ne!(real_key, "timer:tmp-1");
    assert!(real_key.starts_with("timer:"));
    let real_id = real_key.trim_start_matches("timer:").to_string();
    let stored: TimerSet = serde_json::from_value(timer_set.data.clone()).unwrap();
    assert_eq!(stored.timer_id.0, real_id);
    assert_eq!(stored.temporary_timer_id.as_deref(), Some("tmp-1"));

    // A pauses it, still naming the temporary id. B sees the pause under the real id.
    let pause = Change {
        change: ChangeId("a-pause-1".to_string()),
        log: LogId::Household,
        record_key: Some("timer:tmp-1".to_string()),
        based_on: Some(Version(0)),
        kind: "timer.paused".to_string(),
        data: json!({ "timer_id": "tmp-1", "remaining_ms": 500_000 }),
    };
    let result: PushResult = a
        .ask(&Push {
            changes: vec![pause],
        })
        .await;
    assert_eq!(result.accepted.len(), 1, "{result:?}");
    let paused = events_until_all(&mut b, &["timer.paused"]).await;
    let paused = paused.iter().find(|e| e.kind == "timer.paused").unwrap();
    assert_eq!(paused.record_key.as_deref(), Some(real_key.as_str()));
    assert_eq!(paused.data["timer_id"], real_id);
    assert_eq!(paused.data["remaining_ms"], 500_000);
    seen.push(paused.clone());
    let last_seq = seen.iter().map(|event| event.seq.0).max().unwrap();

    // B is cut off. A sets a second timer and adds a second item meanwhile.
    drop(b);
    let result: PushResult = a
        .ask(&Push {
            changes: vec![
                timer_set_change("a-timer-2", "tmp-2", &granted_a, "Tea"),
                add_item_change(
                    ChangeId("a-item-2".to_string()),
                    LogId::Household,
                    &shopping,
                    "item-2",
                    "bread",
                ),
            ],
        })
        .await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");

    // B reconnects and follows from its position: both arrive.
    let mut b = TestClient::connect(&server).await;
    b.hello(Some(&granted_b.credential)).await;
    b.send(&follow_household_from(last_seq)).await;
    let caught_up = events_until_all(&mut b, &["timer.set", "list.item_added"]).await;
    assert!(caught_up.iter().all(|event| event.seq.0 > last_seq));
    let second: TimerSet = serde_json::from_value(
        caught_up
            .iter()
            .find(|e| e.kind == "timer.set")
            .unwrap()
            .data
            .clone(),
    )
    .unwrap();
    assert_eq!(second.label, "Tea");
    assert_eq!(second.temporary_timer_id.as_deref(), Some("tmp-2"));
    assert_ne!(second.timer_id.0, "tmp-2");
}
