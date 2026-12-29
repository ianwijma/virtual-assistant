//! Whether this desktop may be offered a release candidate
//! (`release_candidate_choices`).

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::{OptionalExtension, params};

use super::{DeviceStore, port_error};

impl DeviceStore {
    /// What the person chose; `None` while the switch was never moved.
    pub fn release_candidate_choice(&self) -> Result<Option<bool>, PortError> {
        self.lock()?
            .query_row(
                "SELECT release_candidates_allowed FROM release_candidate_choices \
                 WHERE only_row = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)
    }

    pub fn choose_release_candidates(
        &self,
        release_candidates_allowed: bool,
        chosen_at: Timestamp,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT INTO release_candidate_choices \
                 (only_row, release_candidates_allowed, chosen_at) VALUES (1, ?1, ?2) \
                 ON CONFLICT (only_row) DO UPDATE SET \
                 release_candidates_allowed = excluded.release_candidates_allowed, \
                 chosen_at = excluded.chosen_at",
                params![release_candidates_allowed, chosen_at.0],
            )
            .map_err(port_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_has_no_choice_until_it_is_moved() {
        let directory = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(directory.path().join("device.sqlite")).unwrap();
        assert_eq!(store.release_candidate_choice().unwrap(), None);
        for allowed in [true, false] {
            store
                .choose_release_candidates(allowed, Timestamp(5))
                .unwrap();
            assert_eq!(store.release_candidate_choice().unwrap(), Some(allowed));
        }
    }
}
