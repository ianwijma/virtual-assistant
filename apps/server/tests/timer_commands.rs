//! Timer commands from a client: pause, resume, add time, restart and cancel
//! reach a second client through the sync, as the matching `timer.*` events.

mod common;

use std::time::{SystemTime, UNIX_EPOCH};

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::timers::sync::set_timer_change;
use heem_protocol::ids::{ChangeId, LogId, Seq, TimerId, Timestamp};
use heem_protocol::people::Role;
use heem_protocol::sync::{Events, Follow, LogEvent, LogPosition, Push, PushResult};
use heem_protocol::timer_commands::{
    TimerCancel, TimerExtend, TimerPause, TimerRestart, TimerResume,
};
use heem_protocol::timers::{TimerKind, TimerSet};

const ADMIN_EMAIL: &str = "admin@example.org";

/// Read `sync.events` messages until an event of this kind came.
async fn event_of_kind(client: &mut TestClient, kind: &str) -> LogEvent {
    loop {
        let (page, _) = client.expect::<Events>().await;
        if let Some(event) = page.events.into_iter().find(|event| event.kind == kind) {
            return event;
        }
    }
}

#[tokio::test]
async fn timer_commands_reach_a_second_client_as_timer_events() {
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
    b.send(&Follow {
        from: vec![LogPosition {
            log: LogId::Household,
            after: Seq(0),
        }],
    })
    .await;

    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let timer_id = TimerId("5b0f0f0e-0000-4000-8000-000000000003".to_string());
    let set = TimerSet {
        timer_id: timer_id.clone(),
        kind: TimerKind::Timer,
        label: "tea".to_string(),
        set_by: granted_a.person.clone(),
        set_on: granted_a.device.clone(),
        ring_on: Some(granted_a.device.clone()),
        duration_ms: Some(600_000),
        minute_of_day: None,
        repeat_days: Vec::new(),
        started_at: Some(Timestamp(i64::try_from(ms).unwrap())),
        next_due_at: None,
    };
    let result: PushResult = a
        .ask(&Push {
            changes: vec![set_timer_change(
                ChangeId("a-timer".into()),
                LogId::Household,
                &set,
            )],
        })
        .await;
    assert_eq!(result.accepted.len(), 1, "{result:?}");
    event_of_kind(&mut b, "timer.set").await;

    a.send(&TimerPause {
        timer_id: timer_id.clone(),
    })
    .await;
    event_of_kind(&mut b, "timer.paused").await;
    a.send(&TimerResume {
        timer_id: timer_id.clone(),
    })
    .await;
    event_of_kind(&mut b, "timer.resumed").await;
    a.send(&TimerExtend {
        timer_id: timer_id.clone(),
        added_ms: 60_000,
    })
    .await;
    event_of_kind(&mut b, "timer.extended").await;
    a.send(&TimerRestart {
        timer_id: timer_id.clone(),
    })
    .await;
    event_of_kind(&mut b, "timer.restarted").await;
    a.send(&TimerCancel { timer_id }).await;
    event_of_kind(&mut b, "timer.cancelled").await;

    server.shutdown().await;
}
