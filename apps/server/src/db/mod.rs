//! The server's database: SQLite, its migrations and the event logs.

pub mod devices;
pub mod event_log;
pub mod shares;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};

use heem_core::ports::PortError;
use heem_protocol::ids::{LogId, PersonId};
use include_dir::{Dir, include_dir};
use rusqlite::Connection;
use rusqlite_migration::Migrations;

static MIGRATION_FILES: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/migrations");

/// Every migration, loaded from the `migrations` folder. A new folder is picked up without wiring.
pub static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| {
    Migrations::from_directory(&MIGRATION_FILES).expect("the migrations folder is valid")
});

/// Turn a database error into the error the ports use.
pub fn port_error(error: rusqlite::Error) -> PortError {
    PortError::other(format!("database: {error}"))
}

/// The text a log is stored under: `household` or `person:<id>`.
pub fn log_key(log: &LogId) -> String {
    match log {
        LogId::Household => "household".to_string(),
        LogId::Person(person) => format!("person:{}", person.0),
    }
}

/// The log a stored text stands for. `None` when it is not a log key.
pub fn parse_log_key(key: &str) -> Option<LogId> {
    if key == "household" {
        Some(LogId::Household)
    } else {
        key.strip_prefix("person:")
            .map(|id| LogId::Person(PersonId(id.to_string())))
    }
}

/// The SQLite database. Clones share one connection.
#[derive(Clone)]
pub struct Database {
    connection: Arc<Mutex<Connection>>,
}

impl Database {
    /// Open (or create) the database file and bring it to the latest migration.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PortError> {
        let connection = Connection::open(path).map_err(port_error)?;
        Self::prepare(connection)
    }

    /// A database that lives in memory only. For tests.
    pub fn open_in_memory() -> Result<Self, PortError> {
        let connection = Connection::open_in_memory().map_err(port_error)?;
        Self::prepare(connection)
    }

    fn prepare(mut connection: Connection) -> Result<Self, PortError> {
        // `journal_mode` returns a row, so it is read as a query.
        connection
            .query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))
            .map_err(port_error)?;
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(port_error)?;
        MIGRATIONS
            .to_latest(&mut connection)
            .map_err(|e| PortError::other(format!("migration: {e}")))?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// Run a function with the connection. For the tables of other server modules.
    pub fn with<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> Result<T, PortError> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| PortError::other("database lock poisoned"))?;
        f(&mut connection).map_err(port_error)
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;

    #[test]
    fn empty_database_migrates() {
        let db = Database::open_in_memory().unwrap();
        let tables: i64 = db
            .with(|c| {
                c.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name IN ('events','record_versions','positions','shares')",
                    [],
                    |r| r.get(0),
                )
            })
            .unwrap();
        assert_eq!(tables, 4);
    }

    #[test]
    fn migrations_validate() {
        MIGRATIONS.validate().unwrap();
    }
}
