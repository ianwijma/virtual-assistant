use std::sync::Mutex;

use heem_protocol::ids::{LogId, Seq};
use heem_protocol::sync::LogPosition;

use crate::ports::PortError;
use crate::ports::storage::ReadPositionStore;

/// A [`ReadPositionStore`] in memory. For tests only, never the store of a running app.
#[derive(Default)]
pub struct MemoryReadPositions {
    positions: Mutex<Vec<LogPosition>>,
}

impl MemoryReadPositions {
    /// A store that holds no log.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl ReadPositionStore for MemoryReadPositions {
    async fn position(&self, log: &LogId) -> Result<Option<Seq>, PortError> {
        let positions = self.positions.lock().unwrap();
        Ok(positions
            .iter()
            .find(|held| &held.log == log)
            .map(|held| held.after))
    }

    async fn all(&self) -> Result<Vec<LogPosition>, PortError> {
        Ok(self.positions.lock().unwrap().clone())
    }

    async fn set(&self, log: &LogId, seq: Seq) -> Result<(), PortError> {
        let mut positions = self.positions.lock().unwrap();
        match positions.iter_mut().find(|held| &held.log == log) {
            Some(held) => held.after = seq,
            None => positions.push(LogPosition {
                log: log.clone(),
                after: seq,
            }),
        }
        Ok(())
    }
}
