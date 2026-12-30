//! Timers and lists over real connections: a timer and a list item reach a second
//! device and a device that was cut off, a cut-off device that rang its own timer
//! is not rung again, and the admin reads what is set.

mod common;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::client::{TestClient, finish_set_up};
use common::{SmtpSink, start_server};
use heem_core::fakes::MemoryDeviceTimerStore;
use heem_core::lists::{ListEditor, ListView, add_item_change};
use heem_core::notifications::schedule::FixedOffsetCalendar;
use heem_core::timers::device::DeviceTimerStore;
use heem_core::timers::sync::{
    TimerView, extend_timer_change, pause_timer_change, resume_timer_change, set_timer_change,
};
use heem_core::timers::{
    DeviceTimers, NewLocalTimer, NewTimer, TimerId, TimerKind as CoreKind, Timers,
};
use heem_protocol::ids::{ChangeId, DeviceId, ListId, LogId, PersonId, Seq, Timestamp, Version};
use heem_protocol::lists::{
    HouseholdListNames, HouseholdListNamesRead, HouseholdLists, HouseholdListsRead,
};
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationChanged, NotificationDelivered,
    NotificationKind, Section,
};
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, Granted};
use heem_protocol::sync::{Change, Events, Follow, LogEvent, LogPosition, Push, PushResult};
use heem_protocol::timers::{
    HouseholdTimers, HouseholdTimersRead, TimerExtended, TimerKind, TimerMadeOn, TimerPaused,
    TimerRang, TimerRangOnDevice, TimerResumed, TimerSet, TimerStopped,
};
use heem_protocol::{Envelope, MessageId};

const ADMIN_EMAIL: &str = "admin@example.org";

/// The next envelope before the deadline: `None` when the time ran out, and
/// `Some(None)` when the server closed the connection.
async fn envelope_before(
    client: &mut TestClient,
    deadline: tokio::time::Instant,
) -> Option<Option<Envelope>> {
    tokio::time::timeout_at(deadline, client.next_envelope())
        .await
        .ok()
}

/// The household timers, as the server holds them.
fn server_timer(server: &heem_server::RunningServer, id: &str) -> heem_core::timers::Timer {
    server
        .state
        .timers
        .household_timers()
        .into_iter()
        .find(|timer| timer.id.0 == id)
        .expect("the server holds the timer")
}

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
        due_date: None,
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
        granted_a.person.clone(),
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
    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let timers = TimerView::from_events(all_b.clone(), &calendar);
    assert_eq!(timers.timers().len(), 1);
    assert_eq!(timers.timers()[0].set.timer_id, set.timer_id);
    let items = ListView::from_events(all_b);
    assert_eq!(items.list_named("Shopping").unwrap().items[0].text, "eggs");

    // Client c reconnects and catches up from where it was.
    let mut c = TestClient::connect(&server).await;
    c.hello(Some(&granted_c.credential)).await;
    c.send(&follow_from(last_c)).await;
    let caught_up = events_until(&mut c, &["timer.set", "list.item_added"]).await;
    let timers = TimerView::from_events(caught_up.clone(), &calendar);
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
    let mut phone = TestClient::connect(&server).await;
    phone.hello(None).await;
    phone
        .sign_in_personal_as(
            &sink,
            "d@example.org",
            DeviceForm::Phone,
            Capabilities::default(),
        )
        .await;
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

    // The cut-off device's person also has a phone, which stays connected and
    // follows the log: the server's fallback ring goes there.
    phone.send(&follow_from(0)).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    let mut fallback = None;
    let mut rang_event_seen = false;
    while fallback.is_none() || !rang_event_seen {
        let envelope = envelope_before(&mut phone, deadline)
            .await
            .expect("the phone gets the fallback ring in time")
            .expect("the phone stays connected");
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>()
            && delivered.notification.kind == NotificationKind::Timer
        {
            fallback = Some(delivered.notification.notification_id.clone());
        }
        // The ring reaches the open connection of a follower without a reconnect.
        if let Some(Ok(page)) = envelope.decode::<Events>() {
            rang_event_seen |= page.events.iter().any(|event| event.kind == "timer.rang");
        }
    }
    let fallback = fallback.unwrap();

    // The due time has passed on the device too: it fires its own copy once.
    let timer_id = TimerId(set.timer_id.0.clone());
    let due = timers.due(now()).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].timer_id, timer_id);
    let due_at = due[0].next_due_at.expect("a due timer has a due time");
    let rang = timers
        .rang_locally(
            &timer_id,
            due_at,
            now(),
            ChangeId("d-rang".into()),
            &calendar,
        )
        .unwrap();
    assert!(timers.due(now()).unwrap().is_empty());

    // The device reconnects. Everything it receives from now on is kept.
    let mut d = TestClient::connect(&server).await;
    d.hello(Some(&granted.credential)).await;
    let mut received: Vec<Envelope> = Vec::new();
    d.send(&follow_from(last)).await;
    let push_id: MessageId = d
        .send(&Push {
            changes: vec![rang],
        })
        .await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    let result = loop {
        let envelope = envelope_before(&mut d, deadline)
            .await
            .expect("the push is answered")
            .expect("the device stays connected");
        received.push(envelope.clone());
        if envelope.re == Some(push_id)
            && let Some(Ok(result)) = envelope.decode::<PushResult>()
        {
            break result;
        }
    };
    assert_eq!(result.accepted.len(), 1, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");

    // The connection stays live for a while, so a second ring would show.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while let Some(next) = envelope_before(&mut d, deadline).await {
        received.push(next.expect("the device stays connected"));
    }

    let mut echoed = false;
    for envelope in &received {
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
                if event.kind == "timer.rang_on_device"
                    && let Ok(report) =
                        serde_json::from_value::<TimerRangOnDevice>(event.data.clone())
                {
                    echoed |= report.timer_id == set.timer_id && report.due_at == due_at;
                }
            }
        }
    }
    assert!(echoed, "the device got the echo of its own report");
    assert!(timers.due(now()).unwrap().is_empty());

    // The server settled the same occurrence: the timer is done and the phone's
    // fallback notification is settled (or gone).
    assert_eq!(
        server_timer(&server, &set.timer_id.0).state,
        heem_core::timers::TimerState::Done
    );
    let settled = server.state.notifications.notification(&fallback);
    assert!(
        settled
            .as_ref()
            .is_none_or(|n| n.section == Section::Settled),
        "the fallback is still open: {settled:?}"
    );

    server.shutdown().await;
}

