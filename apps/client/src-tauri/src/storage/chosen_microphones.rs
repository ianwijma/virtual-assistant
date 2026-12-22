//! The microphone this desktop records from (`chosen_microphones`).

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::{OptionalExtension, params};

use super::{DeviceStore, port_error};

// No command uses these yet: the microphone setting comes in the next change.
#[allow(dead_code)]
impl DeviceStore {
    /// Choose a microphone by name. An empty name clears the choice, which
    /// means the system default.
    pub fn choose_microphone(
        &self,
        microphone_name: &str,
        chosen_at: Timestamp,
    ) -> Result<(), PortError> {
        let connection = self.lock()?;
        if microphone_name.is_empty() {
            connection
                .execute("DELETE FROM chosen_microphones", [])
                .map_err(port_error)?;
        } else {
            connection
                .execute(
                    "INSERT INTO chosen_microphones \
                     (chosen_microphone_slot, microphone_name, chosen_at) VALUES (1, ?1, ?2) \
                     ON CONFLICT(chosen_microphone_slot) DO UPDATE SET \
                     microphone_name = excluded.microphone_name, \
                     chosen_at = excluded.chosen_at",
                    params![microphone_name, chosen_at.0],
                )
                .map_err(port_error)?;
        }
        Ok(())
    }

    /// The chosen microphone's name; `None` means the system default.
    pub fn chosen_microphone(&self) -> Result<Option<String>, PortError> {
        self.lock()?
            .query_row(
                "SELECT microphone_name FROM chosen_microphones WHERE chosen_microphone_slot = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)
    }
}
