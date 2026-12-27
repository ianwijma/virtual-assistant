//! The sync of the core, run against the real database.

use std::sync::Arc;

use futures::executor::block_on;
use heem_core::fakes::{FakeClock, memory_sync_stores};
use heem_core::ports::event_log::NewEvent;
use heem_core::sync::{PAGE, Positions, SharedHistory, SyncClient, SyncSession};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Timestamp};
use heem_protocol::sync::{Change, Events, Follow, LogPosition, Push, SHARE_ENDED};
use serde_json::json;

use super::Database;
use super::devices::{DeviceAccess, MemoryDevices};
use super::event_log::{SqliteEventLog, append_in};

struct World {
    db: Database,
    log: Arc<SqliteEventLog>,
    devices: Arc<MemoryDevices>,
}

fn world() -> World {
    let db = Database::open_in_memory().unwrap();
    let devices = Arc::new(MemoryDevices::new());
    let clock = Arc::new(FakeClock::new(Timestamp(1000)));
    let log = Arc::new(SqliteEventLog::new(db.clone(), devices.clone(), clock));
    World { db, log, devices }
}

fn person() -> PersonId {
    PersonId("p".to_string())
}

fn device(id: &str) -> DeviceId {
    DeviceId(id.to_string())
}

fn change(id: &str, log: LogId) -> Change {
    Change {
        change: ChangeId(id.to_string()),
        log,
        record_key: None,
        based_on: None,
        creates_record: false,
        kind: "test.added".to_string(),
        data: json!({ "id": id }),
    }
}

fn client() -> SyncClient {
    SyncClient::new(memory_sync_stores())
}

fn session(world: &World, id: &str, person: Option<PersonId>) -> SyncSession {
    SyncSession::new(world.log.clone(), world.log.clone(), device(id), person)
        .with_shared_history(world.log.clone())
}

fn sam() -> PersonId {
    PersonId("sam".to_string())
}

/// Sam's log holds `count` events of the record `plan`, one of `secret`, and one more of
/// `cake`, which is shared with the person already. The person's phone is known.
fn shared_world(count: usize) -> World {
    let w = world();
    w.devices
        .set(device("phone"), Some(DeviceAccess::Personal(person())));
    w.devices.set(device("wall"), Some(DeviceAccess::Household));
    for _ in 0..count {
        write(&w, "plan");
    }
    write(&w, "secret");
    write(&w, "cake");
    share(&w, "cake");
    w
}

/// Sam shares one of their records with the person, to look at.
fn share(w: &World, record_key: &str) {
    w.db.share(&sam(), record_key, &person(), false, Timestamp(1500))
        .unwrap();
}

/// Sam ends a share with the person.
fn end_share(w: &World, record_key: &str) {
    w.db.end_share(&sam(), record_key, &person(), &sam(), Timestamp(2000))
        .unwrap();
}

/// Sam adds an event to one of their records.
fn write(w: &World, record_key: &str) {
    let event = NewEvent {
        change: None,
        kind: "test.added".to_string(),
        record_key: Some(record_key.to_string()),
        based_on: None,
        creates_record: false,
        by: Some(sam()),
        data: json!({}),
    };
    w.db.with(|c| {
        let transaction = c.transaction()?;
        append_in(&transaction, &LogId::Person(sam()), Timestamp(1000), &event)?;
        transaction.commit()
    })
    .unwrap();
}

/// How many events of one of Sam's records the client holds.
async fn held(client: &SyncClient, record_key: &str) -> usize {
    client
        .events(&LogId::Person(sam()), Seq(0))
        .await
        .unwrap()
        .iter()
        .filter(|event| event.record_key.as_deref() == Some(record_key))
        .count()
}

/// Store what the server sent and tell it how far the device got.
async fn receive(client: &SyncClient, session: &mut SyncSession, pages: Vec<Events>) {
    for events in pages {
        if let Some(read_to) = client.on_events(events).await.unwrap() {
            session.on_read_to(read_to).await.unwrap();
        }
    }
}

