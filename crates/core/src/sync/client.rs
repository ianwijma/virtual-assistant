//! The device's side of sync: the outbox, a position per log and a saved copy of the events.

use heem_protocol::ids::{LogId, Seq};
use heem_protocol::sync::{
    Change, Events, Follow, LogEvent, Push, PushResult, ReadTo, RefusedChange, SHARE_ENDED,
    ShareEnded,
};

use crate::ports::PortError;
use crate::ports::storage::SyncStores;

/// The device's side of sync. All state lives in the [`SyncStores`], so it
/// survives a restart (when the stores are backed by the platform).
pub struct SyncClient {
    stores: SyncStores,
    /// Held while a push result reads the outbox and removes from it, so the
    /// two steps do not interleave with another push result.
    outbox_lock: futures::lock::Mutex<()>,
}

impl SyncClient {
    /// A client that keeps its state in these stores.
    pub fn new(stores: SyncStores) -> Self {
        Self {
            stores,
            outbox_lock: futures::lock::Mutex::new(()),
        }
    }

    /// Put a change in the outbox. It waits there until the server answers.
    pub async fn change(&self, change: Change) -> Result<(), PortError> {
        self.stores.outbox.add(change).await
    }

    /// The changes that wait to be sent or answered, oldest first.
    pub async fn waiting(&self) -> Result<Vec<Change>, PortError> {
        self.stores.outbox.waiting().await
    }

    /// What to send after the welcome, and on every reconnect: the follow with
    /// the position of every log held, and the whole outbox as one push (none
    /// when it is empty). A change sent twice is harmless.
    pub async fn on_connected(&self) -> Result<(Follow, Option<Push>), PortError> {
        let from = self.stores.read_positions.all().await?;
        let changes = self.waiting().await?;
        let push = (!changes.is_empty()).then_some(Push { changes });
        Ok((Follow { from }, push))
    }

    /// Save events by their position in the log, then move the position on.
    /// Events at or below it are stored too: they are the history of a record
    /// that was shared later, or a resend, which replaces the same events. An
    /// ended share drops the copy of its record, once: read again below the
    /// position it does nothing, as the record may be shared anew. Returns the
    /// `ReadTo` to send, for every message with events, so the server knows each
    /// one is stored.
    pub async fn on_events(&self, events: Events) -> Result<Option<ReadTo>, PortError> {
        let position = self.position(&events.log).await?;
        let Some(last) = events.events.iter().map(|event| event.seq).max() else {
            return Ok(None);
        };
        let ended = ended_shares(&events, position);
        // The events go first, then the position. A crash in between leaves a
        // position that lags; the resend then replaces the same seqs.
        self.stores
            .saved_events
            .save(&events.log, events.events)
            .await?;
        for share in ended {
            self.stores
                .saved_events
                .drop_record(&LogId::Person(share.owner), &share.record_key)
                .await?;
        }
        if last > position {
            self.stores.read_positions.set(&events.log, last).await?;
        }
        Ok(Some(ReadTo {
            log: events.log,
            seq: last.max(position),
        }))
    }

    /// The server's answer to a push. Accepted and refused changes both leave
    /// the outbox. Returns each refused change with the device's own change, so
    /// the screen can show both values.
    pub async fn on_push_result(
        &self,
        result: PushResult,
    ) -> Result<Vec<(Change, RefusedChange)>, PortError> {
        let _guard = self.outbox_lock.lock().await;
        let mut accepted = Vec::new();
        let mut refused_ids = Vec::new();
        let mut refused = Vec::new();
        for change in self.stores.outbox.waiting().await? {
            if let Some(answer) = result.refused.iter().find(|r| r.change == change.change) {
                refused_ids.push(change.change.clone());
                refused.push((change, answer.clone()));
            } else if result.accepted.iter().any(|a| a.change == change.change) {
                accepted.push(change.change);
            }
        }
        if !accepted.is_empty() || !refused_ids.is_empty() {
            self.stores
                .outbox
                .remove_answered(accepted, refused_ids)
                .await?;
        }
        Ok(refused)
    }

