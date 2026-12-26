//! The server's side of sync, for one connected device.

use std::sync::Arc;

use heem_protocol::ids::{DeviceId, LogId, PersonId, Seq, Version};
use heem_protocol::sync::{Accepted, Events, Follow, Push, PushResult, ReadTo, RefusedChange};

use super::positions::Positions;
use crate::ports::PortError;
use crate::ports::event_log::{Appended, EventLog, NewEvent};

/// How many events are sent in one `sync.events` message.
pub const PAGE: u32 = 200;

/// The server's side of sync for one connected device.
///
/// It decides which logs the device follows, stores what the device pushes,
/// and says which events the device has not been sent yet.
///
/// The session keeps the person it was made with, so the connection must end
/// it when the device's access changes (revoked, or moved to another person).
pub struct SyncSession {
    log: Arc<dyn EventLog>,
    positions: Arc<dyn Positions>,
    device: DeviceId,
    person: Option<PersonId>,
    /// The logs the device follows, and how far events were sent in each.
    followed: Vec<(LogId, Seq)>,
    /// Whether the device has sent a follow.
    following: bool,
}

impl SyncSession {
    /// A session for one device. `person` is absent for a household device.
    pub fn new(
        log: Arc<dyn EventLog>,
        positions: Arc<dyn Positions>,
        device: DeviceId,
        person: Option<PersonId>,
    ) -> Self {
        Self {
            log,
            positions,
            device,
            person,
            followed: Vec::new(),
            following: false,
        }
    }

    /// Start following. The server decides which logs are followed; a log the
    /// device names no position for starts at 0, and logs it may not follow are
    /// ignored. Returns the backlog.
    pub async fn on_follow(&mut self, follow: Follow) -> Result<Vec<Events>, PortError> {
        let allowed = self.log.logs_for(&self.device).await?;
        self.followed = allowed
            .into_iter()
            .map(|log| {
                let after = follow
                    .from
                    .iter()
                    .find(|position| position.log == log)
                    .map_or(Seq(0), |position| position.after);
                (log, after)
            })
            .collect();
        self.following = true;
        self.new_events().await
    }

    /// The events of the followed logs the device has not been sent yet, in
    /// pages, log by log. Call it after any append by any device. Empty before
    /// a follow.
    pub async fn new_events(&mut self) -> Result<Vec<Events>, PortError> {
        if !self.following {
            return Ok(Vec::new());
        }
        // Work on a copy of the cursors; keep it only when every read worked.
        let allowed = self.log.logs_for(&self.device).await?;
        let mut staged: Vec<(LogId, Seq)> = self
            .followed
            .iter()
            .filter(|(log, _)| allowed.contains(log))
            .cloned()
            .collect();
        for log in allowed {
            if !staged.iter().any(|(followed, _)| *followed == log) {
                let after = self.positions.read_to(&self.device, &log).await?;
                staged.push((log, after));
            }
        }
        let mut pages = Vec::new();
        for cursor in &mut staged {
            loop {
                let (log, after) = cursor.clone();
                let events = self.log.read(&self.device, &log, after, PAGE).await?;
                let Some(last) = events.last() else { break };
                cursor.1 = last.seq;
                let full = events.len() == PAGE as usize;
                pages.push(Events { log, events });
                if !full {
                    break;
                }
            }
        }
        self.followed = staged;
        Ok(pages)
    }

    /// Store the changes of a push. One answer for the whole push; a refused
    /// change does not stop the others. The caller then calls
    /// [`SyncSession::new_events`].
    pub async fn on_push(&mut self, push: Push) -> Result<PushResult, PortError> {
        let mut result = PushResult {
            accepted: Vec::new(),
            refused: Vec::new(),
        };
        for change in push.changes {
            // Checked again for every change: access can end in the middle of a push.
            let allowed = self.log.logs_for(&self.device).await?;
            if !self.may_write(&change.log, &allowed) {
                result.refused.push(RefusedChange {
                    change: change.change,
                    current: serde_json::Value::Null,
                    version: Version(0),
                    reason: None,
                });
                continue;
            }
            let appended = self
                .log
                .append_from(
                    &self.device,
                    &change.log,
                    NewEvent {
                        change: Some(change.change.clone()),
                        kind: change.kind,
                        record_key: change.record_key,
                        based_on: change.based_on,
                        creates_record: change.creates_record,
                        by: self.person.clone(),
                        data: change.data,
                    },
                )
                .await?;
            match appended {
                Appended::Stored(seq) | Appended::Duplicate(seq) => {
                    result.accepted.push(Accepted {
                        change: change.change,
                        seq,
                    });
                }
                Appended::Refused { current, version } => result.refused.push(RefusedChange {
                    change: change.change,
                    current: current.unwrap_or(serde_json::Value::Null),
                    version,
                    reason: None,
                }),
            }
        }
        Ok(result)
    }