/// A device connects with a new session: follow, push its outbox, read what is new.
async fn connect(client: &SyncClient, session: &mut SyncSession) {
    let (follow, push) = client.on_connected().await.unwrap();
    let backlog = session.on_follow(follow).await.unwrap();
    receive(client, session, backlog).await;
    if let Some(push) = push {
        let result = session.on_push(push).await.unwrap();
        client.on_push_result(result).await.unwrap();
        let new = session.new_events().await.unwrap();
        receive(client, session, new).await;
    }
}

/// Events other devices added while this one stayed connected.
async fn catch_up(client: &SyncClient, session: &mut SyncSession) {
    let new = session.new_events().await.unwrap();
    receive(client, session, new).await;
}

#[test]
fn a_share_that_starts_later_brings_the_history_once() {
    block_on(async {
        // More than one page of history.
        let w = shared_world(PAGE as usize + 50);
        let phone = client();
        let mut s = session(&w, "phone", Some(person()));
        connect(&phone, &mut s).await;
        assert_eq!(held(&phone, "cake").await, 1);
        assert_eq!(held(&phone, "plan").await, 0);
        let position = phone.position(&LogId::Person(sam())).await.unwrap();

        share(&w, "plan");
        // The person's own log tells of the share; the history is two pages.
        let pages = s.new_events().await.unwrap();
        assert_eq!(pages.len(), 3);
        receive(&phone, &mut s, pages).await;
        assert_eq!(held(&phone, "plan").await, PAGE as usize + 50);
        assert_eq!(held(&phone, "secret").await, 0);
        // The older events do not move the position back.
        assert_eq!(
            phone.position(&LogId::Person(sam())).await.unwrap(),
            position
        );

        // Once: not in this session again, and not on the next connection.
        assert!(s.new_events().await.unwrap().is_empty());
        let mut next = session(&w, "phone", Some(person()));
        let (follow, _) = phone.on_connected().await.unwrap();
        assert!(next.on_follow(follow).await.unwrap().is_empty());

        // New events of the record come in the usual way.
        write(&w, "plan");
        catch_up(&phone, &mut next).await;
        assert_eq!(held(&phone, "plan").await, PAGE as usize + 51);
    });
}

#[test]
fn a_history_lost_with_the_connection_is_sent_again() {
    block_on(async {
        let w = shared_world(PAGE as usize + 50);
        let phone = client();
        let mut s = session(&w, "phone", Some(person()));
        connect(&phone, &mut s).await;
        share(&w, "plan");
        // Only the news of the share and the first page of its history arrive.
        let mut pages = s.new_events().await.unwrap();
        pages.truncate(2);
        receive(&phone, &mut s, pages).await;
        assert_eq!(held(&phone, "plan").await, PAGE as usize);

        connect(&phone, &mut session(&w, "phone", Some(person()))).await;
        assert_eq!(held(&phone, "plan").await, PAGE as usize + 50);
    });
}

#[test]
fn a_history_is_not_taken_as_delivered_when_the_server_lags_behind_the_device() {
    block_on(async {
        let w = shared_world(0);
        write(&w, "plan");
        write(&w, "plan");
        write(&w, "cake");
        // The phone stores Sam's log to its end, but its answers are lost.
        let phone = client();
        let mut s = session(&w, "phone", Some(person()));
        let (follow, _) = phone.on_connected().await.unwrap();
        for events in s.on_follow(follow).await.unwrap() {
            phone.on_events(events).await.unwrap();
        }
        let theirs = LogId::Person(sam());
        assert_eq!(phone.position(&theirs).await.unwrap(), Seq(6));
        assert_eq!(
            w.log.read_to(&device("phone"), &theirs).await.unwrap(),
            Seq(0)
        );

        // Nothing is shared when it connects again. Then Sam shares the plan, and the
        // connection drops before its events arrive.
        end_share(&w, "cake");
        let mut s = session(&w, "phone", Some(person()));
        connect(&phone, &mut s).await;
        share(&w, "plan");
        assert!(!s.new_events().await.unwrap().is_empty());

        connect(&phone, &mut session(&w, "phone", Some(person()))).await;
        assert_eq!(held(&phone, "plan").await, 2);
    });
}