    /// How far this device has stored a log. `Seq(0)` when it holds nothing.
    pub async fn position(&self, log: &LogId) -> Result<Seq, PortError> {
        Ok(self
            .stores
            .read_positions
            .position(log)
            .await?
            .unwrap_or(Seq(0)))
    }

    /// The saved copy of one log after a position, in order.
    pub async fn events(&self, log: &LogId, after: Seq) -> Result<Vec<LogEvent>, PortError> {
        self.stores.saved_events.after(log, after).await
    }
}

/// The shares the events after `position` end. They count only in a person's own
/// log, and never for that person's own records.
fn ended_shares(events: &Events, position: Seq) -> Vec<ShareEnded> {
    let LogId::Person(person) = &events.log else {
        return Vec::new();
    };
    events
        .events
        .iter()
        .filter(|event| event.kind == SHARE_ENDED && event.seq > position)
        .filter_map(|event| serde_json::from_value::<ShareEnded>(event.data.clone()).ok())
        .filter(|share| share.owner != *person)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use futures::executor::block_on;
    use heem_protocol::ids::{ChangeId, DeviceId, PersonId, Timestamp, Version};
    use serde_json::json;

    use super::*;
    use crate::fakes::{FakeClock, MemoryEventLog, memory_sync_stores};
    use crate::sync::{MemoryPositions, SyncSession};

    fn change(id: &str, log: LogId, record_key: Option<&str>, based_on: Option<u64>) -> Change {
        Change {
            change: ChangeId(id.to_string()),
            log,
            record_key: record_key.map(str::to_string),
            based_on: based_on.map(Version),
            creates_record: false,
            kind: "list.item_added".to_string(),
            data: json!({ "id": id }),
        }
    }

    fn person() -> PersonId {
        PersonId("p1".to_string())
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

    fn server() -> Arc<MemoryEventLog> {
        Arc::new(MemoryEventLog::new(Arc::new(FakeClock::new(Timestamp(1)))))
    }

    #[test]
    fn offline_change_reaches_the_other_device_once() {
        block_on(async {
            let log = server();
            let a = SyncClient::new(memory_sync_stores());
            let b = SyncClient::new(memory_sync_stores());
            let mut a_session = session(&log, "a");
            let mut b_session = session(&log, "b");

            // B connects first and holds nothing.
            let (follow, _) = b.on_connected().await.unwrap();
            for events in b_session.on_follow(follow).await.unwrap() {
                b.on_events(events).await.unwrap();
            }

            // A queues a change offline, then connects.
            a.change(change("c1", LogId::Household, None, None))
                .await
                .unwrap();
            let (follow, push) = a.on_connected().await.unwrap();
            let push = push.unwrap();
            a_session.on_follow(follow).await.unwrap();
            let result = a_session.on_push(push.clone()).await.unwrap();
            assert_eq!(result.accepted.len(), 1);
            let seq = result.accepted[0].seq;
            assert!(a.on_push_result(result).await.unwrap().is_empty());
            assert!(a.waiting().await.unwrap().is_empty());

            // A resend is accepted with the same seq and makes no second event.
            let again = a_session.on_push(push).await.unwrap();
            assert_eq!(again.accepted[0].seq, seq);

            // B reconnects with its old position and gets exactly one event.
            let (follow, push) = b.on_connected().await.unwrap();
            assert!(push.is_none());
            let backlog = b_session.on_follow(follow).await.unwrap();
            let mut read_to = None;
            for events in backlog {
                read_to = b.on_events(events).await.unwrap().or(read_to);
            }
            assert_eq!(read_to.unwrap().seq, seq);
            let stored = b.events(&LogId::Household, Seq(0)).await.unwrap();
            assert_eq!(stored.len(), 1);
            assert_eq!(stored[0].by, Some(person()));
            assert_eq!(b.position(&LogId::Household).await.unwrap(), seq);
        });
    }

    #[test]
    fn stale_change_is_refused_and_the_other_is_accepted() {
        block_on(async {
            let log = server();
            let client = SyncClient::new(memory_sync_stores());
            let mut s = session(&log, "a");
            let household = LogId::Household;

            // Someone else changed the record: its version is now 1.
            let first = Push {
                changes: vec![change("c0", household.clone(), Some("t"), None)],
            };
            s.on_push(first).await.unwrap();

            // Version 0 is older than the record's version 1.
            client
                .change(change("c1", household.clone(), Some("t"), Some(0)))
                .await
                .unwrap();
            client
                .change(change("c2", household.clone(), None, None))
                .await
                .unwrap();
            let (_, push) = client.on_connected().await.unwrap();
            let result = s.on_push(push.unwrap()).await.unwrap();
            assert_eq!(result.accepted.len(), 1);
            assert_eq!(result.refused.len(), 1);

            let refused = client.on_push_result(result).await.unwrap();
            assert_eq!(refused.len(), 1);
            assert_eq!(refused[0].0.change, ChangeId("c1".to_string()));
            assert_eq!(refused[0].1.version, Version(1));
            assert!(client.waiting().await.unwrap().is_empty());
        });
    }

    #[test]
    fn a_record_made_on_two_devices_offline_keeps_the_first() {
        block_on(async {
            let log = server();
            let mut results = Vec::new();
            for id in ["a", "b"] {
                let client = SyncClient::new(memory_sync_stores());
                let mut made = change(id, LogId::Household, Some("t"), None);
                made.creates_record = true;
                client.change(made).await.unwrap();
                let (_, push) = client.on_connected().await.unwrap();
                let mut s = session(&log, id);
                results.push(s.on_push(push.unwrap()).await.unwrap());
            }
            assert_eq!(results[0].accepted.len(), 1);
            assert!(results[1].accepted.is_empty());
            assert_eq!(results[1].refused[0].current, json!({ "id": "a" }));
            assert_eq!(results[1].refused[0].version, Version(1));
        });
    }

    #[test]
    fn an_ended_share_that_is_read_again_does_not_drop_the_new_share() {
        block_on(async {
            let client = SyncClient::new(memory_sync_stores());
            let owner = PersonId("sam".to_string());
            let event = |kind: &str, record_key: Option<&str>, data| LogEvent {
                seq: Seq(1),
                kind: kind.to_string(),
                record_key: record_key.map(str::to_string),
                by: None,
                at: Timestamp(1),
                data,
            };
            let theirs = Events {
                log: LogId::Person(owner.clone()),
                events: vec![event("list.created", Some("t"), json!({}))],
            };
            let ended = Events {
                log: LogId::Person(person()),
                events: vec![event(
                    SHARE_ENDED,
                    None,
                    json!({ "owner": owner, "record_key": "t" }),
                )],
            };
            client.on_events(theirs.clone()).await.unwrap();
            client.on_events(ended.clone()).await.unwrap();
            assert!(client.events(&theirs.log, Seq(0)).await.unwrap().is_empty());

            // Shared anew, and the old end comes once more.
            client.on_events(theirs.clone()).await.unwrap();
            client.on_events(ended).await.unwrap();
            assert_eq!(client.events(&theirs.log, Seq(0)).await.unwrap().len(), 1);
        });
    }

    #[test]
    fn push_to_another_persons_log_is_refused() {
        block_on(async {
            let log = server();
            let mut s = session(&log, "a");
            let theirs = LogId::Person(PersonId("p2".to_string()));
            let result = s
                .on_push(Push {
                    changes: vec![change("c1", theirs, None, None)],
                })
                .await
                .unwrap();
            assert!(result.accepted.is_empty());
            assert_eq!(result.refused.len(), 1);
            assert_eq!(result.refused[0].version, Version(0));
        });
    }
}
