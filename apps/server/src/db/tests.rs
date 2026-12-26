//! The sync of the core, run against the real database.

use std::sync::Arc;

use futures::executor::block_on;
use heem_core::fakes::{FakeClock, memory_sync_stores};
use heem_core::sync::{Positions, SyncClient, SyncSession};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Timestamp};
use heem_protocol::sync::{Change, Events, Follow, LogPosition, Push};
use serde_json::json;

use super::Database;
use super::devices::{DeviceAccess, MemoryDevices};
use super::event_log::SqliteEventLog;

struct World {
    log: Arc<SqliteEventLog>,
    devices: Arc<MemoryDevices>,
}

fn world() -> World {
    let db = Database::open_in_memory().unwrap();
    let devices = Arc::new(MemoryDevices::new());
    let clock = Arc::new(FakeClock::new(Timestamp(1000)));
    let log = Arc::new(SqliteEventLog::new(db, devices.clone(), clock));
    World { log, devices }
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