    /// Remember how far the device has stored a log. Ignored for a log the
    /// device may not follow. Never beyond what was sent to the device.
    pub async fn on_read_to(&mut self, read_to: ReadTo) -> Result<(), PortError> {
        let Some((_, sent)) = self.followed.iter().find(|(log, _)| *log == read_to.log) else {
            return Ok(());
        };
        let seq = read_to.seq.min(*sent);
        self.positions
            .set_read_to(&self.device, &read_to.log, seq)
            .await
    }

    /// A device writes only to its own person's log and the household log. A
    /// log reached through a share is read-only.
    fn may_write(&self, log: &LogId, allowed: &[LogId]) -> bool {
        let own = match log {
            LogId::Household => true,
            LogId::Person(person) => self.person.as_ref() == Some(person),
        };
        own && allowed.contains(log)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_protocol::ids::Timestamp;
    use heem_protocol::sync::{Change, LogEvent};

    use super::*;
    use crate::fakes::{FakeClock, MemoryEventLog};
    use crate::sync::MemoryPositions;

    /// A log set that can also share another person's log, and stop sharing it.
    struct Shared {
        inner: MemoryEventLog,
        shared: LogId,
        on: Mutex<bool>,
    }

    #[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
    #[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
    impl EventLog for Shared {
        async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
            self.inner.append(log, event).await
        }
        async fn read(
            &self,
            device: &DeviceId,
            log: &LogId,
            after: Seq,
            limit: u32,
        ) -> Result<Vec<LogEvent>, PortError> {
            if *log == self.shared && !*self.on.lock().unwrap() {
                return Err(PortError::refused("share ended"));
            }
            if *log == self.shared {
                return Ok(Vec::new());
            }
            self.inner.read(device, log, after, limit).await
        }
        async fn logs_for(&self, device: &DeviceId) -> Result<Vec<LogId>, PortError> {
            let mut logs = self.inner.logs_for(device).await?;
            if *self.on.lock().unwrap() {
                logs.push(self.shared.clone());
            }
            Ok(logs)
        }
    }

    fn change(id: &str) -> Change {
        Change {
            change: heem_protocol::ids::ChangeId(id.to_string()),
            log: LogId::Household,
            record_key: None,
            based_on: None,
            creates_record: false,
            kind: "k".to_string(),
            data: serde_json::Value::Null,
        }
    }

    fn setup() -> (Arc<Shared>, Arc<MemoryPositions>, SyncSession) {
        let inner = MemoryEventLog::new(Arc::new(FakeClock::new(Timestamp(1))));
        let device = DeviceId("d".to_string());
        let person = PersonId("p1".to_string());
        inner.register_device(device.clone(), person.clone());
        let log = Arc::new(Shared {
            inner,
            shared: LogId::Person(PersonId("p2".to_string())),
            on: Mutex::new(true),
        });
        let positions = Arc::new(MemoryPositions::new());
        let session = SyncSession::new(log.clone(), positions.clone(), device, Some(person));
        (log, positions, session)
    }

    #[test]
    fn ended_share_does_not_stall_other_logs() {
        block_on(async {
            let (log, _, mut session) = setup();
            session.on_follow(Follow { from: vec![] }).await.unwrap();
            *log.on.lock().unwrap() = false;
            session
                .on_push(Push {
                    changes: vec![change("c1")],
                })
                .await
                .unwrap();
            let pages = session.new_events().await.unwrap();
            assert_eq!(pages.len(), 1);
            assert_eq!(pages[0].log, LogId::Household);
        });
    }

    #[test]
    fn read_to_is_capped_at_what_was_sent() {
        block_on(async {
            let (_, positions, mut session) = setup();
            session.on_follow(Follow { from: vec![] }).await.unwrap();
            session
                .on_push(Push {
                    changes: vec![change("c1")],
                })
                .await
                .unwrap();
            session.new_events().await.unwrap();
            let read_to = ReadTo {
                log: LogId::Household,
                seq: Seq(99),
            };
            session.on_read_to(read_to).await.unwrap();
            let device = DeviceId("d".to_string());
            assert_eq!(
                positions.read_to(&device, &LogId::Household).await.unwrap(),
                Seq(1)
            );
        });
    }
}
