//! Timers and lists over real connections: a timer and a list item reach a second
//! device and a device that was cut off, a cut-off device that rang its own timer
//! is not rung again, and the admin reads everything, private reminders included.

mod common;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::MemoryDeviceTimerStore;
use heem_core::lists::{ListView, add_item_change};
use heem_core::notifications::schedule::FixedOffsetCalendar;
use heem_core::timers::sync::{TimerView, set_timer_change};
use heem_core::timers::{DeviceTimers, NewTimer, TimerId, TimerKind as CoreKind, Timers};
use heem_protocol::ids::{ChangeId, DeviceId, ListId, LogId, PersonId, Seq, Timestamp};
use heem_protocol::lists::{HouseholdLists, HouseholdListsRead};
use heem_protocol::notifications::{NotificationDelivered, NotificationKind};
use heem_protocol::people::Role;
use heem_protocol::signin::Granted;
use heem_protocol::sync::{Events, Follow, LogEvent, LogPosition, Push, PushResult};
use heem_protocol::timers::{HouseholdTimers, HouseholdTimersRead, TimerKind, TimerSet};

const ADMIN_EMAIL: &str = "admin@example.org";

fn follow_from(after: u64) -> Follow {
    Follow {
        from: vec![LogPosition {
            log: LogId::Household,
            after: Seq(after),
        }],
    }
}

/// Read `sync.events` messages until every kind was seen.
async fn events_until(client: &mut TestClient, kinds: &[&str]) -> Vec<LogEvent> {
    let mut all = Vec::new();
    loop {
        let (page, _) = client.expect::<Events>().await;
        all.extend(page.events);
        if kinds
            .iter()
            .all(|kind| all.iter().any(|event| event.kind == *kind))
        {
            return all;
        }
    }
}

fn now() -> Timestamp {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    Timestamp(i64::try_from(ms).unwrap())
}

fn timer_set(id: &str, set_by: Option<PersonId>, device: &DeviceId, duration_ms: u64) -> TimerSet {
    TimerSet {
        timer_id: heem_protocol::ids::TimerId(id.to_string()),
        kind: TimerKind::Timer,
        label: "tea".to_string(),
        set_by,
        set_on: device.clone(),
        ring_on: Some(device.clone()),
        duration_ms: Some(duration_ms),
        minute_of_day: None,
        repeat_days: Vec::new(),
        started_at: Some(now()),
        next_due_at: None,
    }
}

async fn push_accepted(client: &mut TestClient, change: heem_protocol::sync::Change) {
    let result: PushResult = client
        .ask(&Push {
            changes: vec![change],
        })
        .await;
    assert_eq!(result.accepted.len(), 1, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");
}

/// The id of the household Shopping list and the events that showed it.
async fn shopping_list(client: &mut TestClient) -> (ListId, Vec<LogEvent>) {
    client.send(&follow_from(0)).await;
    let seen = events_until(client, &["list.created"]).await;
    let list = ListView::from_events(seen.clone())
        .list_named("Shopping")
        .expect("the Shopping list")
        .id
        .clone();
    (list, seen)
}

#[tokio::test]
async fn a_timer_and_a_list_item_reach_a_second_client_and_a_cut_off_client_catches_up() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, ADMIN_EMAIL).await;
    a.invite_person("b@example.org", Role::Member).await;
    a.invite_person("c@example.org", Role::Member).await;
    let (list, _) = shopping_list(&mut a).await;

    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    b.sign_in_personal(&sink, "b@example.org").await;
    b.send(&follow_from(0)).await;
    let seen_b = events_until(&mut b, &["list.created"]).await;

    // Client c follows, then is cut off before anything is pushed.
    let mut c = TestClient::connect(&server).await;
    c.hello(None).await;
    let granted_c: Granted = c.sign_in_personal(&sink, "c@example.org").await;
    c.send(&follow_from(0)).await;
    let seen_c = events_until(&mut c, &["list.created"]).await;
    let last_c = seen_c.last().unwrap().seq.0;
    drop(c);

    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000001",
        None,
        &granted_a.device,
        600_000,
    );
    push_accepted(
        &mut a,
        set_timer_change(ChangeId("a-timer".into()), LogId::Household, &set),
    )
    .await;
    push_accepted(
        &mut a,
        add_item_change(
            ChangeId("a-item".into()),
            LogId::Household,
            &list,
            "item-1",
            "eggs",
        ),
    )
    .await;

    // Client b gets both on its open connection.
    let mut all_b = seen_b;
    all_b.extend(events_until(&mut b, &["timer.set", "list.item_added"]).await);
    let timers = TimerView::from_events(all_b.clone());
    assert_eq!(timers.timers().len(), 1);
    assert_eq!(timers.timers()[0].set.timer_id, set.timer_id);
    let items = ListView::from_events(all_b);
    assert_eq!(items.list_named("Shopping").unwrap().items[0].text, "eggs");

    // Client c reconnects and catches up from where it was.
    let mut c = TestClient::connect(&server).await;
    c.hello(Some(&granted_c.credential)).await;
    c.send(&follow_from(last_c)).await;
    let caught_up = events_until(&mut c, &["timer.set", "list.item_added"]).await;
    let timers = TimerView::from_events(caught_up.clone());
    assert_eq!(timers.timers()[0].set.timer_id, set.timer_id);
    let items = ListView::from_events(seen_c.into_iter().chain(caught_up));
    assert_eq!(items.list_named("Shopping").unwrap().items[0].text, "eggs");

    server.shutdown().await;
}

