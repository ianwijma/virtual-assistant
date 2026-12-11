//! Timers over a real connection: a timer the assistant's tool sets rings on the
//! device that asked, as a notification of the timer kind.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::{ScriptedAiProvider, memory_sync_stores};
use heem_core::lists::add_item_change;
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use heem_core::ports::permission::Actor;
use heem_core::sync::SyncClient;
use heem_core::timers::Timers;
use heem_core::timers::device::DeviceTimers;
use heem_core::timers::store::{DeviceTimerStore, MemoryDeviceTimerStore};
use heem_protocol::ids::{ChangeId, ListId, LogId, Seq, Timestamp, Version};
use heem_protocol::notifications::{NotificationDelivered, NotificationKind, Section};
use heem_protocol::people::Role;
use heem_protocol::session::{Capabilities, Hello, PROTOCOL_VERSION, Welcome};
use heem_protocol::signin::Granted;
use heem_protocol::sync::{Change, Events, Follow, LogEvent, LogPosition, Push, PushResult};
use heem_protocol::timers::{TimerKind, TimerSet, TimerState};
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

fn now_ms() -> Timestamp {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    Timestamp(since.as_millis() as i64)
}

/// Read events of the household log into the device's copy until one of `kind` is in.
async fn take_events_into(
    client: &mut TestClient,
    sync: &SyncClient,
    timers: &DeviceTimers,
    kind: &str,
) {
    let mut found = false;
    while !found {
        let (page, _) = tokio::time::timeout(Duration::from_secs(15), client.expect::<Events>())
            .await
            .expect("the events arrive");
        found = page.events.iter().any(|event| event.kind == kind);
        for event in &page.events {
            timers.apply(event).await.unwrap();
        }
        sync.on_events(page).await.unwrap();
    }
}

