//! When the saved copy was last up to date, in `saved_copy_freshness`.

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::{OptionalExtension, params};

use super::{DeviceStore, port_error};

impl DeviceStore {
    /// Keep `at` as the time of the saved copy. A device with no kept sign-in
    /// has no saved copy, so nothing is written then.
    pub fn keep_up_to_date_at(&self, at: Timestamp) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT OR REPLACE INTO saved_copy_freshness (id, up_to_date_at_ms) \
                 SELECT 1, ?1 FROM kept_sign_in WHERE id = 1",
                params![at.0],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// The kept time of the saved copy.
    pub fn up_to_date_at(&self) -> Result<Option<Timestamp>, PortError> {
        self.lock()?
            .query_row(
                "SELECT up_to_date_at_ms FROM saved_copy_freshness WHERE id = 1",
                [],
                |row| row.get(0).map(Timestamp),
            )
            .optional()
            .map_err(port_error)
    }
}