#[tokio::test]
async fn an_open_web_app_that_stays_silent_has_the_setters_phone_rung_after_ten_seconds() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, ADMIN_EMAIL).await;
    finish_set_up(&mut admin).await;
    let mut devices = Vec::new();
    for form in [DeviceForm::WebApp, DeviceForm::Phone] {
        let mut device = TestClient::connect(&server).await;
        device.hello(None).await;
        let granted = device
            .sign_in_personal_as(&sink, ADMIN_EMAIL, form, Capabilities::default())
            .await;
        devices.push((device, granted));
    }
    let (mut phone, _) = devices.pop().unwrap();
    let (mut web_app, granted) = devices.pop().unwrap();

    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000012",
        granted.person.clone(),
        &granted.device,
        1000,
    );
    push_accepted(
        &mut web_app,
        set_timer_change(ChangeId("web-timer".into()), LogId::Household, &set),
    )
    .await;

    // The page is connected and says nothing: its browser blocks the sound. The test
    // client itself gives up on a phone that hears nothing for so long.
    tokio::time::sleep(Duration::from_secs(5)).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(9);
    let ring = loop {
        let envelope = envelope_before(&mut phone, deadline)
            .await
            .expect("the phone rings in time")
            .expect("the phone stays connected");
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>()
            && let Some(ring) = delivered.notification.timer_ring
        {
            break ring;
        }
    };
    assert_eq!(ring.timer_id, set.timer_id);
    assert!(now().0 >= ring.due_at.0 + 10_000, "the phone rang too soon");

    // The page itself is not sent the ring.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(1);
    while let Some(next) = envelope_before(&mut web_app, deadline).await {
        let envelope = next.expect("the web app stays connected");
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>() {
            assert!(delivered.notification.timer_ring.is_none());
        }
    }

    server.shutdown().await;
}

/// A desktop device signs in as a member, and everything it pushes later comes
/// from its own copy of the timers.
async fn desktop_member(
    server: &heem_server::RunningServer,
    sink: &SmtpSink,
) -> (TestClient, Granted) {
    let mut admin = TestClient::connect(server).await;
    admin.hello(None).await;
    admin.set_mail_account(sink).await;
    admin.sign_in_personal(sink, ADMIN_EMAIL).await;
    admin.invite_person("d@example.org", Role::Member).await;
    let mut d = TestClient::connect(server).await;
    d.hello(None).await;
    let granted: Granted = d.sign_in_personal(sink, "d@example.org").await;
    (d, granted)
}

/// Push `changes` in one push from a reconnected device. Waits a while after
/// the answer and asserts that no timer ring was delivered meanwhile.
async fn push_offline_changes(
    server: &heem_server::RunningServer,
    granted: &Granted,
    after: u64,
    changes: Vec<Change>,
) -> PushResult {
    let mut d = TestClient::connect(server).await;
    d.hello(Some(&granted.credential)).await;
    d.send(&follow_from(after)).await;
    let push_id: MessageId = d.send(&Push { changes }).await;
    let mut received: Vec<Envelope> = Vec::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let result = loop {
        let envelope = envelope_before(&mut d, deadline)
            .await
            .expect("the push is answered")
            .expect("the device stays connected");
        received.push(envelope.clone());
        if envelope.re == Some(push_id)
            && let Some(Ok(result)) = envelope.decode::<PushResult>()
        {
            break result;
        }
    };
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while let Some(next) = envelope_before(&mut d, deadline).await {
        received.push(next.expect("the device stays connected"));
    }
    for envelope in &received {
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>() {
            assert_ne!(
                delivered.notification.kind,
                NotificationKind::Timer,
                "the timer rang: {delivered:?}"
            );
        }
    }
    result
}

