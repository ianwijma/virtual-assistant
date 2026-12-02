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
pub struct SyncSession {
    log: Arc<dyn EventLog>,
    positions: Arc<dyn Positions>,
    device: DeviceId,
    person: Option<PersonId>,
    /// The logs the device follows, and how far events were sent in each.
    followed: Vec<(LogId, Seq)>,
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
        self.new_events().await
    }

    /// The events of the followed logs the device has not been sent yet, in
    /// pages, log by log. Call it after any append by any device. Empty before
    /// a follow.
    pub async fn new_events(&mut self) -> Result<Vec<Events>, PortError> {
        let mut pages = Vec::new();
        for index in 0..self.followed.len() {
            loop {
                let (log, after) = self.followed[index].clone();
                let events = self.log.read(&self.device, &log, after, PAGE).await?;
                let Some(last) = events.last() else { break };
                self.followed[index].1 = last.seq;
                let full = events.len() == PAGE as usize;
                pages.push(Events { log, events });
                if !full {
                    break;
                }
            }
        }
        Ok(pages)
    }

    /// Store the changes of a push. One answer for the whole push; a refused
    /// change does not stop the others. The caller then calls
    /// [`SyncSession::new_events`].
    pub async fn on_push(&mut self, push: Push) -> Result<PushResult, PortError> {
        let allowed = self.log.logs_for(&self.device).await?;
        let mut result = PushResult {
            accepted: Vec::new(),
            refused: Vec::new(),
        };
        for change in push.changes {
            if !self.may_write(&change.log, &allowed) {
                result.refused.push(RefusedChange {
                    change: change.change,
                    current: serde_json::Value::Null,
                    version: Version(0),
                });
                continue;
            }
            let appended = self
                .log
                .append(
                    &change.log,
                    NewEvent {
                        change: Some(change.change.clone()),
                        kind: change.kind,
                        thing: change.thing,
                        based_on: change.based_on,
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
                }),
            }
        }
        Ok(result)
    }

    /// Remember how far the device has stored a log. Ignored for a log the
    /// device may not follow.
    pub async fn on_read_to(&mut self, read_to: ReadTo) -> Result<(), PortError> {
        if !self.followed.iter().any(|(log, _)| *log == read_to.log) {
            return Ok(());
        }
        self.positions
            .set_read_to(&self.device, &read_to.log, read_to.seq)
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
