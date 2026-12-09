use std::sync::Arc;

use futures::executor::block_on;
use heem_core::fakes::{FakeClock, MemoryEventLog};
use heem_core::ports::storage::Storage;
use heem_core::sync::{MemoryPositions, SyncClient, SyncSession};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Timestamp};
use heem_protocol::sync::{Change, Follow, Push};
use serde_json::json;

use super::{DeviceStore, MIGRATIONS};

fn change(id: &str) -> Change {
    Change {
        change: ChangeId(id.to_string()),
        log: LogId::Household,
        record_key: None,
        based_on: None,
        kind: "list.item_added".to_string(),
        data: json!({ "id": id }),
    }
}

fn person() -> PersonId {
    PersonId("p1".to_string())
}

fn server() -> Arc<MemoryEventLog> {
    Arc::new(MemoryEventLog::new(Arc::new(FakeClock::new(Timestamp(1)))))
}

fn session(log: &Arc<MemoryEventLog>, device: &str) -> SyncSession {
    let device = DeviceId(device.to_string());
    log.register_device(device.clone(), person());
    SyncSession::new(
        log.clone(),
        Arc::new(MemoryPositions::new()),
        device,
        Some(person()),
    )
}

fn ids(changes: &[Change]) -> Vec<String> {
    changes.iter().map(|c| c.change.0.clone()).collect()
}

#[test]
fn migrations_validate() {
    MIGRATIONS.validate().unwrap();
}

#[test]
fn put_get_scan_delete() {
    block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        store
            .put(vec![
                ("a/2".to_string(), Some(b"two".to_vec())),
                ("a/1".to_string(), Some(b"one".to_vec())),
                ("b/1".to_string(), Some(b"other".to_vec())),
            ])
            .await
            .unwrap();
        assert_eq!(store.get("a/1").await.unwrap(), Some(b"one".to_vec()));
        assert_eq!(store.get("missing").await.unwrap(), None);

        let scanned = store.scan("a/").await.unwrap();
        let keys: Vec<&str> = scanned.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(keys, ["a/1", "a/2"]);

        store.put(vec![("a/1".to_string(), None)]).await.unwrap();
        assert_eq!(store.get("a/1").await.unwrap(), None);
        assert_eq!(store.scan("a/").await.unwrap().len(), 1);
    });
}

#[test]
fn scan_excludes_neighbouring_keys() {
    block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let writes = ["a", "a/1", "a0", "b/1"]
            .map(|key| (key.to_string(), Some(key.as_bytes().to_vec())))
            .to_vec();
        store.put(writes).await.unwrap();
        let keys = |scanned: Vec<(String, Vec<u8>)>| -> Vec<String> {
            scanned.into_iter().map(|(key, _)| key).collect()
        };
        assert_eq!(keys(store.scan("a/").await.unwrap()), ["a/1"]);
        assert_eq!(keys(store.scan("").await.unwrap()).len(), 4);
        assert_eq!(keys(store.scan("\u{10FFFF}").await.unwrap()).len(), 0);
    });
}

#[test]
fn survives_a_restart_and_catches_up() {
    block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("device.sqlite");
        let log = server();
        let mut session_b = session(&log, "b");
        session_b
            .on_follow(Follow { from: Vec::new() })
            .await
            .unwrap();

        let seq1 = {
            let store = DeviceStore::open(&path).unwrap();
            let client = SyncClient::new(Arc::new(store.clone()));
            store
                .put(vec![("launcher/usage/x".to_string(), Some(b"7".to_vec()))])
                .await
                .unwrap();

            // B pushes one household change: event seq 1.
            let result = session_b
                .on_push(Push {
                    changes: vec![change("b1")],
                })
                .await
                .unwrap();
            let seq1 = result.accepted[0].seq;

            // A connects and stores what it is sent.
            let mut session_a = session(&log, "a");
            let (follow, _) = client.on_connected().await.unwrap();
            for events in session_a.on_follow(follow).await.unwrap() {
                client.on_events(events).await.unwrap();
            }
            assert_eq!(client.position(&LogId::Household).await.unwrap(), seq1);

            // A queues two changes offline.
            client.change(change("a1")).await.unwrap();
            client.change(change("a2")).await.unwrap();
            seq1
        };

        // Restart: a new store on the same file, a new client.
        let store = DeviceStore::open(&path).unwrap();
        let client = SyncClient::new(Arc::new(store.clone()));
        assert_eq!(
            store.get("launcher/usage/x").await.unwrap(),
            Some(b"7".to_vec())
        );
        assert_eq!(ids(&client.waiting().await.unwrap()), ["a1", "a2"]);
        assert_eq!(client.position(&LogId::Household).await.unwrap(), seq1);
        assert_eq!(
            client
                .events(&LogId::Household, Seq(0))
                .await
                .unwrap()
                .len(),
            1
        );

        // The outbox counter continues: nothing is overwritten.
        client.change(change("a3")).await.unwrap();
        assert_eq!(ids(&client.waiting().await.unwrap()), ["a1", "a2", "a3"]);

        // B pushes another change: seq 2.
        let result = session_b
            .on_push(Push {
                changes: vec![change("b2")],
            })
            .await
            .unwrap();
        let seq2 = result.accepted[0].seq;

        // A reconnects with a fresh session and catches up.
        let (follow, push) = client.on_connected().await.unwrap();
        assert!(
            follow
                .from
                .iter()
                .any(|p| p.log == LogId::Household && p.after == seq1)
        );
        let mut session_a2 = session(&log, "a");
        let backlog = session_a2.on_follow(follow).await.unwrap();
        let received: Vec<_> = backlog.iter().flat_map(|e| e.events.iter()).collect();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].seq, seq2);
        for events in backlog {
            client.on_events(events).await.unwrap();
        }
        assert_eq!(client.position(&LogId::Household).await.unwrap(), seq2);
        assert_eq!(
            client
                .events(&LogId::Household, Seq(0))
                .await
                .unwrap()
                .len(),
            2
        );

        // The outbox goes out and is answered.
        let result = session_a2.on_push(push.unwrap()).await.unwrap();
        assert!(client.on_push_result(result).await.unwrap().is_empty());
        assert!(client.waiting().await.unwrap().is_empty());
    });
}
