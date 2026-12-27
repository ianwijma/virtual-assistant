//! Timers and notifications over real connections: a running timer is a "being
//! worked on" item, a snoozed ring returns at the chosen time, and acknowledging
//! one ring settles the others of the occurrence.

mod common;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::ports::permission::Actor;
use heem_core::timers::sync::set_timer_change;
use heem_core::timers::{NewTimer, TimerKind as CoreKind, TimerState, Timers};
use heem_protocol::devices::{ApproveDevice, DeviceDone, ListWaitingDevices, WaitingDevices};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, Timestamp};
use heem_protocol::notifications::{
    Arrival, Notification, NotificationActed, NotificationAction, NotificationChanged,
    NotificationDelivered, NotificationId, NotificationKind, NotificationRemoved, Section,
};
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind, Granted, Register, WaitingForApproval};
use heem_protocol::sync::{Push, PushResult};
use heem_protocol::timers::{TimerKind, TimerSet};
use heem_protocol::{Envelope, MessageId};

const ADMIN_EMAIL: &str = "admin@example.org";

fn now() -> Timestamp {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    Timestamp(i64::try_from(ms).unwrap())
}

fn timer_state(server: &heem_server::RunningServer, id: &str) -> TimerState {
    server
        .state
        .timers
        .household_timers()
        .into_iter()
        .find(|timer| timer.id.0 == id)
        .expect("the server holds the timer")
        .state
}

/// Read messages until a change of this notification satisfies `wanted`.
async fn changed_until(
    client: &mut TestClient,
    id: &NotificationId,
    wanted: impl Fn(&Notification) -> bool,
) -> Notification {
    loop {
        let (changed, _) = client.expect::<NotificationChanged>().await;
        if changed.notification.notification_id == *id && wanted(&changed.notification) {
            return changed.notification;
        }
    }
}

/// Read messages until every one of these notifications changed to a state that
/// satisfies `wanted`, whatever order the changes arrive in.
async fn all_changed(
    client: &mut TestClient,
    ids: &[NotificationId],
    wanted: impl Fn(&Notification) -> bool,
) -> Vec<(Notification, Timestamp)> {
    let mut found: Vec<(Notification, Timestamp)> = Vec::new();
    while found.len() < ids.len() {
        let (changed, _) = client.expect::<NotificationChanged>().await;
        let received_at = now();
        let notification = changed.notification;
        if ids.contains(&notification.notification_id)
            && wanted(&notification)
            && !found
                .iter()
                .any(|(seen, _)| seen.notification_id == notification.notification_id)
        {
            found.push((notification, received_at));
        }
    }
    found
}

#[tokio::test]
async fn a_running_timer_reaches_the_client_as_being_worked_on() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, ADMIN_EMAIL).await;
    let person = admin.invite_person("p@example.org", Role::Member).await;
    let mut phone = TestClient::connect(&server).await;
    phone.hello(None).await;
    let granted = phone
        .sign_in_personal_as(
            &sink,
            "p@example.org",
            DeviceForm::Phone,
            Capabilities::default(),
        )
        .await;
    let actor = server
        .state
        .identity
        .actor(&granted.device, Some(&person))
        .unwrap();
    // Not set on the phone, which rings its own: on a device that is away, so
    // the server rings the phone of the person who set it.
    let actor = Actor {
        device: DeviceId("away".to_string()),
        ..actor
    };
    server
        .state
        .timers
        .set(
            &actor,
            NewTimer {
                kind: CoreKind::Timer,
                label: "tea".to_string(),
                duration_ms: Some(3000),
                minute_of_day: None,
                due_date: None,
                repeat_days: Vec::new(),
                ring_on: None,
            },
        )
        .await
        .unwrap();

    // The running timer arrives first, as an item that is being worked on.
    let (running, _) = phone.expect::<NotificationDelivered>().await;
    assert_eq!(running.notification.kind, NotificationKind::Timer);
    assert_eq!(running.notification.section, Section::BeingWorkedOn);
    let running_id = running.notification.notification_id;

    // When it rings the item is removed and the ring needs attention.
    let mut removed = false;
    let mut ring = None;
    while !removed || ring.is_none() {
        let envelope = phone
            .next_envelope()
            .await
            .expect("the phone stays connected");
        if let Some(Ok(gone)) = envelope.decode::<NotificationRemoved>() {
            assert_eq!(gone.notification_id, running_id);
            removed = true;
        }
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>() {
            assert_eq!(delivered.notification.section, Section::NeedsAttention);
            ring = Some(delivered.notification.notification_id);
        }
    }

    server.shutdown().await;
}

