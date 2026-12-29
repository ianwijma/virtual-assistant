//! The announcement of a household device that waits for an admin, in
//! `waiting_household_registration`.

use std::sync::atomic::Ordering;

use heem_core::ports::PortError;
use heem_protocol::device_copy::WaitingRegistration;
use rusqlite::{Connection, OptionalExtension, params};

use super::signed_in_device::{HOME_REMOVED_DEVICE, write_home_removed};
use super::{DeviceStore, port_error};

/// The device waits no more, on the caller's connection or transaction.
pub(super) fn forget_waiting_registration(connection: &Connection) -> Result<(), PortError> {
    connection
        .execute("DELETE FROM waiting_household_registration", [])
        .map(|_| ())
        .map_err(port_error)
}

impl DeviceStore {
    /// Keep the registration that waits, in place of an earlier one. An error on
    /// a device that is signed in: its approval came before this. One that home
    /// removed may wait again.
    pub async fn keep_waiting_registration(
        &self,
        registration: &WaitingRegistration,
    ) -> Result<(), PortError> {
        let written = self
            .lock()?
            .execute(
                &format!(
                    "INSERT OR REPLACE INTO waiting_household_registration \
                     (id, waiting_token, device_name, room_name) SELECT 1, ?1, ?2, ?3 \
                     WHERE ?4 OR NOT EXISTS (SELECT 1 FROM kept_sign_in) OR {HOME_REMOVED_DEVICE}"
                ),
                params![
                    registration.waiting_token,
                    registration.device_name,
                    registration.room_name,
                    self.home_removed_now.load(Ordering::SeqCst)
                ],
            )
            .map_err(port_error)?;
        if written == 0 {
            return Err(PortError::other("this device is signed in"));
        }
        self.saved().await
    }

    /// The registration that waits.
    pub fn waiting_registration(&self) -> Result<Option<WaitingRegistration>, PortError> {
        self.lock()?
            .query_row(
                "SELECT waiting_token, device_name, room_name \
                 FROM waiting_household_registration WHERE id = 1",
                [],
                |row| {
                    Ok(WaitingRegistration {
                        waiting_token: row.get(0)?,
                        device_name: row.get(1)?,
                        room_name: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(port_error)
    }

    /// The device waits no more. It is no error when it did not wait. On a device
    /// that home removed, done means that this mark is stored too.
    pub async fn forget_waiting_registration(&self) -> Result<(), PortError> {
        {
            let connection = self.lock()?;
            forget_waiting_registration(&connection)?;
            // A mark that was undone goes along with a write, and without a row
            // to delete there was none.
            if self.home_removed_now.load(Ordering::SeqCst) {
                write_home_removed(&connection).map_err(port_error)?;
            }
        }
        self.saved().await
    }
}