#[tokio::test]
async fn a_timer_rung_and_stopped_offline_is_done_on_the_server() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut d, granted) = desktop_member(&server, &sink).await;
    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let timers = DeviceTimers::new(
        Arc::new(MemoryDeviceTimerStore::new()),
        granted.device.clone(),
    );
    d.send(&follow_from(0)).await;
    let seen = events_until(&mut d, &["list.created"]).await;

    // The device has the timer, then loses the connection.
    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000003",
        granted.person.clone(),
        &granted.device,
        1000,
    );
    push_accepted(
        &mut d,
        set_timer_change(ChangeId("a-timer".into()), LogId::Household, &set),
    )
    .await;
    let echo = events_until(&mut d, &["timer.set"]).await;
    for event in &echo {
        timers.apply(event, now(), &calendar).unwrap();
    }
    let last = echo.last().unwrap().seq.0.max(seen.last().unwrap().seq.0);
    drop(d);
    tokio::time::sleep(Duration::from_millis(1200)).await;

    // Offline it rings its own copy, and the person stops it.
    let timer_id = TimerId(set.timer_id.0.clone());
    let due_at = timers.due(now()).unwrap()[0].next_due_at.unwrap();
    let rang = timers
        .rang_locally(
            &timer_id,
            due_at,
            now(),
            ChangeId("a-rang".into()),
            &calendar,
        )
        .unwrap();
    let stop = timers
        .plan_local_stop(&timer_id, due_at, now(), ChangeId("a-stop".into()))
        .unwrap()
        .unwrap();
    assert_eq!(
        stop.timer_after.timer_state,
        heem_core::timers::TimerState::Done
    );

    let result = push_offline_changes(&server, &granted, last, vec![rang, stop.change]).await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");
    assert_eq!(
        server_timer(&server, &set.timer_id.0).state,
        heem_core::timers::TimerState::Done
    );

    server.shutdown().await;
}

#[tokio::test]
async fn a_timer_set_rung_and_stopped_offline_lands_in_one_push() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (d, granted) = desktop_member(&server, &sink).await;
    drop(d);
    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let timers = DeviceTimers::new(
        Arc::new(MemoryDeviceTimerStore::new()),
        granted.device.clone(),
    );

    // The device made the id, set the timer in the past of its own clock, rang
    // it and stopped it, without ever reaching the server.
    let mut set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000004",
        granted.person.clone(),
        &granted.device,
        1000,
    );
    set.started_at = Some(Timestamp(now().0 - 5000));
    let local_set = LogEvent {
        seq: Seq(0),
        kind: "timer.set".into(),
        record_key: Some(format!("timer:{}", set.timer_id.0)),
        by: None,
        at: now(),
        data: serde_json::to_value(&set).unwrap(),
    };
    timers.apply(&local_set, now(), &calendar).unwrap();
    let timer_id = TimerId(set.timer_id.0.clone());
    let due_at = timers.due(now()).unwrap()[0].next_due_at.unwrap();
    let rang = timers
        .rang_locally(
            &timer_id,
            due_at,
            now(),
            ChangeId("b-rang".into()),
            &calendar,
        )
        .unwrap();
    let stop = timers
        .plan_local_stop(&timer_id, due_at, now(), ChangeId("b-stop".into()))
        .unwrap()
        .unwrap();
    assert_eq!(stop.change.based_on, Some(Version(0)));
    let changes = vec![
        set_timer_change(ChangeId("b-set".into()), LogId::Household, &set),
        rang,
        stop.change,
    ];

    let result = push_offline_changes(&server, &granted, 0, changes).await;
    assert_eq!(result.accepted.len(), 3, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");
    assert_eq!(
        server_timer(&server, &set.timer_id.0).state,
        heem_core::timers::TimerState::Done
    );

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
        granted.person.clone(),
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
                due_date: None,
                repeat_days: Vec::new(),
                ring_on: None,
            },
        )
        .await
        .unwrap();

    // A list private to the member.
    server
        .state
        .lists
        .create_list(
            &actor,
            "Gifts",
            heem_core::ports::lists::ListKind::Checklist,
            heem_core::ports::permission::Owner::Person(member_id.clone()),
        )
        .await
        .unwrap();

    // The timer comes by name. The member's reminder is only counted.
    let timers: HouseholdTimers = admin.ask(&HouseholdTimersRead {}).await;
    assert_eq!(timers.timers.len(), 1, "{timers:?}");
    assert_eq!(timers.timers[0].timer_id, set.timer_id);
    assert_eq!(timers.timers[0].set_by, granted.person);
    assert_eq!(timers.reminder_counts.len(), 1);
    assert_eq!(timers.reminder_counts[0].person, member_id);
    assert_eq!(timers.reminder_counts[0].reminder_count, 1);
    let told = serde_json::to_string(&timers).unwrap();
    assert!(!told.contains(&reminder.label), "{told}");

    let lists: HouseholdLists = admin.ask(&HouseholdListsRead {}).await;
    let shopping = lists
        .lists
        .iter()
        .find(|list| list.list_name == "Shopping")
        .expect("Shopping");
    // The household's list comes by name. The member's private one is only counted.
    assert_eq!(shopping.entry_count, 1);
    assert_eq!(lists.person_counts.len(), 1);
    assert_eq!(lists.person_counts[0].person, member_id);
    assert_eq!(lists.person_counts[0].list_count, 1);
    assert_eq!(lists.person_counts[0].entry_count, 0);
    let told = serde_json::to_string(&lists).unwrap();
    assert!(!told.contains("milk") && !told.contains("Gifts"), "{told}");

    // The names are of the household's own lists only, and write no entry.
    let names: HouseholdListNames = admin.ask(&HouseholdListNamesRead {}).await;
    let names: Vec<&str> = names
        .lists
        .iter()
        .map(|list| list.list_name.as_str())
        .collect();
    assert!(names.contains(&"Shopping"), "{names:?}");
    assert!(!names.contains(&"Gifts"), "{names:?}");

    // Each read of the member's private items wrote one access entry.
    let access: heem_protocol::admin_logs::AdminAccessListed = admin
        .ask(&heem_protocol::admin_logs::ListAdminAccess {
            filter: heem_protocol::admin_logs::LogFilter::default(),
            before: None,
        })
        .await;
    for request_type in ["timers.household_read", "lists.household_read"] {
        let rows: Vec<_> = access
            .entries
            .iter()
            .filter(|entry| entry.request_type == request_type)
            .collect();
        assert_eq!(rows.len(), 1, "{request_type}: {rows:?}");
        assert_eq!(rows[0].accessed_person, member_id);
    }
    assert!(
        access
            .entries
            .iter()
            .all(|entry| entry.request_type != "lists.household_names_read")
    );

    server.shutdown().await;
}

