//! The microphones that once gave sound on this desktop (`heard_microphones`).

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::params;

use super::{DeviceStore, port_error};

impl DeviceStore {
    /// The microphone that is chosen now, or the system default, gives sound.
    pub fn keep_heard_microphone(&self, heard_at: Timestamp) -> Result<(), PortError> {
        let microphone_device_id = self
            .chosen_microphone()?
            .map(|microphone| microphone.microphone_device_id)
            .unwrap_or_default();
        self.lock()?
            .execute(
                "INSERT INTO heard_microphones (microphone_device_id, first_heard_at) \
                 VALUES (?1, ?2) ON CONFLICT(microphone_device_id) DO NOTHING",
                params![microphone_device_id, heard_at.0],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// Whether any microphone ever gave sound here.
    pub fn heard_a_microphone(&self) -> Result<bool, PortError> {
        self.lock()?
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM heard_microphones)",
                [],
                |row| row.get(0),
            )
            .map_err(port_error)
    }
}