#[test]
fn an_ended_share_drops_the_copy_also_on_a_device_that_was_away() {
    block_on(async {
        let w = shared_world(3);
        share(&w, "plan");
        // What is in the record is shared with it; a record with a like name is not.
        write(&w, "plan/item:1");
        write(&w, "planet");
        let phone = client();
        connect(&phone, &mut session(&w, "phone", Some(person()))).await;
        assert_eq!(held(&phone, "plan").await, 3);
        assert_eq!(held(&phone, "plan/item:1").await, 1);
        assert_eq!(held(&phone, "planet").await, 0);

        // The share ends while the phone is away.
        end_share(&w, "plan");
        // Ending what has ended writes nothing more.
        end_share(&w, "plan");
        let mut s = session(&w, "phone", Some(person()));
        connect(&phone, &mut s).await;
        assert_eq!(held(&phone, "plan").await, 0);
        assert_eq!(held(&phone, "plan/item:1").await, 0);
        assert_eq!(held(&phone, "cake").await, 1);
        // The start of both shares, and one end.
        let own = LogId::Person(person());
        assert_eq!(phone.events(&own, Seq(0)).await.unwrap().len(), 3);

        // Shared again: the whole history comes back.
        share(&w, "plan");
        catch_up(&phone, &mut s).await;
        assert_eq!(held(&phone, "plan").await, 3);
        assert_eq!(held(&phone, "plan/item:1").await, 1);

        // Ended and shared again while the phone is away: it ends with a copy.
        end_share(&w, "plan");
        write(&w, "plan");
        share(&w, "plan");
        connect(&phone, &mut session(&w, "phone", Some(person()))).await;
        assert_eq!(held(&phone, "plan").await, 4);
    });
}

#[test]
fn a_share_is_for_reading_and_never_reaches_a_household_device() {
    block_on(async {
        let w = shared_world(3);
        share(&w, "plan");
        let phone = client();
        let mut s = session(&w, "phone", Some(person()));
        connect(&phone, &mut s).await;

        // The person may only look: a change to the shared record is refused, and so is
        // a made-up end of a share.
        let edit = Change {
            record_key: Some("plan".to_string()),
            ..change("edit", LogId::Person(sam()))
        };
        let made_up = Change {
            kind: SHARE_ENDED.to_string(),
            ..change("end", LogId::Person(person()))
        };
        let result = s
            .on_push(Push {
                changes: vec![edit, made_up],
            })
            .await
            .unwrap();
        assert!(result.accepted.is_empty());
        assert_eq!(result.refused.len(), 2);

        let wall = client();
        connect(&wall, &mut session(&w, "wall", None)).await;
        assert_eq!(held(&wall, "plan").await, 0);
        let undelivered = w
            .log
            .undelivered(&device("wall"), &LogId::Person(sam()))
            .await;
        assert!(undelivered.unwrap().is_empty());
    });
}

#[test]
fn the_shares_of_a_removed_person_pause_and_come_back() {
    block_on(async {
        let w = shared_world(3);
        w.db.with(|c| {
            c.execute(
                "INSERT INTO people (person_id, email, role, invited_at)
                 VALUES ('sam', 'sam@example.org', 'member', 0)",
                [],
            )
        })
        .unwrap();
        let clock = Arc::new(FakeClock::new(Timestamp(3000)));
        let identity = crate::identity::Identity::new(w.db.clone(), clock);
        let phone = client();
        let mut s = session(&w, "phone", Some(person()));
        connect(&phone, &mut s).await;
        assert_eq!(held(&phone, "cake").await, 1);

        identity.remove_person(&sam()).unwrap();
        catch_up(&phone, &mut s).await;
        assert_eq!(held(&phone, "cake").await, 0);
        let theirs = w.db.may_change_shared(&sam(), "cake", &person());
        assert_eq!(theirs.unwrap(), None);

        // In the same connection, with nothing shared anew.
        identity.restore_person(&sam()).unwrap();
        catch_up(&phone, &mut s).await;
        assert_eq!(held(&phone, "cake").await, 1);
    });
}