/// Push one change and return the position it was stored at.
async fn push_seq(client: &mut TestClient, change: Change) -> Seq {
    let result: PushResult = client
        .ask(&Push {
            changes: vec![change],
        })
        .await;
    assert!(result.refused.is_empty(), "{result:?}");
    result.accepted[0].seq
}

#[tokio::test]
async fn a_paused_timer_and_one_more_minute_reach_a_second_client() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, ADMIN_EMAIL).await;
    a.invite_person("b@example.org", Role::Member).await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    b.sign_in_personal(&sink, "b@example.org").await;
    b.send(&follow_from(0)).await;

    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000002",
        granted_a.person.clone(),
        &granted_a.device,
        600_000,
    );
    let id = TimerId(set.timer_id.0.clone());
    let set_seq = push_seq(
        &mut a,
        set_timer_change(ChangeId("a-timer".into()), LogId::Household, &set),
    )
    .await;
    let paused = TimerPaused {
        timer_id: set.timer_id.clone(),
        remaining_ms: 500_000,
        made_on: None,
    };
    let paused_seq = push_seq(
        &mut a,
        pause_timer_change(
            ChangeId("a-pause".into()),
            LogId::Household,
            Version(set_seq.0),
            &paused,
        ),
    )
    .await;
    // A change of another device, based on an older version, is refused with
    // the timer as it stands. (The same device's own earlier changes do not make
    // its later change stale: an offline chain is based on one version.)
    a.invite_person("c@example.org", Role::Member).await;
    let mut c = TestClient::connect(&server).await;
    c.hello(None).await;
    c.sign_in_personal(&sink, "c@example.org").await;
    let stale: PushResult = c
        .ask(&Push {
            changes: vec![resume_timer_change(
                ChangeId("a-stale".into()),
                LogId::Household,
                Version(set_seq.0),
                &TimerResumed {
                    timer_id: set.timer_id.clone(),
                    next_due_at: now(),
                    made_on: None,
                },
            )],
        })
        .await;
    assert_eq!(stale.refused.len(), 1, "{stale:?}");
    let extended = TimerExtended {
        timer_id: set.timer_id.clone(),
        added_ms: 60_000,
        next_due_at: None,
        remaining_ms: Some(560_000),
        made_on: None,
    };
    push_seq(
        &mut a,
        extend_timer_change(
            ChangeId("a-extend".into()),
            LogId::Household,
            Version(paused_seq.0),
            &extended,
        ),
    )
    .await;

    // Client b gets both, and the extended one carries the time left plus a minute.
    let seen = events_until(&mut b, &["timer.set", "timer.paused", "timer.extended"]).await;
    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let view = TimerView::from_events(seen.clone(), &calendar);
    let timer = &view.timers()[0];
    assert_eq!(timer.state, heem_protocol::timers::TimerState::Paused);
    assert_eq!(timer.remaining_ms, Some(560_000));
    assert_eq!(timer.next_due_at, None);
    let event = seen.iter().find(|e| e.kind == "timer.extended").unwrap();
    let on_wire: TimerExtended = serde_json::from_value(event.data.clone()).unwrap();
    assert_eq!(on_wire.remaining_ms, Some(560_000));
    let held = server_timer(&server, &id.0);
    assert_eq!(held.state, heem_core::timers::TimerState::Paused);
    assert_eq!(held.remaining_ms, Some(560_000));

    server.shutdown().await;
}

