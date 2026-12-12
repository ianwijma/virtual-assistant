//! The listening setting, kept in the device store so it survives a restart.

use heem_core::ports::PortError;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::storage::{DeviceStore, port_error};

/// What the person chose for the desktop's microphone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningSetting {
    /// Whether the desktop listens always, while the computer is unlocked.
    pub always_listening_on: bool,
    /// The global shortcut that holds the microphone open while pressed. None
    /// when no key is set.
    pub push_to_talk_key: Option<String>,
}

/// The setting as the store keeps it.
pub fn read_listening_setting(store: &DeviceStore) -> Result<ListeningSetting, PortError> {
    let connection = store.lock()?;
    let always_listening_on = connection
        .query_row(
            "SELECT always_listening_on FROM listening_setting WHERE id = 1",
            [],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(port_error)?
        .is_some_and(|value| value == 1);
    let push_to_talk_key = connection
        .query_row(
            "SELECT key_combination FROM push_to_talk_shortcuts \
             ORDER BY chosen_at, key_combination LIMIT 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(port_error)?;
    Ok(ListeningSetting {
        always_listening_on,
        push_to_talk_key,
    })
}

/// Keep whether the desktop listens always.
pub fn write_always_listening(store: &DeviceStore, on: bool, now_ms: i64) -> Result<(), PortError> {
    store
        .lock()?
        .execute(
            "INSERT OR REPLACE INTO listening_setting (id, always_listening_on, changed_at) \
             VALUES (1, ?1, ?2)",
            params![i64::from(on), now_ms],
        )
        .map(|_| ())
        .map_err(port_error)
}

/// Keep the push-to-talk key, replacing the one before. None clears it.
pub fn write_push_to_talk_key(
    store: &DeviceStore,
    key: Option<&str>,
    now_ms: i64,
) -> Result<(), PortError> {
    let mut connection = store.lock()?;
    let transaction = connection.transaction().map_err(port_error)?;
    transaction
        .execute("DELETE FROM push_to_talk_shortcuts", [])
        .map_err(port_error)?;
    if let Some(key) = key {
        transaction
            .execute(
                "INSERT INTO push_to_talk_shortcuts (key_combination, chosen_at) VALUES (?1, ?2)",
                params![key, now_ms],
            )
            .map_err(port_error)?;
    }
    transaction.commit().map_err(port_error)
}
