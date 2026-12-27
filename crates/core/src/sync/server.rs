//! The server's side of sync, for one connected device.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use heem_protocol::ids::{DeviceId, LogId, PersonId, Seq, Version};
use heem_protocol::sync::{
    Accepted, Change, Events, Follow, LogEvent, NOT_ALLOWED, Push, PushResult, ReadTo,
    RefusedChange, SHARE_EVENT_PREFIX,
};

use super::positions::Positions;
use super::shared_history::{ShareId, SharedHistory};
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
    /// How far the device can be in each log: the positions it named in its
    /// follow, and what was sent since. Also of a log it may not follow now, for
    /// when it may again. The server's own record can lag behind it.
    reached: HashMap<LogId, Seq>,
    /// Whether the device has sent a follow.
    following: bool,
    /// The histories of records that were shared later. Absent: nothing is shared.
    shared_history: Option<Arc<dyn SharedHistory>>,
    /// The shares whose history this session has sent already.
    histories_sent: HashSet<ShareId>,
    /// The pages the device has not answered yet, oldest first. The device
    /// answers each with one `sync.read_to`, in order. The last page of a
    /// history names its share.
    unanswered: Vec<(LogId, Option<ShareId>)>,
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
            reached: HashMap::new(),
            following: false,
            shared_history: None,
            histories_sent: HashSet::new(),
            unanswered: Vec::new(),
        }
    }

    /// Send the history of a record that is shared after its events were written.
    pub fn with_shared_history(mut self, shared_history: Arc<dyn SharedHistory>) -> Self {
        self.shared_history = Some(shared_history);
        self
    }

    /// Start following. The server decides which logs are followed; a log the
    /// device names no position for starts at 0, and a log it may not follow is
    /// not sent. Returns the backlog.
    pub async fn on_follow(&mut self, follow: Follow) -> Result<Vec<Events>, PortError> {
        self.followed = Vec::new();
        self.reached = follow
            .from
            .into_iter()
            .map(|position| (position.log, position.after))
            .collect();
        self.following = true;
        self.new_events().await
    }

    /// The events of the followed logs the device has not been sent yet, in
    /// pages, log by log. Call it after any append by any device. Empty before
    /// a follow.
    ///
    /// The person's own log comes first and the histories of shared records
    /// last, so the end of an earlier share is read before the history of a new
    /// share of the same record.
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
                let after = self.reached.get(&log).copied().unwrap_or(Seq(0));
                staged.push((log, after));
            }
        }
        // The histories go up to where each log was sent before this step: what
        // comes after that is read below like every other event.
        let mut histories = Vec::new();
        for (log, sent) in &staged {
            for share in self.histories_to_send(log).await? {
                histories.push((log.clone(), share, *sent));
            }
        }
        let mut pages = Vec::new();
        let mut unanswered = Vec::new();
        for cursor in &mut staged {
            loop {
                let (log, after) = cursor.clone();
                let events = self.log.read(&self.device, &log, after, PAGE).await?;
                let Some(last) = events.last() else { break };
                cursor.1 = last.seq;
                let full = events.len() == PAGE as usize;
                unanswered.push((log.clone(), None));
                pages.push(Events { log, events });
                if !full {
                    break;
                }
            }
        }
        let mut histories_sent = Vec::new();
        for (log, share, up_to) in histories {
            for events in self.history_pages(share, up_to).await? {
                unanswered.push((log.clone(), None));
                pages.push(Events {
                    log: log.clone(),
                    events,
                });
                histories_sent.push(share);
            }
            if histories_sent.last() == Some(&share) {
                // The answer to the last page says that the device has it all.
                if let Some(last) = unanswered.last_mut() {
                    last.1 = Some(share);
                }
            } else if let Some(shared_history) = &self.shared_history {
                // Nothing was written before the share started, or before where
                // the device is: it gets every event in the usual way.
                shared_history.set_delivered(&self.device, share).await?;
            }
        }
        self.reached.extend(staged.iter().cloned());
        self.followed = staged;
        self.histories_sent.extend(histories_sent);
        self.unanswered.extend(unanswered);
        Ok(pages)
    }

    /// The shares of records in this log whose history goes to the device now.
    async fn histories_to_send(&self, log: &LogId) -> Result<Vec<ShareId>, PortError> {
        let Some(shared_history) = &self.shared_history else {
            return Ok(Vec::new());
        };
        let mut shares = shared_history.undelivered(&self.device, log).await?;
        shares.retain(|share| !self.histories_sent.contains(share));
        Ok(shares)
    }

    /// The events of a shared record up to a position, in pages.
    async fn history_pages(
        &self,
        share: ShareId,
        up_to: Seq,
    ) -> Result<Vec<Vec<LogEvent>>, PortError> {
        let mut pages = Vec::new();
        let Some(shared_history) = &self.shared_history else {
            return Ok(pages);
        };
        let mut after = Seq(0);
        loop {
            let events = shared_history.history(share, after, up_to, PAGE).await?;
            let Some(last) = events.last() else { break };
            after = last.seq;
            let full = events.len() == PAGE as usize;
            pages.push(events);
            if !full {
                break;
            }
        }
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
            if !self.may_write(&change, &allowed).await? {
                result.refused.push(RefusedChange {
                    change: change.change,
                    current: serde_json::Value::Null,
                    version: Version(0),
                    reason: Some(NOT_ALLOWED.to_string()),
                });
                continue;
            }
            if change.kind.starts_with(SHARE_EVENT_PREFIX) {
                result.refused.push(RefusedChange {
                    change: change.change,
                    current: serde_json::Value::Null,
                    version: Version(0),
                    reason: Some("only the server writes this event".to_string()),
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
    /// The answer to the last page of a history also says that the device has it.
    pub async fn on_read_to(&mut self, read_to: ReadTo) -> Result<(), PortError> {
        if let Some(at) = self
            .unanswered
            .iter()
            .position(|(log, _)| *log == read_to.log)
        {
            let share = self.unanswered[at].1;
            if let (Some(share), Some(shared_history)) = (share, &self.shared_history) {
                shared_history.set_delivered(&self.device, share).await?;
            }
            self.unanswered.remove(at);
        }
        let Some((_, sent)) = self.followed.iter().find(|(log, _)| *log == read_to.log) else {
            return Ok(());
        };
        let seq = read_to.seq.min(*sent);
        self.positions
            .set_read_to(&self.device, &read_to.log, seq)
            .await
    }

    /// A device writes to its own person's log and the household log. In a log
    /// reached through a share it changes only a record that its owner lets the
    /// person change.
    async fn may_write(&self, change: &Change, allowed: &[LogId]) -> Result<bool, PortError> {
        if !allowed.contains(&change.log) {
            return Ok(false);
        }
        let own = match &change.log {
            LogId::Household => true,
            LogId::Person(person) => self.person.as_ref() == Some(person),
        };
        if own {
            return Ok(true);
        }
        match (&self.shared_history, &change.record_key) {
            (Some(shares), Some(record_key)) => {
                shares
                    .may_change(&self.device, &change.log, record_key)
                    .await
            }
            _ => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_protocol::ids::Timestamp;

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
