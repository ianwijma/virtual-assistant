//! The household's name.

use heem_core::ports::PortError;
use rusqlite::{OptionalExtension, params};

use super::Identity;

/// The name of a household that has not been named.
pub const DEFAULT_HOUSEHOLD_NAME: &str = "Heem";

impl Identity {
    /// The household's name, or "Heem" until it is named.
    pub fn household_name(&self) -> Result<String, PortError> {
        let name = self.db.with(|c| {
            c.query_row("SELECT household_name FROM household", [], |row| row.get(0))
                .optional()
        })?;
        Ok(name.unwrap_or_else(|| DEFAULT_HOUSEHOLD_NAME.to_string()))
    }

    /// Name the household.
    pub fn set_household_name(&self, name: &str) -> Result<(), PortError> {
        self.db
            .with(|c| {
                c.execute(
                    "INSERT INTO household (household_id, household_name) VALUES (1, ?1)
                     ON CONFLICT (household_id) DO UPDATE SET household_name = excluded.household_name",
                    params![name],
                )
            })
            .map(|_| ())
    }
}
