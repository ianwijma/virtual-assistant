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
        let (scope, owner_key) = owner_columns(owner);
        let row: Option<(String, i64)> = self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT value_json, version FROM setting_values \
                     WHERE setting_scope = ?1 AND owner_key = ?2 AND setting_key = ?3",
                    params![scope, owner_key, setting_key],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
        })?;
        match row {
            None => Ok(None),
            Some((text, version)) => {
                let value = serde_json::from_str(&text)
                    .map_err(|error| PortError::other(format!("bad setting value: {error}")))?;
                Ok(Some((value, Version(version as u64))))
            }
        }
    }

    /// Every value stored for an owner, as key and value, sorted by key.
    pub fn values_of(&self, owner: &SettingOwner) -> Result<Vec<(String, Value)>, PortError> {
        let (scope, owner_key) = owner_columns(owner);
        let rows: Vec<(String, String)> = self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT setting_key, value_json FROM setting_values \
                 WHERE setting_scope = ?1 AND owner_key = ?2 ORDER BY setting_key",
            )?;
            let rows = statement.query_map(params![scope, owner_key], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
            rows.collect()
        })?;
        rows.into_iter()
            .map(|(key, text)| {
                let value = serde_json::from_str(&text)
                    .map_err(|error| PortError::other(format!("bad setting value: {error}")))?;
                Ok((key, value))
            })
            .collect()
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
