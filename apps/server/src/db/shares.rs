//! Who may read which things of a person's log. The events stay in the owner's log.

use heem_core::ports::PortError;
use heem_protocol::ids::PersonId;
use rusqlite::{Connection, params};

use super::Database;

impl Database {
    /// The owner shares one thing of their log with another person. Sharing twice changes nothing.
    pub fn share(&self, owner: &PersonId, thing: &str, with: &PersonId) -> Result<(), PortError> {
        self.with(|c| {
            c.execute(
                "INSERT OR IGNORE INTO shares (owner, thing, shared_with) VALUES (?1, ?2, ?3)",
                params![owner.0, thing, with.0],
            )
            .map(|_| ())
        })
    }

    /// The owner stops sharing one thing with a person.
    pub fn end_share(
        &self,
        owner: &PersonId,
        thing: &str,
        with: &PersonId,
    ) -> Result<(), PortError> {
        self.with(|c| {
            c.execute(
                "DELETE FROM shares WHERE owner = ?1 AND thing = ?2 AND shared_with = ?3",
                params![owner.0, thing, with.0],
            )
            .map(|_| ())
        })
    }
}

/// The owners who share at least one thing with this person.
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