#[tokio::test]
async fn a_snoozed_running_timer_item_returns_without_ringing() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, ADMIN_EMAIL).await;
    let person = admin.invite_person("p@example.org", Role::Member).await;
    let mut phone = TestClient::connect(&server).await;
    phone.hello(None).await;
    let granted = phone
        .sign_in_personal_as(
            &sink,
            "p@example.org",
            DeviceForm::Phone,
            Capabilities::default(),
        )
        .await;
    let actor = server
        .state
        .identity
        .actor(&granted.device, Some(&person))
        .unwrap();
    server
        .state
        .timers
        .set(
            &actor,
            NewTimer {
                kind: CoreKind::Timer,
                label: "bread".to_string(),
                duration_ms: Some(600_000),
                minute_of_day: None,
                due_date: None,
                repeat_days: Vec::new(),
                ring_on: None,
            },
        )
        .await
        .unwrap();
    let (running, _) = phone.expect::<NotificationDelivered>().await;
    let running_id = running.notification.notification_id;

    phone
        .send(&NotificationActed {
            notification_id: running_id.clone(),
            action: NotificationAction::Snooze {
                until: Some(Timestamp(now().0 + 1000)),
            },
            acted_at: None,
        })
        .await;
    changed_until(&mut phone, &running_id, |n| {
        n.snoozed_until.is_none() && n.section == Section::NeedsAttention
    })
    .await;

    // No ring: it is not delivered again.
    let rang_again = tokio::time::timeout(Duration::from_millis(1500), async {
        loop {
            let Some(envelope) = phone.next_envelope().await else {
                return false;
            };
            if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>()
                && delivered.notification.notification_id == running_id
            {
                return true;
            }
        }
    })
    .await
    .unwrap_or(false);
    assert!(
        !rang_again,
        "the running-timer item rang when its snooze ended"
    );

    server.shutdown().await;
}

