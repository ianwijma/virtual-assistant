use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Version};
use heem_protocol::sync::LogEvent;

use crate::ports::PortError;
use crate::ports::clock::Clock;
use crate::ports::event_log::{Appended, EventLog, NewEvent};

#[derive(Default)]
struct State {
    logs: HashMap<LogId, Vec<LogEvent>>,
    /// The version and latest data of each record.
    record_versions: HashMap<(LogId, String), (Version, serde_json::Value)>,
    /// Where each change was stored.
    changes: HashMap<(LogId, ChangeId), Seq>,
    /// Which person a device belongs to.
    persons: HashMap<DeviceId, PersonId>,
}

/// An [`EventLog`] that keeps everything in memory.
pub struct MemoryEventLog {
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
}

impl MemoryEventLog {
    /// An empty log set. Events are stamped with this clock.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            state: Mutex::new(State::default()),
        }
    }

    /// Say that a device belongs to a person, so `logs_for` includes the person's log.
    pub fn register_device(&self, device: DeviceId, person: PersonId) {
        self.state.lock().unwrap().persons.insert(device, person);
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl EventLog for MemoryEventLog {
    async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        let mut state = self.state.lock().unwrap();
        if let Some(change) = &event.change
            && let Some(seq) = state.changes.get(&(log.clone(), change.clone()))
        {
            return Ok(Appended::Duplicate(*seq));
        }
        if let Some(record_key) = &event.record_key
            && let Some((version, current)) = state
                .record_versions
                .get(&(log.clone(), record_key.clone()))
            && (event.creates_record || event.based_on.is_some_and(|based_on| *version > based_on))
        {
            return Ok(Appended::Refused {
                current: Some(current.clone()),
                version: *version,
            });
        }
        let at = self.clock.now();
        let events = state.logs.entry(log.clone()).or_default();
        let seq = Seq(events.len() as u64 + 1);
        events.push(LogEvent {
            seq,
            kind: event.kind,
            record_key: event.record_key.clone(),
            by: event.by,
            at,
            data: event.data.clone(),
        });
        if let Some(record_key) = event.record_key {
            state
                .record_versions
                .insert((log.clone(), record_key), (Version(seq.0), event.data));
        }
        if let Some(change) = event.change {
            state.changes.insert((log.clone(), change), seq);
        }
        Ok(Appended::Stored(seq))
    }

    async fn read(
        &self,
        device: &DeviceId,
        log: &LogId,
        after: Seq,
        limit: u32,
    ) -> Result<Vec<LogEvent>, PortError> {
        if !self.logs_for(device).await?.contains(log) {
            return Err(PortError::refused("this device may not read that log"));
        }
        let state = self.state.lock().unwrap();
        Ok(state
            .logs
            .get(log)
            .map(|events| {
                events
                    .iter()
                    .filter(|e| e.seq > after)
                    .take(limit as usize)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn logs_for(&self, device: &DeviceId) -> Result<Vec<LogId>, PortError> {
        let state = self.state.lock().unwrap();
        let mut logs = Vec::new();
        if let Some(person) = state.persons.get(device) {
            logs.push(LogId::Person(person.clone()));
        }
        logs.push(LogId::Household);
        Ok(logs)
    }
}
