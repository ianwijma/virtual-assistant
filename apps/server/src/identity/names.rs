//! The names of people.

use heem_core::ports::PortError;
use heem_protocol::ids::PersonId;
use rusqlite::{OptionalExtension, params};

use super::Identity;
use super::people::PersonChange;
use crate::db::Database;

/// The name of a person, when one is set.
pub fn person_name_in(database: &Database, person: &PersonId) -> Result<Option<String>, PortError> {
    database.with(|c| {
        c.query_row(
            "SELECT person_name FROM person_names WHERE person_id = ?1",
            [&person.0],
            |row| row.get(0),
        )
        .optional()
    })
}

impl Identity {
    /// The name of a person, when one is set.
    pub fn person_name(&self, id: &PersonId) -> Result<Option<String>, PortError> {
        person_name_in(&self.db, id)
    }

    /// Set the name of a person, trimmed. A blank name clears it.
    pub fn set_person_name(&self, id: &PersonId, name: &str) -> Result<PersonChange, PortError> {
        let name = name.trim().to_owned();
        let now = self.clock.now().0;
        self.change_person(id, false, |tx| {
            if name.is_empty() {
                tx.execute("DELETE FROM person_names WHERE person_id = ?1", [&id.0])
            } else {
                tx.execute(
                    "INSERT INTO person_names (person_id, person_name, named_at)
                     VALUES (?1, ?2, ?3)
                     ON CONFLICT (person_id) DO UPDATE
                     SET person_name = excluded.person_name, named_at = excluded.named_at",
                    params![id.0, name, now],
                )
            }
        })
    }
}
