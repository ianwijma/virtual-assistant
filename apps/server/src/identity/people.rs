//! People and their roles.

use heem_core::ports::PortError;
use heem_protocol::ids::PersonId;
use heem_protocol::people::Role;
use rusqlite::{OptionalExtension, Row, params};

use super::Identity;
use super::secrets::new_id;
use crate::db::shares::{pause_shares_in, resume_shares_in};

/// A person of the household.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// The person's id.
    pub id: PersonId,
    /// The email address, in lowercase.
    pub email: String,
    /// What the person may do.
    pub role: Role,
    /// Whether the person was removed.
    pub removed: bool,
}

/// The result of changing a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PersonChange {
    /// The person as they are now.
    Changed(Person),
    /// There is no such person.
    NotFound,
    /// The change would leave the household without an admin.
    LastAdmin,
}

const COLUMNS: &str = "person_id, email, role, removed_at";

fn role_text(role: Role) -> &'static str {
    match role {
        Role::Admin => "admin",
        Role::Member => "member",
    }
}

fn person_from_row(row: &Row<'_>) -> rusqlite::Result<Person> {
    let role: String = row.get(2)?;
    Ok(Person {
        id: PersonId(row.get(0)?),
        email: row.get(1)?,
        role: if role == "admin" {
            Role::Admin
        } else {
            Role::Member
        },
        removed: row.get::<_, Option<i64>>(3)?.is_some(),
    })
}

/// An email address as it is stored and compared: trimmed and lowercase.
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

impl Identity {
    /// Whether the household has an admin who is not removed.
    pub fn has_admin(&self) -> Result<bool, PortError> {
        self.db.with(|c| {
            c.query_row(
                "SELECT EXISTS (SELECT 1 FROM people WHERE role = 'admin' AND removed_at IS NULL)",
                [],
                |row| row.get(0),
            )
        })
    }

    /// Make the first admin. Gives `None` when the household already has an admin.
    pub fn create_first_admin(&self, email: &str) -> Result<Option<Person>, PortError> {
        let email = normalize_email(email);
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            let admin_exists: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM people WHERE role = 'admin' AND removed_at IS NULL)",
                [],
                |row| row.get(0),
            )?;
            if admin_exists {
                return Ok(None);
            }
            let id = new_id();
            tx.execute(
                "INSERT INTO people (person_id, email, role, invited_at) VALUES (?1, ?2, 'admin', ?3)
                 ON CONFLICT (email) DO UPDATE SET role = 'admin', removed_at = NULL",
                params![id, email, now],
            )?;
            let person = tx.query_row(
                &format!("SELECT {COLUMNS} FROM people WHERE email = ?1"),
                [&email],
                person_from_row,
            )?;
            tx.commit()?;
            Ok(Some(person))
        })
    }

    /// Invite a person. An address that is already known keeps its person and role.
    pub fn invite_person(&self, email: &str, role: Role) -> Result<Person, PortError> {
        let email = normalize_email(email);
        let now = self.clock.now().0;
        self.db.with(|c| {
            c.execute(
                "INSERT INTO people (person_id, email, role, invited_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (email) DO NOTHING",
                params![new_id(), email, role_text(role), now],
            )?;
            c.query_row(
                &format!("SELECT {COLUMNS} FROM people WHERE email = ?1"),
                [&email],
                person_from_row,
            )
        })
    }

    /// The person with this email address, removed or not.
    pub fn person_by_email(&self, email: &str) -> Result<Option<Person>, PortError> {
        let email = normalize_email(email);
        self.db.with(|c| {
            c.query_row(
                &format!("SELECT {COLUMNS} FROM people WHERE email = ?1"),
                [&email],
                person_from_row,
            )
            .optional()
        })
    }

    /// The people who are not removed, oldest first.
    pub fn list_people(&self) -> Result<Vec<Person>, PortError> {
        self.db.with(|c| {
            let mut statement = c.prepare(&format!(
                "SELECT {COLUMNS} FROM people WHERE removed_at IS NULL ORDER BY invited_at, rowid"
            ))?;
            statement
                .query_map([], person_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// The people who were removed, oldest first.
    pub fn list_removed_people(&self) -> Result<Vec<Person>, PortError> {
        self.db.with(|c| {
            let mut statement = c.prepare(&format!(
                "SELECT {COLUMNS} FROM people WHERE removed_at IS NOT NULL ORDER BY invited_at, rowid"
            ))?;
            statement
                .query_map([], person_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// Give a person a role. The last admin who is not removed cannot be made a member.
    pub fn set_person_role(&self, id: &PersonId, role: Role) -> Result<PersonChange, PortError> {
        self.change_person(id, role != Role::Admin, |tx| {
            tx.execute(
                "UPDATE people SET role = ?2 WHERE person_id = ?1",
                params![id.0, role_text(role)],
            )
        })
    }

    /// Mark a person as removed. Their devices stay as they are, so a restore
    /// brings them back. What they shared goes out of the others' sight until then. The
    /// last admin who is not removed cannot be removed.
    pub fn remove_person(&self, id: &PersonId) -> Result<PersonChange, PortError> {
        let now = self.clock.now();
        self.change_person(id, true, |tx| {
            let removed = tx.execute(
                "UPDATE people SET removed_at = ?2 WHERE person_id = ?1 AND removed_at IS NULL",
                params![id.0, now.0],
            )?;
            if removed > 0 {
                pause_shares_in(tx, id, now)?;
            }
            Ok(removed)
        })
    }

    /// Bring a removed person back, with what they shared.
    pub fn restore_person(&self, id: &PersonId) -> Result<PersonChange, PortError> {
        let now = self.clock.now();
        self.change_person(id, false, |tx| {
            let restored = tx.execute(
                "UPDATE people SET removed_at = NULL
                 WHERE person_id = ?1 AND removed_at IS NOT NULL",
                [&id.0],
            )?;
            if restored > 0 {
                resume_shares_in(tx, id, now)?;
            }
            Ok(restored)
        })
    }

    /// Apply a change to a person in one transaction. `takes_admin_away` says the
    /// change would leave the person without admin rights.
    pub(super) fn change_person(
        &self,
        id: &PersonId,
        takes_admin_away: bool,
        apply: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<usize>,
    ) -> Result<PersonChange, PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            let Some(person) = tx
                .query_row(
                    &format!("SELECT {COLUMNS} FROM people WHERE person_id = ?1"),
                    [&id.0],
                    person_from_row,
                )
                .optional()?
            else {
                return Ok(PersonChange::NotFound);
            };
            if takes_admin_away && person.role == Role::Admin && !person.removed {
                let admins: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM people WHERE role = 'admin' AND removed_at IS NULL",
                    [],
                    |row| row.get(0),
                )?;
                if admins <= 1 {
                    return Ok(PersonChange::LastAdmin);
                }
            }
            apply(&tx)?;
            let person = tx.query_row(
                &format!("SELECT {COLUMNS} FROM people WHERE person_id = ?1"),
                [&id.0],
                person_from_row,
            )?;
            tx.commit()?;
            Ok(PersonChange::Changed(person))
        })
    }

    /// The person with this id, removed or not.
    pub fn person_by_id(&self, id: &PersonId) -> Result<Option<Person>, PortError> {
        self.db.with(|c| {
            c.query_row(
                &format!("SELECT {COLUMNS} FROM people WHERE person_id = ?1"),
                [&id.0],
                person_from_row,
            )
            .optional()
        })
    }
}
