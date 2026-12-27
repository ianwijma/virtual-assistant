use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use heem_protocol::ids::{LogId, Seq};
use heem_protocol::sync::LogEvent;

use crate::ports::PortError;
use crate::ports::storage::SavedEventStore;

/// A [`SavedEventStore`] in memory. For tests only, never the store of a running app.
#[derive(Default)]
pub struct MemorySavedEvents {
    events: Mutex<HashMap<LogId, BTreeMap<u64, LogEvent>>>,
}

impl MemorySavedEvents {
    /// A store that holds no events.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl SavedEventStore for MemorySavedEvents {
    async fn save(&self, log: &LogId, events: Vec<LogEvent>) -> Result<(), PortError> {
        let mut held = self.events.lock().unwrap();
        let saved = held.entry(log.clone()).or_default();
        for event in events {
            saved.insert(event.seq.0, event);
        }
        Ok(())
    }

    async fn after(&self, log: &LogId, after: Seq) -> Result<Vec<LogEvent>, PortError> {
        let held = self.events.lock().unwrap();
        Ok(held
            .get(log)
            .map(|saved| {
                saved
                    .range(after.0.saturating_add(1)..)
                    .map(|(_, event)| event.clone())
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn drop_record(&self, log: &LogId, record_key: &str) -> Result<(), PortError> {
        if let Some(saved) = self.events.lock().unwrap().get_mut(log) {
            let is_in_record = |key: &str| {
                key.strip_prefix(record_key)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            };
            saved.retain(|_, event| !event.record_key.as_deref().is_some_and(is_in_record));
        }
        Ok(())
    }
}
