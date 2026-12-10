//! The device's own id, kept so it survives a restart.

use heem_core::ports::PortError;
use heem_protocol::ids::DeviceId;
use rusqlite::{OptionalExtension, params};

use super::{DeviceStore, port_error};

impl DeviceStore {
    /// Keep the id the server gave this device, replacing an earlier one.
    pub fn keep_signed_in_device(
        &self,
        device: &DeviceId,
        signed_in_at_ms: i64,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT OR REPLACE INTO signed_in_device (id, device_id, signed_in_at) \
                 VALUES (1, ?1, ?2)",
                params![device.0, signed_in_at_ms],
            )
            .map(|_| ())
            .map_err(port_error)
    }

    /// The kept id of this device, when it has signed in.
    pub fn signed_in_device(&self) -> Result<Option<DeviceId>, PortError> {
        self.lock()?
            .query_row(
                "SELECT device_id FROM signed_in_device WHERE id = 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map(|device| device.map(DeviceId))
            .map_err(port_error)
    }
}
