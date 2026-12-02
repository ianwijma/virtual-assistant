//! How far each device has read in each log, as the server remembers it.

use std::collections::HashMap;
use std::sync::Mutex;

use heem_protocol::ids::{DeviceId, LogId, Seq};

use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// One position per device per log. The server's database fills it in.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Positions: SendOutsideWasm + SyncOutsideWasm {
    /// The last position the device said it stored. `Seq(0)` when it never did.
    async fn read_to(&self, device: &DeviceId, log: &LogId) -> Result<Seq, PortError>;
    /// Remember that the device stored the log up to `seq`. A position never moves back.
    async fn set_read_to(&self, device: &DeviceId, log: &LogId, seq: Seq) -> Result<(), PortError>;
}

/// [`Positions`] kept in memory, for tests and fakes.
#[derive(Default)]
pub struct MemoryPositions {
    positions: Mutex<HashMap<(DeviceId, LogId), Seq>>,
}

impl MemoryPositions {
    /// An empty set of positions.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Positions for MemoryPositions {
    async fn read_to(&self, device: &DeviceId, log: &LogId) -> Result<Seq, PortError> {
        let positions = self.positions.lock().unwrap();
        Ok(positions
            .get(&(device.clone(), log.clone()))
            .copied()
            .unwrap_or(Seq(0)))
    }

    async fn set_read_to(&self, device: &DeviceId, log: &LogId, seq: Seq) -> Result<(), PortError> {
        let mut positions = self.positions.lock().unwrap();
        let entry = positions
            .entry((device.clone(), log.clone()))
            .or_insert(Seq(0));
        *entry = (*entry).max(seq);
        Ok(())
    }
}