#[tokio::test]
async fn a_cut_off_device_fires_its_due_timer_and_does_not_ring_again() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut device = TestClient::connect(&server).await;
    device.hello(None).await;
    device.set_mail_account(&sink).await;
    let granted = device.sign_in_personal(&sink, "admin@example.org").await;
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
                    args: json!({ "duration_seconds": 2, "label": "Eggs" }),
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

    // The device: the sync client and its timers, on memory stores.
    let sync = SyncClient::new(memory_sync_stores());
    let counter = AtomicU64::new(0);
    let store = Arc::new(MemoryDeviceTimerStore::new());
    let timers = DeviceTimers::new(
        granted.device.clone(),
        store.clone(),
        Arc::new(move || format!("id-{}", counter.fetch_add(1, Ordering::SeqCst))),
    );
    let (follow, push) = sync.on_connected().await.unwrap();
    assert!(push.is_none());
    device.send(&follow).await;
    device
        .send(&Typed {
            assistant: assistant.id.clone(),
            text: "Set a timer for two seconds".to_string(),
        })
        .await;
    take_events_into(&mut device, &sync, &timers, "timer.set").await;
    let row = store.all().await.unwrap().remove(0);
    let due_at = row.next_due_at.expect("the timer is running");

    // The device is cut off and the timer falls due meanwhile. The server queues its own
    // ring for the device (decision 1182).
    drop(device);
    let wait = (due_at.0 - now_ms().0).max(0) as u64 + 1_800;
    tokio::time::sleep(Duration::from_millis(wait)).await;

    // The device rings it by itself, once.
    let now = now_ms();
    let due = timers.due(now).await.unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].timer_id, row.timer_id);
    let change = timers.rang_here(&row.timer_id, due_at, now).await.unwrap();
    assert_eq!(change.kind, "timer.rang");
    let rang_change = change.change.clone();
    sync.change(change).await.unwrap();
    assert!(timers.due(now).await.unwrap().is_empty());

    // It reconnects: follow and push, as `on_connected` says.
    let mut device = TestClient::connect(&server).await;
    device
        .send(&Hello {
            version: PROTOCOL_VERSION,
            app_version: "test".to_string(),
            credential: Some(granted.credential.clone()),
            capabilities: Capabilities::default(),
        })
        .await;
    let mut delivered = Vec::new();
    let mut events = Vec::new();
    let mut push_result = None;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        let finished =
            push_result.is_some() && events.iter().any(|e: &LogEvent| e.kind == "timer.rang");
        let patience = if finished {
            Duration::from_millis(300)
        } else {
            deadline.saturating_duration_since(tokio::time::Instant::now())
        };
        let Ok(envelope) = tokio::time::timeout(patience, device.next_envelope()).await else {
            assert!(finished, "the server answers the push");
            break;
        };
        let envelope = envelope.expect("the connection stays open");
        if envelope.decode::<Welcome>().is_some() {
            let (follow, push) = sync.on_connected().await.unwrap();
            device.send(&follow).await;
            device
                .send(&push.expect("the ring waits in the outbox"))
                .await;
        } else if let Some(Ok(message)) = envelope.decode::<NotificationDelivered>() {
            delivered.push(message);
        } else if let Some(Ok(page)) = envelope.decode::<Events>() {
            for event in &page.events {
                timers.apply(event).await.unwrap();
            }
            events.extend(page.events.clone());
            sync.on_events(page).await.unwrap();
        } else if let Some(Ok(result)) = envelope.decode::<PushResult>() {
            push_result = Some(result);
        }
    }

    // The push was taken, and the outbox is empty.
    let result = push_result.unwrap();
    assert!(result.refused.is_empty(), "{result:?}");
    assert_eq!(result.accepted.len(), 1);
    assert_eq!(result.accepted[0].change, rang_change);
    sync.on_push_result(result).await.unwrap();
    assert!(sync.waiting().await.unwrap().is_empty());

    // The queued ring arrives and names its timer and due time: the device drops it.
    let rings: Vec<_> = delivered
        .iter()
        .filter(|message| message.notification.kind == NotificationKind::Timer)
        .collect();
    assert_eq!(rings.len(), 1, "the queued ring is delivered once");
    let ring = rings[0]
        .notification
        .timer_ring
        .clone()
        .expect("it names its timer");
    assert_eq!(ring.timer_id, row.timer_id);
    assert_eq!(ring.due_at, due_at);
    assert!(timers.drops_ring(&ring).await.unwrap());

    // The server's ring for that due is settled, and it wrote only one `timer.rang`.
    let notification = server
        .state
        .notifications
        .notification(&rings[0].notification.notification_id)
        .expect("the ring is kept");
    assert_eq!(notification.section, Section::Settled);
    assert_eq!(events.iter().filter(|e| e.kind == "timer.rang").count(), 1);

    // The device's copy shows it as rung.
    let rung = timers.get(&row.timer_id).await.unwrap().unwrap();
    assert_eq!(rung.timer_state, TimerState::Ringing);
    assert_eq!(rung.rang_here_for_due_at, Some(due_at));

    // The server's timer still rings: settling the ring did not stop it.
    let actor = Actor {
        device: granted.device.clone(),
        person: granted.person.clone(),
        role: None,
    };
    let standing = server.state.timers.list(&actor).await.unwrap();
    assert_eq!(standing.len(), 1);
    assert_eq!(standing[0].state, heem_core::timers::TimerState::Ringing);

    // The person stops it on the device. The device pushes `timer.stopped`; the server
    // ends the timer (a one-off is done) and the device's copy takes the server's word.
    let stop = timers.stop(&row.timer_id, now_ms()).await.unwrap();
    assert_eq!(stop.kind, "timer.stopped");
    sync.change(stop.clone()).await.unwrap();
    device
        .send(&Push {
            changes: vec![stop.clone()],
        })
        .await;
    let mut stop_result = None;
    let mut stop_event = false;
    while stop_result.is_none() || !stop_event {
        let envelope = tokio::time::timeout(Duration::from_secs(15), device.next_envelope())
            .await
            .expect("the server answers the stop")
            .expect("the connection stays open");
        if let Some(Ok(page)) = envelope.decode::<Events>() {
            for event in &page.events {
                timers.apply(event).await.unwrap();
            }
            stop_event |= page.events.iter().any(|e| e.kind == "timer.stopped");
            sync.on_events(page).await.unwrap();
        } else if let Some(Ok(result)) = envelope.decode::<PushResult>() {
            stop_result = Some(result);
        }
    }
    let stop_result = stop_result.unwrap();
    assert!(stop_result.refused.is_empty(), "{stop_result:?}");
    assert_eq!(stop_result.accepted.len(), 1);
    assert!(server.state.timers.list(&actor).await.unwrap().is_empty());
    let stopped = timers.get(&row.timer_id).await.unwrap().unwrap();
    assert_eq!(stopped.timer_state, TimerState::Done);
}