#[tokio::test]
async fn a_snoozed_alarm_and_a_snoozed_reminder_return_at_the_chosen_time() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let desk = admin.sign_in_personal(&sink, ADMIN_EMAIL).await.device;
    admin.invite_person("p@example.org", Role::Member).await;
    let mut phone = TestClient::connect(&server).await;
    phone.hello(None).await;
    let granted: Granted = phone
        .sign_in_personal_as(
            &sink,
            "p@example.org",
            DeviceForm::Phone,
            Capabilities::default(),
        )
        .await;
    // The alarm is to ring on the desk, which goes away: the server rings the
    // phone of the person who set it.
    drop(admin);

    // An alarm and a reminder, both due in about two seconds.
    let due = Timestamp(now().0 + 2000);
    let alarm_id = "5b0f0f0e-0000-4000-8000-0000000000a1";
    let reminder_id = "5b0f0f0e-0000-4000-8000-0000000000a2";
    for (index, (id, kind)) in [
        (alarm_id, TimerKind::Alarm),
        (reminder_id, TimerKind::Reminder),
    ]
    .into_iter()
    .enumerate()
    {
        let set = TimerSet {
            timer_id: heem_protocol::ids::TimerId(id.to_string()),
            kind,
            label: "wake".to_string(),
            set_by: granted.person.clone(),
            set_on: granted.device.clone(),
            ring_on: (kind == TimerKind::Alarm).then(|| desk.clone()),
            duration_ms: None,
            minute_of_day: Some(0),
            due_date: None,
            repeat_days: Vec::new(),
            started_at: None,
            next_due_at: Some(due),
        };
        let result: PushResult = phone
            .ask(&Push {
                changes: vec![set_timer_change(
                    ChangeId(format!("set-{index}")),
                    if kind == TimerKind::Reminder {
                        LogId::Person(granted.person.clone().unwrap())
                    } else {
                        LogId::Household
                    },
                    &set,
                )],
            })
            .await;
        assert_eq!(result.accepted.len(), 1, "{result:?}");
    }

    // Both rings arrive. Each is snoozed for about two seconds.
    let mut rings: Vec<NotificationId> = Vec::new();
    while rings.len() < 2 {
        let (delivered, _) = phone.expect::<NotificationDelivered>().await;
        if delivered.notification.section == Section::NeedsAttention {
            rings.push(delivered.notification.notification_id);
        }
    }
    let until = Timestamp(now().0 + 2000);
    for id in &rings {
        phone
            .send(&NotificationActed {
                notification_id: id.clone(),
                action: NotificationAction::Snooze { until: Some(until) },
                acted_at: None,
            })
            .await;
    }
    for (snoozed, _) in all_changed(&mut phone, &rings, |n| n.snoozed_until.is_some()).await {
        assert_eq!(snoozed.snoozed_until, Some(until));
    }
    // The alarm keeps ringing on the server while its ring is snoozed.
    assert_eq!(timer_state(&server, alarm_id), TimerState::Ringing);

    // Each returns to the sections that need attention, not before and soon after.
    let seen_back = all_changed(&mut phone, &rings, |n| {
        n.snoozed_until.is_none() && n.section == Section::NeedsAttention
    })
    .await;
    for (back, received_at) in seen_back {
        assert!(
            received_at.0 >= until.0,
            "returned {} ms early",
            until.0 - received_at.0
        );
        assert!(
            received_at.0 <= until.0 + 2500,
            "returned {} ms late",
            received_at.0 - until.0
        );
        assert_eq!(back.section, Section::NeedsAttention);
    }

    // Acknowledging the returned alarm ring stops the alarm.
    let alarm_ring = rings
        .iter()
        .find(|id| {
            server
                .state
                .notifications
                .notification(id)
                .is_some_and(|ring| ring.kind == NotificationKind::Timer)
        })
        .expect("one ring is the alarm's")
        .clone();
    phone
        .send(&NotificationActed {
            notification_id: alarm_ring,
            action: NotificationAction::Acknowledge,
            acted_at: None,
        })
        .await;
    for _ in 0..50 {
        if timer_state(&server, alarm_id) == TimerState::Done {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(timer_state(&server, alarm_id), TimerState::Done);

    // A settled reminder ring is not snoozed back to life by a late snooze.
    let reminder_ring = rings
        .iter()
        .find(|id| {
            server
                .state
                .notifications
                .notification(id)
                .is_some_and(|ring| ring.kind == NotificationKind::Reminder)
        })
        .expect("one ring is the reminder's")
        .clone();
    phone
        .send(&NotificationActed {
            notification_id: reminder_ring.clone(),
            action: NotificationAction::Acknowledge,
            acted_at: None,
        })
        .await;
    changed_until(&mut phone, &reminder_ring, |n| {
        n.section == Section::Settled
    })
    .await;
    phone
        .send(&NotificationActed {
            notification_id: reminder_ring,
            action: NotificationAction::Snooze {
                until: Some(Timestamp(now().0 + 1000)),
            },
            acted_at: None,
        })
        .await;
    let _: (PermissionDenied, _) = phone.expect::<PermissionDenied>().await;

    server.shutdown().await;
}

/// A timer that rings on two connected household devices. Returns the admin
/// (kept connected), the two devices, their ring notifications in the same
/// order, and the timer's id.
async fn rings_on_two_household_devices(
    server: &heem_server::RunningServer,
    sink: &SmtpSink,
) -> (TestClient, Vec<TestClient>, Vec<NotificationId>, String) {
    let mut admin = TestClient::connect(server).await;
    admin.hello(None).await;
    admin.set_mail_account(sink).await;
    let granted = admin.sign_in_personal(sink, ADMIN_EMAIL).await;

    // Two connected household devices.
    let mut devices = Vec::new();
    for name in ["Kitchen", "Hall"] {
        let mut device = TestClient::connect(server).await;
        device.hello(None).await;
        let _: WaitingForApproval = device
            .ask(&Register {
                kind: DeviceKind::Household,
                form: DeviceForm::Desktop,
                name: name.to_string(),
                room: None,
                capabilities: Capabilities::default(),
                waiting_token: None,
            })
            .await;
        let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
        let _: DeviceDone = admin
            .ask(&ApproveDevice {
                device: waiting.devices[0].device.clone(),
            })
            .await;
        device.expect::<Granted>().await;
        devices.push(device);
    }

    // The timer was set on a device that is not connected, by a person without a
    // phone: it rings on every connected household device.
    let actor = server
        .state
        .identity
        .actor(&DeviceId("not-connected".into()), granted.person.as_ref())
        .unwrap();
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

    let mut rings = Vec::new();
    for device in &mut devices {
        loop {
            let (delivered, _) = device.expect::<NotificationDelivered>().await;
            if delivered.notification.section == Section::NeedsAttention {
                assert_eq!(delivered.notification.kind, NotificationKind::Timer);
                rings.push(delivered.notification.notification_id);
                break;
            }
        }
    }
    (admin, devices, rings, timer.id.0)
}

#[tokio::test]
async fn acknowledging_one_ring_settles_the_others() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (_admin, mut devices, rings, timer_id) =
        rings_on_two_household_devices(&server, &sink).await;
    let (first, second) = devices.split_at_mut(1);
    first[0]
        .send(&NotificationActed {
            notification_id: rings[0].clone(),
            action: NotificationAction::Acknowledge,
            acted_at: None,
        })
        .await;
    changed_until(&mut second[0], &rings[1], |n| n.section == Section::Settled).await;
    assert_eq!(timer_state(&server, &timer_id), TimerState::Done);

    server.shutdown().await;
}

