//! The device's side of sync: the outbox, a position per log and a saved copy of the events.

use std::sync::Arc;

use heem_protocol::ids::{LogId, PersonId, Seq};
use heem_protocol::sync::{
    Change, Events, Follow, LogEvent, LogPosition, Push, PushResult, ReadTo, RefusedChange,
};

use crate::ports::PortError;
use crate::ports::storage::Storage;

const OUTBOX: &str = "sync/outbox/";
const POSITION: &str = "sync/position/";
const EVENTS: &str = "sync/events/";

fn other(error: impl std::fmt::Display) -> PortError {
    PortError::other(error.to_string())
}

/// The key part for one log: `household` or `person:<id>`.
fn log_key(log: &LogId) -> String {
    match log {
        LogId::Household => "household".to_string(),
        LogId::Person(person) => format!("person:{}", person.0),
    }
}

fn parse_log_key(key: &str) -> Option<LogId> {
    if key == "household" {
        return Some(LogId::Household);
    }
    key.strip_prefix("person:")
        .map(|id| LogId::Person(PersonId(id.to_string())))
}

/// A number padded so that key order is numeric order.
fn pad(number: u64) -> String {
    format!("{number:020}")
}

fn parse_number(bytes: &[u8]) -> Result<u64, PortError> {
    std::str::from_utf8(bytes)
        .map_err(other)?
        .parse()
        .map_err(other)
}

/// The device's side of sync. All state lives in the [`Storage`], so it
/// survives a restart. Make one client per store: two clients on the same
/// store would hand out the same outbox keys.
pub struct SyncClient {
    storage: Arc<dyn Storage>,
    /// Held while the outbox is read, written or emptied. Holds the last outbox
    /// counter handed out; it only grows, and starts from the highest key in
    /// storage on first use.
    outbox_lock: futures::lock::Mutex<Option<u64>>,
}

impl SyncClient {
    /// A client that keeps its state in this storage.
    pub fn new(storage: Arc<dyn Storage>) -> Self {
        Self {
            storage,
            outbox_lock: futures::lock::Mutex::new(None),
        }
    }

    /// Put a change in the outbox. It waits there until the server answers.
    pub async fn change(&self, change: Change) -> Result<(), PortError> {
        let mut last = self.outbox_lock.lock().await;
        let current = match *last {
            Some(counter) => counter,
            None => match self.storage.scan(OUTBOX).await?.pop() {
                Some((key, _)) => parse_number(&key.as_bytes()[OUTBOX.len()..])?,
                None => 0,
            },
        };
        let counter = current + 1;
        let value = serde_json::to_vec(&change).map_err(other)?;
        self.storage
            .put(vec![(format!("{OUTBOX}{}", pad(counter)), Some(value))])
            .await?;
        *last = Some(counter);
        Ok(())
    }

    /// The changes that wait to be sent or answered, oldest first.
    pub async fn waiting(&self) -> Result<Vec<Change>, PortError> {
        let _guard = self.outbox_lock.lock().await;
        Ok(self
            .outbox()
            .await?
            .into_iter()
            .map(|(_, change)| change)
            .collect())
    }

    /// What to send after the welcome, and on every reconnect: the follow with
    /// the position of every log held, and the whole outbox as one push (none
    /// when it is empty). A change sent twice is harmless.
    pub async fn on_connected(&self) -> Result<(Follow, Option<Push>), PortError> {
        let mut from = Vec::new();
        for (key, value) in self.storage.scan(POSITION).await? {
            if let Some(log) = parse_log_key(&key[POSITION.len()..]) {
                from.push(LogPosition {
                    log,
                    after: Seq(parse_number(&value)?),
                });
            }
        }
        let changes = self.waiting().await?;
        // (`waiting` takes the outbox lock itself.)
        let push = (!changes.is_empty()).then_some(Push { changes });
        Ok((Follow { from }, push))
    }

    /// Store new events and the new position in one write. Events at or below
    /// the position are skipped (a resend). Returns the `ReadTo` to send, or
    /// none when nothing new was stored.
    pub async fn on_events(&self, events: Events) -> Result<Option<ReadTo>, PortError> {
        let position = self.position(&events.log).await?;
        let key = log_key(&events.log);
        let mut writes = Vec::new();
        let mut last = position;
        for event in events.events.iter().filter(|event| event.seq > position) {
            let value = serde_json::to_vec(event).map_err(other)?;
            writes.push((format!("{EVENTS}{key}/{}", pad(event.seq.0)), Some(value)));
            last = last.max(event.seq);
        }
        if writes.is_empty() {
            return Ok(None);
        }
        writes.push((
            format!("{POSITION}{key}"),
            Some(last.0.to_string().into_bytes()),
        ));
        self.storage.put(writes).await?;
        Ok(Some(ReadTo {
            log: events.log,
            seq: last,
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
        let mut writes = Vec::new();
        let mut refused = Vec::new();
        for (key, change) in self.outbox().await? {
            if let Some(answer) = result.refused.iter().find(|r| r.change == change.change) {
                refused.push((change, answer.clone()));
                writes.push((key, None));
            } else if result.accepted.iter().any(|a| a.change == change.change) {
                writes.push((key, None));
            }
        }
        if !writes.is_empty() {
            self.storage.put(writes).await?;
        }
        Ok(refused)
    }

    /// How far this device has stored a log. `Seq(0)` when it holds nothing.
    pub async fn position(&self, log: &LogId) -> Result<Seq, PortError> {
        match self
            .storage
            .get(&format!("{POSITION}{}", log_key(log)))
            .await?
        {
            Some(value) => Ok(Seq(parse_number(&value)?)),
            None => Ok(Seq(0)),
        }
    }

    /// The saved copy of one log after a position, in order.
    pub async fn events(&self, log: &LogId, after: Seq) -> Result<Vec<LogEvent>, PortError> {
        let prefix = format!("{EVENTS}{}/", log_key(log));
        let mut events = Vec::new();
        for (_, value) in self.storage.scan(&prefix).await? {
            let event: LogEvent = serde_json::from_slice(&value).map_err(other)?;
            if event.seq > after {
                events.push(event);
            }
        }
        Ok(events)
    }

    /// The outbox with its storage keys, oldest first.
    async fn outbox(&self) -> Result<Vec<(String, Change)>, PortError> {
        self.storage
            .scan(OUTBOX)
            .await?
            .into_iter()
            .map(|(key, value)| Ok((key, serde_json::from_slice(&value).map_err(other)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use heem_protocol::ids::{ChangeId, DeviceId, Timestamp, Version};
    use serde_json::json;

    use super::*;
    use crate::fakes::{FakeClock, MemoryEventLog, MemoryStorage};
    use crate::sync::{MemoryPositions, SyncSession};

    fn change(id: &str, log: LogId, record_key: Option<&str>, based_on: Option<u64>) -> Change {
        Change {
            change: ChangeId(id.to_string()),
            log,
            record_key: record_key.map(str::to_string),
            based_on: based_on.map(Version),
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
            let a = SyncClient::new(Arc::new(MemoryStorage::new()));
            let b = SyncClient::new(Arc::new(MemoryStorage::new()));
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
            let client = SyncClient::new(Arc::new(MemoryStorage::new()));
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