#[tokio::test]
async fn an_edit_may_only_name_the_sending_device_as_where_it_was_made() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, ADMIN_EMAIL).await;
    a.invite_person("b@example.org", Role::Member).await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    let granted_b = b.sign_in_personal(&sink, "b@example.org").await;

    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000003",
        granted_a.person.clone(),
        &granted_a.device,
        600_000,
    );
    let set_seq = push_seq(
        &mut a,
        set_timer_change(ChangeId("a-timer".into()), LogId::Household, &set),
    )
    .await;
    let pause = |change: &str, device: &DeviceId| {
        pause_timer_change(
            ChangeId(change.into()),
            LogId::Household,
            Version(set_seq.0),
            &TimerPaused {
                timer_id: set.timer_id.clone(),
                remaining_ms: 500_000,
                made_on: Some(TimerMadeOn {
                    device: device.clone(),
                    at: Timestamp(1),
                }),
            },
        )
    };
    // B claims its edit was made on A's device, before A's ring: refused.
    let forged: PushResult = b
        .ask(&Push {
            changes: vec![pause("b-forged", &granted_a.device)],
        })
        .await;
    assert_eq!(forged.refused.len(), 1, "{forged:?}");
    assert!(forged.accepted.is_empty(), "{forged:?}");
    assert_eq!(
        server_timer(&server, &set.timer_id.0).state,
        heem_core::timers::TimerState::Running
    );

    // The same edit naming B's own device is accepted.
    let honest: PushResult = b
        .ask(&Push {
            changes: vec![pause("b-honest", &granted_b.device)],
        })
        .await;
    assert_eq!(honest.accepted.len(), 1, "{honest:?}");
    server.shutdown().await;
}

#[tokio::test]
async fn one_more_minute_queued_after_the_devices_own_ring_is_accepted() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, ADMIN_EMAIL).await;
    a.invite_person("b@example.org", Role::Member).await;
    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    b.sign_in_personal(&sink, "b@example.org").await;
    b.send(&follow_from(0)).await;

    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let timers = DeviceTimers::new(
        Arc::new(MemoryDeviceTimerStore::new()),
        granted_a.device.clone(),
    );
    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000002",
        granted_a.person.clone(),
        &granted_a.device,
        1000,
    );
    let set_seq = push_seq(
        &mut a,
        set_timer_change(ChangeId("a-timer".into()), LogId::Household, &set),
    )
    .await;
    // The device holds the timer at the version of its set event.
    a.send(&follow_from(0)).await;
    for event in events_until(&mut a, &["timer.set"]).await {
        timers.apply(&event, now(), &calendar).unwrap();
    }

    // Offline, the device rings its own copy and queues one more minute, based on
    // the version it held before its own ring.
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let timer_id = TimerId(set.timer_id.0.clone());
    let due_at = timers.due(now()).unwrap()[0]
        .next_due_at
        .expect("a due timer has a due time");
    let rang = timers
        .rang_locally(
            &timer_id,
            due_at,
            now(),
            ChangeId("a-rang".into()),
            &calendar,
        )
        .unwrap();
    let extend = extend_timer_change(
        ChangeId("a-extend".into()),
        LogId::Household,
        Version(set_seq.0),
        &TimerExtended {
            timer_id: set.timer_id.clone(),
            added_ms: 60_000,
            next_due_at: Some(Timestamp(now().0 + 60_000)),
            remaining_ms: None,
            made_on: None,
        },
    );
    let result: PushResult = a
        .ask(&Push {
            changes: vec![rang, extend],
        })
        .await;
    assert_eq!(result.accepted.len(), 2, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");

    // A second client sees the ring and the extra minute, and the timer runs again.
    events_until(
        &mut b,
        &["timer.set", "timer.rang_on_device", "timer.extended"],
    )
    .await;
    assert_eq!(
        server_timer(&server, &set.timer_id.0).state,
        heem_core::timers::TimerState::Running
    );

    server.shutdown().await;
}

#[tokio::test]
async fn one_more_minute_queued_after_a_timer_set_and_rung_offline_is_accepted() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, ADMIN_EMAIL).await;

    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let timers = DeviceTimers::new(
        Arc::new(MemoryDeviceTimerStore::new()),
        granted_a.device.clone(),
    );
    // The device set the timer, rang it and queued one more minute offline.
    let mut set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000003",
        granted_a.person.clone(),
        &granted_a.device,
        1000,
    );
    set.started_at = Some(Timestamp(now().0 - 5000));
    let local_set = LogEvent {
        seq: Seq(0),
        kind: "timer.set".into(),
        record_key: Some(format!("timer:{}", set.timer_id.0)),
        by: None,
        at: now(),
        data: serde_json::to_value(&set).unwrap(),
    };
    timers.apply(&local_set, now(), &calendar).unwrap();
    let timer_id = TimerId(set.timer_id.0.clone());
    let due_at = timers.due(now()).unwrap()[0].next_due_at.unwrap();
    let rang = timers
        .rang_locally(
            &timer_id,
            due_at,
            now(),
            ChangeId("a-rang".into()),
            &calendar,
        )
        .unwrap();
    let extend = extend_timer_change(
        ChangeId("a-extend".into()),
        LogId::Household,
        Version(0),
        &TimerExtended {
            timer_id: set.timer_id.clone(),
            added_ms: 60_000,
            next_due_at: Some(Timestamp(now().0 + 60_000)),
            remaining_ms: None,
            made_on: None,
        },
    );
    let result: PushResult = a
        .ask(&Push {
            changes: vec![
                set_timer_change(ChangeId("a-set".into()), LogId::Household, &set),
                rang,
                extend,
            ],
        })
        .await;
    assert_eq!(result.accepted.len(), 3, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");
    assert_eq!(
        server_timer(&server, &set.timer_id.0).state,
        heem_core::timers::TimerState::Running
    );

    server.shutdown().await;
}