#[tokio::test]
async fn a_cut_off_device_fires_its_due_timer_and_it_does_not_ring_again() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, ADMIN_EMAIL).await;
    admin.invite_person("d@example.org", Role::Member).await;

    // Device d signs in as a desktop, so it holds its own copy of the timers.
    let mut d = TestClient::connect(&server).await;
    d.hello(None).await;
    let granted: Granted = d.sign_in_personal(&sink, "d@example.org").await;
    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let timers = DeviceTimers::new(
        Arc::new(MemoryDeviceTimerStore::new()),
        granted.device.clone(),
    );
    d.send(&follow_from(0)).await;
    let mut seen = events_until(&mut d, &["list.created"]).await;

    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000002",
        granted.person.clone(),
        &granted.device,
        1000,
    );
    push_accepted(
        &mut d,
        set_timer_change(ChangeId("d-timer".into()), LogId::Household, &set),
    )
    .await;
    let echo = events_until(&mut d, &["timer.set"]).await;
    for event in &echo {
        timers.apply(event, now(), &calendar).unwrap();
    }
    seen.extend(echo);
    let last = seen.last().unwrap().seq.0;
    drop(d);

    // The due time passes, on the device and on the server.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let due = timers.due(now()).unwrap();
    assert_eq!(due.len(), 1);
    let rang = timers
        .rang_locally(
            &TimerId(set.timer_id.0.clone()),
            now(),
            ChangeId("d-rang".into()),
            &calendar,
        )
        .unwrap();

    let mut d = TestClient::connect(&server).await;
    d.hello(Some(&granted.credential)).await;
    d.send(&follow_from(last)).await;
    push_accepted(&mut d, rang).await;

    // For a while the server sends no ring for that timer, and the events are applied.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while let Ok(Some(envelope)) = tokio::time::timeout_at(deadline, d.next_envelope()).await {
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>() {
            assert_ne!(
                delivered.notification.kind,
                NotificationKind::Timer,
                "the timer rang again: {delivered:?}"
            );
        }
        if let Some(Ok(page)) = envelope.decode::<Events>() {
            for event in &page.events {
                timers.apply(event, now(), &calendar).unwrap();
            }
        }
    }
    assert!(timers.due(now()).unwrap().is_empty());

    server.shutdown().await;
}

#[tokio::test]
async fn an_admin_reads_the_household_timers_and_lists() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted = admin.sign_in_personal(&sink, ADMIN_EMAIL).await;
    let member_id = admin.invite_person("m@example.org", Role::Member).await;
    let mut member = TestClient::connect(&server).await;
    member.hello(None).await;
    let granted_member = member.sign_in_personal(&sink, "m@example.org").await;

    let (list, _) = shopping_list(&mut admin).await;
    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000003",
        None,
        &granted.device,
        600_000,
    );
    push_accepted(
        &mut admin,
        set_timer_change(ChangeId("a-timer".into()), LogId::Household, &set),
    )
    .await;
    push_accepted(
        &mut admin,
        add_item_change(
            ChangeId("a-item".into()),
            LogId::Household,
            &list,
            "item-1",
            "milk",
        ),
    )
    .await;

    // A reminder of the member, private to them.
    let actor = server
        .state
        .identity
        .actor(&granted_member.device, Some(&member_id))
        .unwrap();
    let reminder = server
        .state
        .timers
        .set(
            &actor,
            NewTimer {
                kind: CoreKind::Reminder,
                label: "call the dentist".to_string(),
                duration_ms: None,
                minute_of_day: Some(600),
                repeat_days: Vec::new(),
                ring_on: None,
            },
        )
        .await
        .unwrap();

    let timers: HouseholdTimers = admin.ask(&HouseholdTimersRead {}).await;
    let ids: Vec<&str> = timers
        .timers
        .iter()
        .map(|timer| timer.timer.timer_id.0.as_str())
        .collect();
    assert!(ids.contains(&set.timer_id.0.as_str()), "{ids:?}");
    assert!(ids.contains(&reminder.id.0.as_str()), "{ids:?}");

    let lists: HouseholdLists = admin.ask(&HouseholdListsRead {}).await;
    let shopping = lists
        .lists
        .iter()
        .find(|list| list.list_name == "Shopping")
        .expect("Shopping");
    assert_eq!(shopping.lines.len(), 1);
    assert_eq!(shopping.lines[0].item_text, "milk");

    server.shutdown().await;
}
