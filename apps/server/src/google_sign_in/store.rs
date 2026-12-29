//! The id of the household's app at Google, and the accounts people linked.

use heem_core::ports::PortError;
use heem_protocol::google_sign_in::GoogleAccount;
use heem_protocol::ids::{PersonId, Timestamp};
use rusqlite::{OptionalExtension, params};

use crate::db::Database;

pub(super) struct GoogleStore {
    db: Database,
}

impl GoogleStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn client_id(&self) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row("SELECT client_id FROM google_sign_in_settings", [], |row| {
                    row.get(0)
                })
                .optional()
        })
    }

    pub fn set_client_id(&self, client_id: Option<&str>) -> Result<(), PortError> {
        self.db.with(|connection| {
            match client_id {
                Some(client_id) => connection.execute(
                    "INSERT OR REPLACE INTO google_sign_in_settings (settings_row, client_id) \
                     VALUES (1, ?1)",
                    [client_id],
                )?,
                None => connection.execute("DELETE FROM google_sign_in_settings", [])?,
            };
            Ok(())
        })
    }

    /// Who linked this account.
    pub fn person_of(&self, google_account_id: &str) -> Result<Option<PersonId>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT person_id FROM person_google_accounts WHERE google_account_id = ?1",
                    [google_account_id],
                    |row| Ok(PersonId(row.get(0)?)),
                )
                .optional()
        })
    }

    pub fn accounts_of(&self, person: &PersonId) -> Result<Vec<GoogleAccount>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT google_account_id, account_email, linked_at FROM person_google_accounts \
                 WHERE person_id = ?1 ORDER BY linked_at, google_account_id",
            )?;
            statement
                .query_map([&person.0], |row| {
                    Ok(GoogleAccount {
                        google_account_id: row.get(0)?,
                        account_email: row.get(1)?,
                        linked_at: Timestamp(row.get(2)?),
                    })
                })?
                .collect()
        })
    }

    /// Link an account to a person. False when somebody has it already, also the person
    /// themselves.
    pub fn link(&self, person: &PersonId, account: &GoogleAccount) -> Result<bool, PortError> {
        let added = self.db.with(|connection| {
            connection.execute(
                "INSERT OR IGNORE INTO person_google_accounts \
                 (google_account_id, person_id, account_email, linked_at) \
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    account.google_account_id,
                    person.0,
                    account.account_email,
                    account.linked_at.0
                ],
            )
        })?;
        Ok(added > 0)
    }

    pub fn unlink(&self, person: &PersonId, google_account_id: &str) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "DELETE FROM person_google_accounts \
                 WHERE google_account_id = ?1 AND person_id = ?2",
                [google_account_id, &person.0],
            )?;
            Ok(())
        })
    }
}
