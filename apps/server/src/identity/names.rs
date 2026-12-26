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
            "SELECT person_name FROM people WHERE person_id = ?1",
            [&person.0],
            |row| row.get(0),
        )
        .optional()
        .map(Option::flatten)
    })
}

/// The most characters a name has.
pub const LONGEST_NAME: usize = 80;

/// Whether a name can be set: not too long, and on one line without control
/// characters. The spaces around it do not count.
pub fn name_fits(name: &str) -> bool {
    let name = name.trim();
    name.chars().count() <= LONGEST_NAME && !name.chars().any(char::is_control)
}

impl Identity {
    /// The name of a person, when one is set.
    pub fn person_name(&self, id: &PersonId) -> Result<Option<String>, PortError> {
        person_name_in(&self.db, id)
    }

    /// Set the name of a person, trimmed. A blank name clears it.
    pub fn set_person_name(&self, id: &PersonId, name: &str) -> Result<PersonChange, PortError> {
        let name = name.trim().to_owned();
        let name = (!name.is_empty()).then_some(name);
        self.change_person(id, false, |tx| {
            tx.execute(
                "UPDATE people SET person_name = ?1 WHERE person_id = ?2",
                params![name, id.0],
            )
        })
    }
}
