//! People and their roles.

use heem_core::ports::PortError;
use heem_protocol::ids::PersonId;
use heem_protocol::people::Role;
use rusqlite::{OptionalExtension, Row, params};

use super::Identity;
use super::secrets::new_id;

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