#[test]
fn two_devices_of_one_person_see_each_others_changes_after_reconnecting() {
    block_on(async {
        let w = world();
        let own = LogId::Person(person());
        let household = LogId::Household;
        w.devices
            .set(device("a"), Some(DeviceAccess::Personal(person())));
        w.devices
            .set(device("b"), Some(DeviceAccess::Personal(person())));
        let (a, b) = (client(), client());

        // Both connect and are up to date, then both go offline.
        connect(&a, &mut session(&w, "a", Some(person()))).await;
        connect(&b, &mut session(&w, "b", Some(person()))).await;

        a.change(change("from-a", own.clone())).await.unwrap();
        b.change(change("from-b", household.clone())).await.unwrap();

        let mut a_session = session(&w, "a", Some(person()));
        connect(&a, &mut a_session).await;
        let mut b_session = session(&w, "b", Some(person()));
        connect(&b, &mut b_session).await;
        catch_up(&a, &mut a_session).await;

        let ids = |events: Vec<heem_protocol::sync::LogEvent>| {
            events
                .into_iter()
                .map(|e| e.data["id"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ids(a.events(&household, Seq(0)).await.unwrap()),
            vec!["from-b"]
        );
        assert_eq!(ids(b.events(&own, Seq(0)).await.unwrap()), vec!["from-a"]);
        assert!(a.waiting().await.unwrap().is_empty());
        assert!(b.waiting().await.unwrap().is_empty());

        for (client, id) in [(&a, "a"), (&b, "b")] {
            for log in [&own, &household] {
                assert_eq!(
                    w.log.read_to(&device(id), log).await.unwrap(),
                    client.position(log).await.unwrap(),
                    "device {id}, log {log:?}"
                );
            }
        }
        assert_eq!(a.position(&household).await.unwrap(), Seq(1));
        assert_eq!(b.position(&own).await.unwrap(), Seq(1));
    });
}

#[test]
fn an_approved_household_device_receives_no_event_of_a_private_log() {
    block_on(async {
        let w = world();
        let own = LogId::Person(person());
        let household = LogId::Household;
        w.devices
            .set(device("phone"), Some(DeviceAccess::Personal(person())));
        w.devices.set(device("h"), Some(DeviceAccess::Household));

        let phone = client();
        phone.change(change("private", own.clone())).await.unwrap();
        phone
            .change(change("public", household.clone()))
            .await
            .unwrap();
        connect(&phone, &mut session(&w, "phone", Some(person()))).await;

        // The household device asks for the private log too.
        let follow = Follow {
            from: vec![
                LogPosition {
                    log: own.clone(),
                    after: Seq(0),
                },
                LogPosition {
                    log: household.clone(),
                    after: Seq(0),
                },
            ],
        };
        let mut h_session = session(&w, "h", None);
        let pages = h_session.on_follow(follow.clone()).await.unwrap();
        assert!(!pages.is_empty());
        assert!(pages.iter().all(|p| p.log == household));
        let h = client();
        receive(&h, &mut h_session, pages).await;
        assert!(h.events(&own, Seq(0)).await.unwrap().is_empty());
        assert_eq!(h.events(&household, Seq(0)).await.unwrap().len(), 1);

        // Pushing to the private log is refused too.
        let result = h_session
            .on_push(Push {
                changes: vec![change("sneaky", own.clone())],
            })
            .await
            .unwrap();
        assert!(result.accepted.is_empty());

        // A device still waiting for approval gets nothing.
        let mut waiting = session(&w, "new", None);
        assert!(waiting.on_follow(follow).await.unwrap().is_empty());
        assert!(waiting.new_events().await.unwrap().is_empty());
    });
}