#[tokio::test]
async fn only_a_real_acknowledgment_stops_a_ringing_timer_and_followers_see_it() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, ADMIN_EMAIL).await;
    let owner_id = admin.invite_person("p@example.org", Role::Member).await;
    admin.invite_person("q@example.org", Role::Member).await;
    let mut owner = TestClient::connect(&server).await;
    owner.hello(None).await;
    let granted_owner = owner
        .sign_in_personal_as(
            &sink,
            "p@example.org",
            DeviceForm::Phone,
            Capabilities::default(),
        )
        .await;
    let mut other = TestClient::connect(&server).await;
    other.hello(None).await;
    other.sign_in_personal(&sink, "q@example.org").await;

    // The admin follows the household log.
    admin.send(&follow_from(0)).await;
    events_until(&mut admin, &["list.created"]).await;

    let actor = server
        .state
        .identity
        .actor(&granted_owner.device, Some(&owner_id))
        .unwrap();
    // Not set on the phone, which rings its own: on a device that is away, so
    // the server rings the phone of the person who set it.
    let actor = heem_core::ports::permission::Actor {
        device: DeviceId("away".to_string()),
        ..actor
    };
    let timer = server
        .state
        .timers
        .set(
            &actor,
            NewTimer {
                kind: CoreKind::Timer,
                label: "tea".to_string(),
                duration_ms: Some(1000),
                minute_of_day: None,
                due_date: None,
                repeat_days: Vec::new(),
                ring_on: None,
            },
        )
        .await
        .unwrap();

    // The ring reaches the owner's device, and the follower without a reconnect.
    let (delivered, _) = owner.expect::<NotificationDelivered>().await;
    assert_eq!(delivered.notification.kind, NotificationKind::Timer);
    let id = delivered.notification.notification_id;
    let rang = events_until(&mut admin, &["timer.rang"]).await;
    let rang: TimerRang = rang
        .iter()
        .find(|event| event.kind == "timer.rang")
        .map(|event| serde_json::from_value(event.data.clone()).unwrap())
        .unwrap();

    // Another person may not acknowledge the owner's notification: the timer
    // keeps ringing.
    other
        .send(&NotificationActed {
            notification_id: id.clone(),
            action: NotificationAction::Acknowledge,
            acted_at: None,
        })
        .await;
    let _: (PermissionDenied, _) = other.expect::<PermissionDenied>().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        server_timer(&server, &timer.id.0).state,
        heem_core::timers::TimerState::Ringing
    );

    // The owner moves it to Settled, then the other person acknowledges again:
    // still refused, and not recorded as a stop. (The exact interleaving cannot
    // be forced; the permission rule refuses the non-owner whatever the state.)
    owner
        .send(&NotificationActed {
            notification_id: id.clone(),
            action: NotificationAction::Move {
                section: Section::Settled,
            },
            acted_at: None,
        })
        .await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    other
        .send(&NotificationActed {
            notification_id: id.clone(),
            action: NotificationAction::Acknowledge,
            acted_at: None,
        })
        .await;
    let _: (PermissionDenied, _) = other.expect::<PermissionDenied>().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        server_timer(&server, &timer.id.0).state,
        heem_core::timers::TimerState::Ringing
    );

    // But any household member may stop a timer: the other person pushes a
    // stop for the occurrence, the server accepts it, settles the owner's
    // notification and the follower sees the stop live.
    let stopped = TimerStopped {
        timer_id: rang.timer_id.clone(),
        due_at: rang.due_at,
        next_due_at: None,
        stopped_by_person: true,
        stopped_at: Some(now()),
    };
    push_accepted(
        &mut other,
        Change {
            change: ChangeId("q-stop".into()),
            log: LogId::Household,
            record_key: Some(format!("timer:{}", timer.id.0)),
            based_on: None,
            creates_record: false,
            kind: "timer.stopped".to_string(),
            data: serde_json::to_value(&stopped).unwrap(),
        },
    )
    .await;
    events_until(&mut admin, &["timer.stopped"]).await;
    assert_eq!(
        server_timer(&server, &timer.id.0).state,
        heem_core::timers::TimerState::Done
    );
    let settled = server.state.notifications.notification(&id);
    assert!(
        settled
            .as_ref()
            .is_none_or(|n| n.section == Section::Settled),
        "the owner's notification is still open: {settled:?}"
    );

    server.shutdown().await;
}