#[tokio::test]
async fn a_cut_off_device_that_rang_and_stopped_a_timer_lands_both_on_reconnect() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut device = TestClient::connect(&server).await;
    device.hello(None).await;
    device.set_mail_account(&sink).await;
    let granted = device.sign_in_personal(&sink, "admin@example.org").await;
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
                    args: json!({ "duration_seconds": 2, "label": "Eggs" }),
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
    let sync = SyncClient::new(memory_sync_stores());
    let counter = AtomicU64::new(0);
    let store = Arc::new(MemoryDeviceTimerStore::new());
    let timers = DeviceTimers::new(
        granted.device.clone(),
        store.clone(),
        Arc::new(move || format!("id-{}", counter.fetch_add(1, Ordering::SeqCst))),
    );
    let (follow, _) = sync.on_connected().await.unwrap();
    device.send(&follow).await;
    device
        .send(&Typed {
            assistant: assistant.id.clone(),
            text: "Set a timer for two seconds".to_string(),
        })
        .await;
    take_events_into(&mut device, &sync, &timers, "timer.set").await;
    let row = store.all().await.unwrap().remove(0);
    let due_at = row.next_due_at.expect("the timer is running");

    // Cut off: the device rings the due timer and the person stops it, both offline.
    drop(device);
    let wait = (due_at.0 - now_ms().0).max(0) as u64 + 1_500;
    tokio::time::sleep(Duration::from_millis(wait)).await;
    let rang = timers
        .rang_here(&row.timer_id, due_at, now_ms())
        .await
        .unwrap();
    sync.change(rang).await.unwrap();
    let stop = timers.stop(&row.timer_id, now_ms()).await.unwrap();
    sync.change(stop).await.unwrap();

    // It reconnects and pushes both: the ring first, then the stop.
    let mut device = TestClient::connect(&server).await;
    device
        .send(&Hello {
            version: PROTOCOL_VERSION,
            app_version: "test".to_string(),
            credential: Some(granted.credential.clone()),
            capabilities: Capabilities::default(),
        })
        .await;
    let mut delivered = Vec::new();
    let mut push_result = None;
    let mut stop_event = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while push_result.is_none() || !stop_event {
        let patience = deadline.saturating_duration_since(tokio::time::Instant::now());
        let envelope = tokio::time::timeout(patience, device.next_envelope())
            .await
            .expect("the server answers the push")
            .expect("the connection stays open");
        if envelope.decode::<Welcome>().is_some() {
            let (follow, push) = sync.on_connected().await.unwrap();
            device.send(&follow).await;
            let push = push.expect("the ring and the stop wait in the outbox");
            assert_eq!(push.changes.len(), 2);
            device.send(&push).await;
        } else if let Some(Ok(message)) = envelope.decode::<NotificationDelivered>() {
            delivered.push(message);
        } else if let Some(Ok(page)) = envelope.decode::<Events>() {
            for event in &page.events {
                timers.apply(event).await.unwrap();
            }
            stop_event |= page.events.iter().any(|e| e.kind == "timer.stopped");
            sync.on_events(page).await.unwrap();
        } else if let Some(Ok(result)) = envelope.decode::<PushResult>() {
            push_result = Some(result);
        }
    }

    // Both changes landed: the server's timer is done, and the copy agrees.
    let result = push_result.unwrap();
    assert!(result.refused.is_empty(), "{result:?}");
    assert_eq!(result.accepted.len(), 2);
    let actor = Actor {
        device: granted.device.clone(),
        person: granted.person.clone(),
        role: None,
    };
    assert!(server.state.timers.list(&actor).await.unwrap().is_empty());
    let stopped = timers.get(&row.timer_id).await.unwrap().unwrap();
    assert_eq!(stopped.timer_state, TimerState::Done);

    // A ring the server queued meanwhile is the one the device rang: it drops it.
    for message in delivered
        .iter()
        .filter(|message| message.notification.kind == NotificationKind::Timer)
    {
        let ring = message.notification.timer_ring.clone().expect("a ring");
        assert!(timers.drops_ring(&ring).await.unwrap());
    }
}