#[tokio::test]
async fn snoozing_one_ring_snoozes_the_others_and_both_return() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (_admin, mut devices, rings, timer_id) =
        rings_on_two_household_devices(&server, &sink).await;
    let until = Timestamp(now().0 + 2000);
    let (first, second) = devices.split_at_mut(1);
    first[0]
        .send(&NotificationActed {
            notification_id: rings[0].clone(),
            action: NotificationAction::Snooze { until: Some(until) },
            acted_at: None,
        })
        .await;

    // The other device's ring is snoozed with it, to the same time.
    let snoozed = changed_until(&mut second[0], &rings[1], |n| n.snoozed_until.is_some()).await;
    assert_eq!(snoozed.snoozed_until, Some(until));
    assert_eq!(timer_state(&server, &timer_id), TimerState::Ringing);

    // Both return at the chosen time, each on its own device, and ring again:
    // the ring is delivered anew, with sound.
    for (device, ring) in devices.iter_mut().zip(&rings) {
        let (back, received_at) = loop {
            let (delivered, _) = device.expect::<NotificationDelivered>().await;
            if delivered.notification.notification_id == *ring {
                assert_eq!(delivered.arrival, Arrival::Sound);
                break (delivered.notification, now());
            }
        };
        assert_eq!(back.section, Section::NeedsAttention);
        assert_eq!(back.snoozed_until, None);
        assert!(
            received_at.0 >= until.0,
            "returned {} ms early",
            until.0 - received_at.0
        );
        assert!(
            received_at.0 <= until.0 + 2500,
            "returned {} ms late",
            received_at.0 - until.0
        );
    }

    server.shutdown().await;
}

#[tokio::test]
async fn a_ring_settled_meanwhile_is_not_snoozed_by_another_rings_snooze() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (_admin, mut devices, rings, _timer_id) =
        rings_on_two_household_devices(&server, &sink).await;

    // The second ring is settled in Notifications before the timers hear of
    // it, as when an acknowledgment races a snooze.
    let acted = NotificationActed {
        notification_id: rings[1].clone(),
        action: NotificationAction::Acknowledge,
        acted_at: None,
    };
    let actor = Actor {
        device: DeviceId(String::new()),
        person: None,
        role: None,
    };
    assert!(
        server
            .state
            .notifications
            .handle(&actor, &Envelope::new(MessageId(0), &acted).unwrap())
    );

    let until = Timestamp(now().0 + 1000);
    devices[0]
        .send(&NotificationActed {
            notification_id: rings[0].clone(),
            action: NotificationAction::Snooze { until: Some(until) },
            acted_at: None,
        })
        .await;
    changed_until(&mut devices[0], &rings[0], |n| n.snoozed_until.is_some()).await;

    // A late snooze of the settled ring itself is refused.
    devices[1]
        .send(&NotificationActed {
            notification_id: rings[1].clone(),
            action: NotificationAction::Snooze { until: Some(until) },
            acted_at: None,
        })
        .await;
    let _: (PermissionDenied, _) = devices[1].expect::<PermissionDenied>().await;
    tokio::time::sleep(Duration::from_millis(2500)).await;

    // The settled ring stays settled; it was never snoozed back to life.
    let settled = server.state.notifications.notification(&rings[1]).unwrap();
    assert_eq!(settled.section, Section::Settled);
    assert_eq!(settled.snoozed_until, None);

    server.shutdown().await;
}

#[tokio::test]
async fn two_snoozes_at_once_end_at_one_time() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (_admin, mut devices, rings, _timer_id) =
        rings_on_two_household_devices(&server, &sink).await;

    let start = now().0;
    for (index, device) in devices.iter_mut().enumerate() {
        device
            .send(&NotificationActed {
                notification_id: rings[index].clone(),
                action: NotificationAction::Snooze {
                    until: Some(Timestamp(start + 300_000 * (index as i64 + 1))),
                },
                acted_at: None,
            })
            .await;
    }
    tokio::time::sleep(Duration::from_millis(1000)).await;
    let ends: Vec<Option<Timestamp>> = rings
        .iter()
        .map(|ring| {
            server
                .state
                .notifications
                .notification(ring)
                .unwrap()
                .snoozed_until
        })
        .collect();
    assert!(ends[0].is_some(), "{ends:?}");
    assert_eq!(ends[0], ends[1]);

    server.shutdown().await;
}
