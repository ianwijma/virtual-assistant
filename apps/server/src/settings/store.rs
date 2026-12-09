//! The current value of each setting, kept in the `setting_values` table.

use heem_core::ports::PortError;
use heem_core::settings::SettingOwner;
use heem_protocol::ids::{DeviceId, PersonId, Version};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use crate::db::Database;

/// The scope and owner columns of an owner.
pub(crate) fn owner_columns(owner: &SettingOwner) -> (&'static str, String) {
    match owner {
        SettingOwner::Household => ("household", String::new()),
        SettingOwner::Person(person) => ("person", person.0.clone()),
        SettingOwner::Device(device) => ("device", device.0.clone()),
    }
}

/// The owner the scope and owner columns stand for.
pub(crate) fn owner_from_columns(scope: &str, owner_key: &str) -> Option<SettingOwner> {
    match scope {
        "household" => Some(SettingOwner::Household),
        "person" => Some(SettingOwner::Person(PersonId(owner_key.to_string()))),
        "device" => Some(SettingOwner::Device(DeviceId(owner_key.to_string()))),
        _ => None,
    }
}

/// The `setting_values` table.
pub struct SqliteSettingStore {
    db: Database,
}

impl SqliteSettingStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// The value of a setting and the version it was stored at.
    pub fn value(
        &self,
        owner: &SettingOwner,
        setting_key: &str,
    ) -> Result<Option<(Value, Version)>, PortError> {
        match self.stored_text(owner, setting_key)? {
            None => Ok(None),
            Some((text, version)) => {
                let value = serde_json::from_str(&text)
                    .map_err(|error| PortError::other(format!("bad setting value: {error}")))?;
                Ok(Some((value, Version(version as u64))))
            }
        }
    }

    /// Like [`Self::value`], but a stored text that is not valid JSON counts as
    /// no value. Only a database error is returned.
    pub fn readable_value(
        &self,
        owner: &SettingOwner,
        setting_key: &str,
    ) -> Result<Option<(Value, Version)>, PortError> {
        Ok(self
            .stored_text(owner, setting_key)?
            .and_then(|(text, version)| {
                serde_json::from_str(&text)
                    .ok()
                    .map(|value| (value, Version(version as u64)))
            }))
    }

    /// The stored JSON text of a setting and its version.
    fn stored_text(
        &self,
        owner: &SettingOwner,
        setting_key: &str,
    ) -> Result<Option<(String, i64)>, PortError> {
        let (scope, owner_key) = owner_columns(owner);
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT value_json, version FROM setting_values \
                     WHERE setting_scope = ?1 AND owner_key = ?2 AND setting_key = ?3",
                    params![scope, owner_key, setting_key],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
        })
    }

    /// Store the value of a setting at a version.
    pub fn put(
        &self,
        owner: &SettingOwner,
        setting_key: &str,
        value: &Value,
        version: Version,
    ) -> Result<(), PortError> {
        let (scope, owner_key) = owner_columns(owner);
        let text = value.to_string();
        self.db.with(|connection| {
            connection
                .execute(
                    "INSERT INTO setting_values \
                     (setting_scope, owner_key, setting_key, value_json, version) \
                     VALUES (?1, ?2, ?3, ?4, ?5) \
                     ON CONFLICT (setting_scope, owner_key, setting_key) \
                     DO UPDATE SET value_json = excluded.value_json, version = excluded.version",
                    params![scope, owner_key, setting_key, text, version.0 as i64],
                )
                .map(|_| ())
        })
    }
}
