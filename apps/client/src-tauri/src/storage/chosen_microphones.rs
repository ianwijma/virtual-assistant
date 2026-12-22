//! The microphone this desktop records from (`chosen_microphones`).

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::{OptionalExtension, params};

use super::{DeviceStore, port_error};

/// The chosen microphone: the sound library's id of the input, and its name as
/// it was listed when it was chosen.
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredMicrophone {
    pub microphone_device_id: String,
    pub microphone_name: String,
}

// No command uses these yet: the microphone setting comes in the next change.
#[allow(dead_code)]
impl DeviceStore {
    /// Choose a microphone by its device id. An empty id clears the choice,
    /// which means the system default.
    pub fn choose_microphone(
        &self,
        microphone_device_id: &str,
        microphone_name: &str,
        chosen_at: Timestamp,
    ) -> Result<(), PortError> {
        let connection = self.lock()?;
        if microphone_device_id.is_empty() {
            connection
                .execute("DELETE FROM chosen_microphones", [])
                .map_err(port_error)?;
        } else {
            connection
                .execute(
                    "INSERT INTO chosen_microphones \
                     (chosen_microphone_slot, microphone_device_id, microphone_name, chosen_at) \
                     VALUES (1, ?1, ?2, ?3) \
                     ON CONFLICT(chosen_microphone_slot) DO UPDATE SET \
                     microphone_device_id = excluded.microphone_device_id, \
                     microphone_name = excluded.microphone_name, \
                     chosen_at = excluded.chosen_at",
                    params![microphone_device_id, microphone_name, chosen_at.0],
                )
                .map_err(port_error)?;
        }
        Ok(())
    }

    /// The chosen microphone; `None` means the system default.
    pub fn chosen_microphone(&self) -> Result<Option<StoredMicrophone>, PortError> {
        self.lock()?
            .query_row(
                "SELECT microphone_device_id, microphone_name FROM chosen_microphones \
                 WHERE chosen_microphone_slot = 1",
                [],
                |row| {
                    Ok(StoredMicrophone {
                        microphone_device_id: row.get(0)?,
                        microphone_name: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(port_error)
    }
}