#[tokio::test]
async fn a_timer_set_paused_and_extended_offline_lands_in_one_push_and_applies_once() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, ADMIN_EMAIL).await;
    admin.invite_person("d@example.org", Role::Member).await;
    let mut d = TestClient::connect(&server).await;
    d.hello(None).await;
    let granted: Granted = d.sign_in_personal(&sink, "d@example.org").await;
    drop(d);
    // The admin's device is the second client: it follows the household log.
    admin.send(&follow_from(0)).await;

    // The device sets a timer, pauses it and adds a minute, all offline.
    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let store = Arc::new(MemoryDeviceTimerStore::new());
    let timers = DeviceTimers::new(store.clone(), granted.device.clone());
    let id = TimerId("5b0f0f0e-0000-4000-8000-000000000010".to_string());
    let started = now();
    let set = timers
        .plan_local_set(
            &NewLocalTimer {
                timer_id: id.clone(),
                set_by: granted.person.clone(),
                new: NewTimer {
                    kind: CoreKind::Timer,
                    label: "tea".to_string(),
                    duration_ms: Some(600_000),
                    minute_of_day: None,
                    due_date: None,
                    repeat_days: Vec::new(),
                    ring_on: None,
                },
            },
            started,
            ChangeId("d-set".into()),
            &calendar,
        )
        .unwrap();
    store.save_timer(&set.timer_after).unwrap();
    let pause = timers
        .plan_local_pause(
            &id,
            Timestamp(started.0 + 10_000),
            ChangeId("d-pause".into()),
        )
        .unwrap();
    store.save_timer(&pause.timer_after).unwrap();
    let extend = timers
        .plan_local_extend(
            &id,
            60_000,
            Timestamp(started.0 + 20_000),
            ChangeId("d-extend".into()),
        )
        .unwrap();
    store.save_timer(&extend.timer_after).unwrap();
    let held = extend.timer_after.clone();
    assert_eq!(held.remaining_ms, Some(650_000));
    let changes = vec![set.change, pause.change, extend.change];

    let result = push_offline_changes(&server, &granted, 0, changes.clone()).await;
    assert_eq!(result.accepted.len(), 3, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");
    let on_server = server_timer(&server, &id.0);
    assert_eq!(on_server.state, heem_core::timers::TimerState::Paused);
    assert_eq!(on_server.remaining_ms, Some(650_000));

    // The second client sees all three.
    let seen = events_until(&mut admin, &["timer.set", "timer.paused", "timer.extended"]).await;
    let view = TimerView::from_events(seen.clone(), &calendar);
    let shown = &view.timers()[0];
    assert_eq!(shown.state, heem_protocol::timers::TimerState::Paused);
    assert_eq!(shown.remaining_ms, Some(650_000));

    // The server's echo changes nothing on the device that made the changes.
    for event in &seen {
        timers.apply(event, now(), &calendar).unwrap();
    }
    let after = store.load_timers().unwrap().remove(0);
    assert_eq!(after.timer_state, held.timer_state);
    assert_eq!(after.remaining_ms, held.remaining_ms);
    assert_eq!(after.next_due_at, held.next_due_at);

    // A resend of the same push stores nothing new: no event reaches the second
    // client, and the timer is as it was.
    let again = push_offline_changes(&server, &granted, 0, changes).await;
    assert_eq!(again.accepted.len(), 3, "{again:?}");
    assert!(again.refused.is_empty(), "{again:?}");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(1);
    while let Some(next) = envelope_before(&mut admin, deadline).await {
        let envelope = next.expect("the admin stays connected");
        if let Some(Ok(page)) = envelope.decode::<Events>() {
            assert!(
                page.events
                    .iter()
                    .all(|event| !event.kind.starts_with("timer.")),
                "the resend stored events: {page:?}"
            );
        }
    }
    assert_eq!(server_timer(&server, &id.0).remaining_ms, Some(650_000));

    server.shutdown().await;
}

