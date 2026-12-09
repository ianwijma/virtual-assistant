//! The device store: SQLite on the device, behind the core's [`Storage`].
//! The saved copy, the outbox and the read positions survive a restart.
#![cfg_attr(
    not(test),
    allow(dead_code, reason = "wired into main.rs in its own pull request")
)]

#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};

use heem_core::ports::PortError;
use heem_core::ports::storage::Storage;
use include_dir::{Dir, include_dir};
use rusqlite::{Connection, OptionalExtension, params};
use rusqlite_migration::Migrations;

static MIGRATION_FILES: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/src/storage/migrations");

/// Every migration, loaded from the `migrations` folder. A new folder is picked up without wiring.
static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| {
    Migrations::from_directory(&MIGRATION_FILES).expect("the migrations folder is valid")
});

fn port_error(error: rusqlite::Error) -> PortError {
    PortError::other(format!("device store: {error}"))
}

fn poisoned<T>(_: T) -> PortError {
    PortError::other("device store lock poisoned")
}

/// The smallest string above every string that starts with `prefix`: the prefix with its last
/// char incremented. Trailing chars that cannot be incremented are dropped first. `None` means
/// no upper bound (the empty prefix, or a prefix of only the highest char).
fn prefix_upper_bound(prefix: &str) -> Option<String> {
    let mut chars: Vec<char> = prefix.chars().collect();
    while let Some(last) = chars.pop() {
        let next = match last as u32 {
            0xD7FF => Some('\u{E000}'),
            code => char::from_u32(code + 1),
        };
        if let Some(next) = next {
            chars.push(next);
            return Some(chars.into_iter().collect());
        }
    }
    None
}

/// The SQLite file on the device. Clones share one connection.
#[derive(Clone)]
pub struct DeviceStore {
    connection: Arc<Mutex<Connection>>,
}

impl DeviceStore {
    /// Open (or create) the file and bring it to the latest migration.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PortError> {
        let mut connection = Connection::open(path).map_err(port_error)?;
        // `journal_mode` returns a row, so it is read as a query.
        connection
            .query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))
            .map_err(port_error)?;
        MIGRATIONS
            .to_latest(&mut connection)
            .map_err(|e| PortError::other(format!("device store migration: {e}")))?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }
}

#[async_trait::async_trait]
impl Storage for DeviceStore {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, PortError> {
        let connection = self.connection.lock().map_err(poisoned)?;
        connection
            .query_row(
                "SELECT value_bytes FROM stored_values WHERE value_key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)
    }

    async fn put(&self, writes: Vec<(String, Option<Vec<u8>>)>) -> Result<(), PortError> {
        let mut connection = self.connection.lock().map_err(poisoned)?;
        let transaction = connection.transaction().map_err(port_error)?;
        for (key, value) in writes {
            match value {
                Some(bytes) => transaction.execute(
                    "INSERT INTO stored_values (value_key, value_bytes) VALUES (?1, ?2) \
                     ON CONFLICT(value_key) DO UPDATE SET value_bytes = excluded.value_bytes",
                    params![key, bytes],
                ),
                None => transaction.execute(
                    "DELETE FROM stored_values WHERE value_key = ?1",
                    params![key],
                ),
            }
            .map_err(port_error)?;
        }
        transaction.commit().map_err(port_error)
    }

    async fn scan(&self, prefix: &str) -> Result<Vec<(String, Vec<u8>)>, PortError> {
        // The key column is TEXT with the default BINARY collation, which orders like
        // Rust strings, so the prefix is a range on the primary-key index.
        let connection = self.connection.lock().map_err(poisoned)?;
        let mut statement = connection
            .prepare(
                "SELECT value_key, value_bytes FROM stored_values \
                 WHERE value_key >= ?1 AND (?2 IS NULL OR value_key < ?2) ORDER BY value_key",
            )
            .map_err(port_error)?;
        statement
            .query_map(params![prefix, prefix_upper_bound(prefix)], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .map_err(port_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(port_error)
    }
}
