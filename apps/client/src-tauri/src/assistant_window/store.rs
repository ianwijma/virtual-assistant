//! The settings of the assistant's window on this computer, kept in the device
//! store: a row for each size (`assistant_window_sizes`) and one row for the
//! window as a whole (`assistant_window_choices`). Without a row a choice is
//! what it starts as.

use heem_core::ports::PortError;
use rusqlite::{OptionalExtension, params};

use super::{AssistantWindowSettings, ClosingChoice, WindowSize};
use crate::storage::{DeviceStore, port_error};

pub fn read_settings(store: &DeviceStore) -> Result<AssistantWindowSettings, PortError> {
    let connection = store.lock()?;
    let mut settings = AssistantWindowSettings::default();
    let choices = connection
        .query_row(
            "SELECT closing_choice, words_in_bar FROM assistant_window_choices",
            [],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()
        .map_err(port_error)?;
    if let Some((closing, words_in_bar)) = choices {
        // A choice this build does not know is the default.
        settings.closing = ClosingChoice::named(&closing).unwrap_or_default();
        settings.words_in_bar = words_in_bar;
    }
    let mut statement = connection
        .prepare("SELECT size_name, stays_on_top FROM assistant_window_sizes")
        .map_err(port_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
        })
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)?;
    for (size_name, stays_on_top) in rows {
        if let Some(size) = WindowSize::named(&size_name) {
            *settings.on_top_mut(size) = stays_on_top;
        }
    }
    Ok(settings)
}

pub fn write_settings(
    store: &DeviceStore,
    settings: &AssistantWindowSettings,
) -> Result<(), PortError> {
    let mut connection = store.lock()?;
    let transaction = connection.transaction().map_err(port_error)?;
    transaction
        .execute(
            "INSERT INTO assistant_window_choices (only_row, closing_choice, words_in_bar) \
             VALUES (1, ?1, ?2) \
             ON CONFLICT (only_row) DO UPDATE SET \
             closing_choice = excluded.closing_choice, words_in_bar = excluded.words_in_bar",
            params![settings.closing.name(), settings.words_in_bar],
        )
        .map_err(port_error)?;
    for size in WindowSize::ALL {
        transaction
            .execute(
                "INSERT INTO assistant_window_sizes (size_name, stays_on_top) VALUES (?1, ?2) \
                 ON CONFLICT (size_name) DO UPDATE SET stays_on_top = excluded.stays_on_top",
                params![size.name(), settings.on_top(size)],
            )
            .map_err(port_error)?;
    }
    transaction.commit().map_err(port_error)
}

/// The size that was used last. Small at first.
pub fn read_last_size(store: &DeviceStore) -> Result<WindowSize, PortError> {
    let name = store
        .lock()?
        .query_row(
            "SELECT size_name FROM assistant_window_sizes \
             WHERE last_used_at IS NOT NULL ORDER BY last_used_at DESC LIMIT 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(port_error)?;
    Ok(name
        .and_then(|name| WindowSize::named(&name))
        .unwrap_or(WindowSize::Small))
}

pub fn write_last_size(
    store: &DeviceStore,
    size: WindowSize,
    now_ms: i64,
) -> Result<(), PortError> {
    let starts_on_top = AssistantWindowSettings::default().on_top(size);
    store
        .lock()?
        .execute(
            "INSERT INTO assistant_window_sizes (size_name, stays_on_top, last_used_at) \
             VALUES (?1, ?2, ?3) \
             ON CONFLICT (size_name) DO UPDATE SET last_used_at = excluded.last_used_at",
            params![size.name(), starts_on_top, now_ms],
        )
        .map_err(port_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_and_the_last_size_are_kept_apart() {
        let directory = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(directory.path().join("device.sqlite")).unwrap();
        assert_eq!(read_settings(&store).unwrap(), Default::default());
        assert_eq!(read_last_size(&store).unwrap(), WindowSize::Small);

        // Using a size changes no choice.
        write_last_size(&store, WindowSize::Bar, 100).unwrap();
        assert_eq!(read_settings(&store).unwrap(), Default::default());

        let changed = AssistantWindowSettings {
            closing: ClosingChoice::Ends,
            words_in_bar: true,
            bar_on_top: false,
            small_on_top: true,
            large_on_top: false,
            starts_at_login: true,
        };
        write_settings(&store, &changed).unwrap();
        assert_eq!(read_settings(&store).unwrap(), changed);
        assert_eq!(read_last_size(&store).unwrap(), WindowSize::Bar);

        write_last_size(&store, WindowSize::Large, 200).unwrap();
        assert_eq!(read_last_size(&store).unwrap(), WindowSize::Large);
        assert_eq!(read_settings(&store).unwrap(), changed);
    }
}
