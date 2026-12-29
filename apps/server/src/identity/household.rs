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

    /// Whether the set-up has fixed the household's address.
    pub fn household_address_fixed(&self) -> Result<bool, PortError> {
        let fixed = self.db.with(|c| {
            c.query_row(
                "SELECT household_address_fixed_at_ms IS NOT NULL FROM household",
                [],
                |row| row.get(0),
            )
            .optional()
        })?;
        Ok(fixed.unwrap_or(false))
    }

    /// Fix the household's address from now on. A household that was never
    /// named gets its row here, under the name it goes by already.
    pub fn fix_household_address(&self) -> Result<(), PortError> {
        let now = self.clock.now().0;
        self.db
            .with(|c| {
                c.execute(
                    "INSERT INTO household
                         (household_id, household_name, household_address_fixed_at_ms)
                     VALUES (1, ?1, ?2)
                     ON CONFLICT (household_id) DO UPDATE SET
                         household_address_fixed_at_ms = excluded.household_address_fixed_at_ms",
                    params![DEFAULT_HOUSEHOLD_NAME, now],
                )
            })
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;
    use crate::db::Database;

    #[test]
    fn naming_the_household_and_fixing_its_address_keep_each_other() {
        let clock = Arc::new(FakeClock::new(Timestamp(1000)));
        let identity = Identity::new(Database::open_in_memory().unwrap(), clock);
        assert!(!identity.household_address_fixed().unwrap());
        identity.fix_household_address().unwrap();
        assert_eq!(identity.household_name().unwrap(), "Heem");
        identity.set_household_name("Casa Test").unwrap();
        assert!(identity.household_address_fixed().unwrap());
        identity.fix_household_address().unwrap();
        assert_eq!(identity.household_name().unwrap(), "Casa Test");
    }
}