#[tokio::test]
async fn a_snooze_a_device_reports_snoozes_the_open_ring_of_a_phone_to_the_same_time() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, ADMIN_EMAIL).await;
    admin.invite_person("d@example.org", Role::Member).await;

    // Device d holds its own copy. The same person's phone is rung by the server
    // when d is not connected.
    let mut d = TestClient::connect(&server).await;
    d.hello(None).await;
    let granted: Granted = d.sign_in_personal(&sink, "d@example.org").await;
    let mut phone = TestClient::connect(&server).await;
    phone.hello(None).await;
    phone
        .sign_in_personal_as(
            &sink,
            "d@example.org",
            DeviceForm::Phone,
            Capabilities::default(),
        )
        .await;
    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let timers = DeviceTimers::new(
        Arc::new(MemoryDeviceTimerStore::new()),
        granted.device.clone(),
    );
    d.send(&follow_from(0)).await;
    let mut seen = events_until(&mut d, &["list.created"]).await;
    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000011",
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

    // The server rings the phone, which leaves its ring open.
    phone.send(&follow_from(0)).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    let ring = loop {
        let envelope = envelope_before(&mut phone, deadline)
            .await
            .expect("the phone gets the fallback ring in time")
            .expect("the phone stays connected");
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>()
            && delivered.notification.kind == NotificationKind::Timer
            && delivered.notification.section == Section::NeedsAttention
        {
            break delivered.notification.notification_id;
        }
    };

    // Meanwhile the device rang its own copy, and the person snoozed it there.
    let timer_id = TimerId(set.timer_id.0.clone());
    let due_at = timers.due(now()).unwrap()[0].next_due_at.unwrap();
    timers
        .rang_locally(
            &timer_id,
            due_at,
            now(),
            ChangeId("d-rang".into()),
            &calendar,
        )
        .unwrap();
    let snooze = timers
        .plan_local_snooze(&timer_id, due_at, now(), ChangeId("d-snooze".into()))
        .unwrap();
    let until = snooze.timer_after.snoozed.unwrap().snoozed_until;

    // Only the snooze is reported: the phone's ring is still open on the server.
    let result = push_offline_changes(&server, &granted, last, vec![snooze.change]).await;
    assert_eq!(result.accepted.len(), 1, "{result:?}");
    assert!(result.refused.is_empty(), "{result:?}");

    let snoozed = loop {
        let (changed, _) = phone.expect::<NotificationChanged>().await;
        if changed.notification.notification_id == ring
            && changed.notification.snoozed_until.is_some()
        {
            break changed.notification;
        }
    };
    assert_eq!(snoozed.snoozed_until, Some(until));
    assert_ne!(snoozed.section, Section::Settled);

    server.shutdown().await;
}

#[tokio::test]
async fn a_stop_from_another_device_ends_a_ring_a_device_rings_from_its_own_copy() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, ADMIN_EMAIL).await;
    admin.invite_person("d@example.org", Role::Member).await;

    // Device A holds its own copy of the timers.
    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    let granted: Granted = a.sign_in_personal(&sink, "d@example.org").await;
    let calendar = FixedOffsetCalendar { offset_minutes: 0 };
    let store = Arc::new(MemoryDeviceTimerStore::new());
    let timers = DeviceTimers::new(store.clone(), granted.device.clone());
    a.send(&follow_from(0)).await;
    events_until(&mut a, &["list.created"]).await;
    let set = timer_set(
        "5b0f0f0e-0000-4000-8000-000000000020",
        granted.person.clone(),
        &granted.device,
        1000,
    );
    push_accepted(
        &mut a,
        set_timer_change(ChangeId("a-timer".into()), LogId::Household, &set),
    )
    .await;
    for event in &events_until(&mut a, &["timer.set"]).await {
        timers.apply(event, now(), &calendar).unwrap();
    }

    // A rings its own copy and reports it: the server logs its own stop of the
    // occurrence, which is not a person's.
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let timer_id = TimerId(set.timer_id.0.clone());
    let due_at = timers.due(now()).unwrap()[0].next_due_at.unwrap();
    let rang = timers
        .rang_locally(
            &timer_id,
            due_at,
            now(),
            ChangeId("a-rang".into()),
            &calendar,
        )
        .unwrap();
    push_accepted(&mut a, rang).await;
    let reported = events_until(&mut a, &["timer.rang_on_device", "timer.stopped"]).await;
    for event in &reported {
        timers.apply(event, now(), &calendar).unwrap();
    }
    let server_stop = reported
        .iter()
        .find(|event| event.kind == "timer.stopped")
        .unwrap();
    assert_eq!(server_stop.data["stopped_by_person"], false);
    let ringing = |store: &MemoryDeviceTimerStore| store.load_timers().unwrap()[0].ringing;
    assert!(
        ringing(&store).is_some(),
        "the server's own stop does not end the ring on A"
    );

    // Device B (the admin's) sees the ring and stops it.
    admin.send(&follow_from(0)).await;
    let seen = events_until(&mut admin, &["timer.stopped"]).await;
    let version = seen
        .iter()
        .rev()
        .find(|event| event.record_key.as_deref() == Some(&format!("timer:{}", set.timer_id.0)))
        .unwrap()
        .seq;
    let stopped = TimerStopped {
        timer_id: set.timer_id.clone(),
        due_at,
        next_due_at: None,
        stopped_by_person: true,
        stopped_at: Some(now()),
    };
    push_accepted(
        &mut admin,
        Change {
            change: ChangeId("b-stop".into()),
            log: LogId::Household,
            record_key: Some(format!("timer:{}", set.timer_id.0)),
            based_on: Some(Version(version.0)),
            creates_record: false,
            kind: "timer.stopped".to_string(),
            data: serde_json::to_value(&stopped).unwrap(),
        },
    )
    .await;

    // A folds the person's stop: its ring ends.
    let after = events_until(&mut a, &["timer.stopped"]).await;
    let person_stop = after
        .iter()
        .find(|event| event.kind == "timer.stopped")
        .unwrap();
    assert_eq!(person_stop.data["stopped_by_person"], true);
    for event in &after {
        timers.apply(event, now(), &calendar).unwrap();
    }
    assert!(ringing(&store).is_none(), "A still rings after B's stop");

    server.shutdown().await;
}
