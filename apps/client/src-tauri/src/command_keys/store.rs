//! The shortcuts of the commands, kept in the device store
//! (`command_shortcuts`).

use std::collections::BTreeMap;

use heem_core::ports::PortError;
use rusqlite::params;

use super::KeyCommand;
use crate::storage::{DeviceStore, port_error};

/// The key of every command: the one the person chose, or the one it starts
/// with. None when it has no key.
pub type KeyOfCommand = BTreeMap<KeyCommand, Option<String>>;

/// The keys the commands start with.
pub fn first_keys() -> KeyOfCommand {
    KeyCommand::ALL
        .into_iter()
        .map(|command| (command, command.first_key().map(str::to_owned)))
        .collect()
}

pub fn read_keys(store: &DeviceStore) -> Result<KeyOfCommand, PortError> {
    let connection = store.lock()?;
    let mut statement = connection
        .prepare("SELECT command_name, key_combination FROM command_shortcuts")
        .map_err(port_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)?;
    let mut keys = first_keys();
    for (command_name, key) in rows {
        // A command this build does not know is left alone.
        if let Some(command) = KeyCommand::named(&command_name) {
            keys.insert(command, key);
        }
    }
    Ok(keys)
}

/// Keep the keys that changed, in one transaction, so that two commands can
/// also swap theirs.
pub fn write_changed_keys(
    store: &DeviceStore,
    changed: &KeyOfCommand,
    now_ms: i64,
) -> Result<(), PortError> {
    let mut connection = store.lock()?;
    let transaction = connection.transaction().map_err(port_error)?;
    for command in changed.keys() {
        transaction
            .execute(
                "DELETE FROM command_shortcuts WHERE command_name = ?1",
                params![command.name()],
            )
            .map_err(port_error)?;
    }
    for (command, key) in changed {
        transaction
            .execute(
                "INSERT INTO command_shortcuts (command_name, key_combination, chosen_at) \
                 VALUES (?1, ?2, ?3)",
                params![command.name(), key, now_ms],
            )
            .map_err(port_error)?;
    }
    transaction.commit().map_err(port_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_removed_and_swapped_keys_are_kept() {
        let directory = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(directory.path().join("device.sqlite")).unwrap();
        let (launcher, mute) = (KeyCommand::OpenLauncher, KeyCommand::ToggleMute);
        let change = |changes: &[(KeyCommand, Option<&str>)]| {
            let changed = changes
                .iter()
                .map(|(command, key)| (*command, key.map(str::to_owned)))
                .collect();
            write_changed_keys(&store, &changed, 100).unwrap();
            let keys = read_keys(&store).unwrap();
            (keys[&launcher].clone(), keys[&mute].clone())
        };
        let key = |text: &str| Some(text.to_owned());

        assert_eq!(change(&[]), (key("Control+Space"), None));
        assert_eq!(
            change(&[(mute, Some("Control+Alt+KeyM"))]),
            (key("Control+Space"), key("Control+Alt+KeyM"))
        );
        assert_eq!(
            change(&[
                (launcher, Some("Control+Alt+KeyM")),
                (mute, Some("Control+Space"))
            ]),
            (key("Control+Alt+KeyM"), key("Control+Space"))
        );
        // Removed is not the same as never chosen.
        assert_eq!(change(&[(launcher, None), (mute, None)]), (None, None));
    }
}
