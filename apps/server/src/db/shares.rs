//! Who may read which records of a person's log. The events stay in the owner's log.

use heem_core::ports::PortError;
use heem_protocol::ids::PersonId;
use rusqlite::{Connection, params};

use super::Database;

impl Database {
    /// The owner shares one record of their log with another person. Sharing twice changes nothing.
    pub fn share(
        &self,
        owner: &PersonId,
        record_key: &str,
        with: &PersonId,
    ) -> Result<(), PortError> {
        self.with(|c| {
            c.execute(
                "INSERT OR IGNORE INTO shares (owner, record_key, shared_with) VALUES (?1, ?2, ?3)",
                params![owner.0, record_key, with.0],
            )
            .map(|_| ())
        })
    }

    /// The owner stops sharing one record with a person.
    pub fn end_share(
        &self,
        owner: &PersonId,
        record_key: &str,
        with: &PersonId,
    ) -> Result<(), PortError> {
        self.with(|c| {
            c.execute(
                "DELETE FROM shares WHERE owner = ?1 AND record_key = ?2 AND shared_with = ?3",
                params![owner.0, record_key, with.0],
            )
            .map(|_| ())
        })
    }
}

/// The owners who share at least one record with this person.
pub(super) fn owners_sharing_with(
    c: &Connection,
    person: &PersonId,
) -> rusqlite::Result<Vec<PersonId>> {
    let mut statement =
        c.prepare("SELECT DISTINCT owner FROM shares WHERE shared_with = ?1 ORDER BY owner")?;
    statement
        .query_map(params![person.0], |row| {
            row.get::<_, String>(0).map(PersonId)
        })?
        .collect()
}