#[tokio::test]
async fn an_admin_reads_every_timer_and_list_and_each_read_of_a_members_things_is_logged() {
    use heem_protocol::admin_logs::{
        AdminAccessKind, AdminAccessListed, ListAdminAccess, LogFilter,
    };
    use heem_protocol::lists::{ListsList, ListsListed};
    use heem_protocol::permission::PermissionDenied;
    use heem_protocol::timers::{TimersList, TimersListed};

    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted_admin = admin.sign_in_personal(&sink, "admin@example.org").await;
    let member_id = admin
        .invite_person("member@example.org", Role::Member)
        .await;
    let mut member = TestClient::connect(&server).await;
    member.hello(None).await;
    let granted_member = member.sign_in_personal(&sink, "member@example.org").await;

    // The admin sets a household timer and adds an item to Shopping.
    let shopping = ListId("list-shopping".to_string());
    let result: PushResult = admin
        .ask(&Push {
            changes: vec![
                timer_set_change("h-timer", "tmp-h", &granted_admin, "Eggs"),
                add_item_change(
                    ChangeId("h-item".to_string()),
                    LogId::Household,
                    &shopping,
                    "item-1",
                    "milk",
                ),
            ],
        })
        .await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");

    // The member sets a private reminder and makes a private list.
    let mut private_timer =
        timer_set_change("m-timer", "tmp-m", &granted_member, "Secret reminder");
    private_timer.log = LogId::Person(member_id.clone());
    private_timer.data["owner_person_id"] = json!(member_id.0);
    private_timer.data["set_by_person_id"] = json!(member_id.0);
    private_timer.data["timer_kind"] = json!("reminder");
    private_timer.data["duration_ms"] = serde_json::Value::Null;
    private_timer.data["minute_of_day"] = json!(600);
    private_timer.data["next_due_at"] = serde_json::Value::Null;
    let private_list = Change {
        change: ChangeId("m-list".to_string()),
        log: LogId::Person(member_id.clone()),
        record_key: Some("list:list-private".to_string()),
        based_on: None,
        kind: "list.created".to_string(),
        data: json!({
            "list_id": "list-private",
            "list_name": "Gifts",
            "list_kind": "checklist",
        }),
    };
    let result: PushResult = member
        .ask(&Push {
            changes: vec![private_timer, private_list],
        })
        .await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");

    // The admin reads the timers: household and private.
    let (timers, _): (TimersListed, _) = {
        admin.send(&TimersList {}).await;
        admin.expect().await
    };
    assert_eq!(timers.timers.len(), 2, "{timers:?}");
    let household = timers.timers.iter().find(|t| t.label == "Eggs").unwrap();
    assert_eq!(household.owner_person_id, None);
    assert!(household.timer_version.0 > 0);
    let private = timers
        .timers
        .iter()
        .find(|t| t.label == "Secret reminder")
        .unwrap();
    assert_eq!(private.owner_person_id.as_ref(), Some(&member_id));

    // And the lists: Shopping with its item, and the member's list.
    let lists: ListsListed = admin.ask(&ListsList {}).await;
    let shopping_entry = lists
        .lists
        .iter()
        .find(|l| l.list_name == "Shopping")
        .unwrap();
    assert_eq!(shopping_entry.owner_person_id, None);
    assert_eq!(shopping_entry.list_items.len(), 1);
    assert_eq!(shopping_entry.list_items[0].item_text, "milk");
    let gifts = lists.lists.iter().find(|l| l.list_name == "Gifts").unwrap();
    assert_eq!(gifts.owner_person_id.as_ref(), Some(&member_id));

    // One access-log entry per read, for the member only.
    let access: AdminAccessListed = admin
        .ask(&ListAdminAccess {
            filter: LogFilter {
                person: Some(member_id.clone()),
                ..LogFilter::default()
            },
            before: None,
        })
        .await;
    for kind in ["timers.list", "lists.list"] {
        let found: Vec<_> = access
            .entries
            .iter()
            .filter(|entry| entry.request_type == kind)
            .collect();
        assert_eq!(found.len(), 1, "{kind}: {access:?}");
        assert_eq!(found[0].accessed_person, member_id);
        assert_eq!(found[0].access_kind, AdminAccessKind::Read);
    }

    // A member may read neither.
    for kind in ["timers.list", "lists.list"] {
        let id = if kind == "timers.list" {
            member.send(&TimersList {}).await
        } else {
            member.send(&ListsList {}).await
        };
        let (_, envelope) = member.expect::<PermissionDenied>().await;
        assert_eq!(envelope.re, Some(id), "{kind} is refused");
    }
}
