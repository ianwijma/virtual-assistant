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
    /// The global shortcuts that hold the microphone open while pressed, in
    /// the order they were chosen. Empty when no key is set.
    pub push_to_talk_keys: Vec<String>,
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
    let mut statement = connection
        .prepare(
            "SELECT key_combination FROM push_to_talk_shortcuts \
             ORDER BY chosen_at, key_combination",
        )
        .map_err(port_error)?;
    let push_to_talk_keys = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)?;
    Ok(ListeningSetting {
        always_listening_on,
        push_to_talk_keys,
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

/// Keep the push-to-talk keys, replacing the list before, in one transaction.
/// A key that stays keeps the time it was chosen; a new key gets `now_ms`
/// plus its place in the list, so the list comes back in the order it was
/// given.
pub fn write_push_to_talk_keys(
    store: &DeviceStore,
    keys: &[String],
    now_ms: i64,
) -> Result<(), PortError> {
    let mut connection = store.lock()?;
    let transaction = connection.transaction().map_err(port_error)?;
    let mut kept = Vec::new();
    {
        let mut statement = transaction
            .prepare("SELECT key_combination, chosen_at FROM push_to_talk_shortcuts")
            .map_err(port_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(port_error)?;
        for row in rows {
            let (key, chosen_at) = row.map_err(port_error)?;
            if keys.contains(&key) {
                kept.push((key, chosen_at));
            }
        }
    }
    transaction
        .execute("DELETE FROM push_to_talk_shortcuts", [])
        .map_err(port_error)?;
    for (place, key) in keys.iter().enumerate() {
        let chosen_at = kept
            .iter()
            .find(|(kept_key, _)| kept_key == key)
            .map_or(now_ms + place as i64, |(_, chosen_at)| *chosen_at);
        transaction
            .execute(
                "INSERT OR IGNORE INTO push_to_talk_shortcuts (key_combination, chosen_at) \
                 VALUES (?1, ?2)",
                params![key, chosen_at],
            )
            .map_err(port_error)?;
    }
    transaction.commit().map_err(port_error)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn keys(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
    }

    fn store() -> Arc<DeviceStore> {
        let directory = tempfile::tempdir().unwrap();
        let (_core, store) =
            crate::relay_core_with(directory.path(), crate::VoiceTaps::default()).unwrap();
        store
    }

    #[test]
    fn several_keys_round_trip_and_a_replace_keeps_the_order() {
        let store = store();
        assert!(
            read_listening_setting(&store)
                .unwrap()
                .push_to_talk_keys
                .is_empty()
        );

        write_push_to_talk_keys(&store, &keys(&["Control+B", "Control+A"]), 100).unwrap();
        assert_eq!(
            read_listening_setting(&store).unwrap().push_to_talk_keys,
            keys(&["Control+B", "Control+A"])
        );

        // One key stays and keeps its time, one goes, one is new.
        write_push_to_talk_keys(&store, &keys(&["Control+C", "Control+A"]), 900).unwrap();
        assert_eq!(
            read_listening_setting(&store).unwrap().push_to_talk_keys,
            keys(&["Control+A", "Control+C"])
        );

        write_push_to_talk_keys(&store, &[], 1000).unwrap();
        assert!(
            read_listening_setting(&store)
                .unwrap()
                .push_to_talk_keys
                .is_empty()
        );
    }
}
