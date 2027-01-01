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
        // A test makes a version that cannot start, to try the rollback. It
        // first commits a change to the file, so the test can see that the
        // rollback put the copy back.
        #[cfg(debug_assertions)]
        if std::env::var_os("HEEM_TEST_FAIL_MIGRATION").is_some() {
            connection
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS failed_candidate_marker (written INTEGER);",
                )
                .map_err(port_error)?;
            return Err(PortError::other("migration: made to fail by a test"));
        }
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
    fn rooms_migration_copies_the_rooms_devices_were_in() {
        let mut c = Connection::open_in_memory().unwrap();
        MIGRATIONS.to_version(&mut c, 14).unwrap();
        for (id, room) in [
            ("d1", Some("Kitchen")),
            ("d2", Some("Kitchen")),
            ("d3", None),
        ] {
            c.execute(
                "INSERT INTO devices (device_id, device_kind, device_name, room,
                     capabilities_json, credential_hash, registered_at)
                 VALUES (?1, 'household', 'x', ?2, '{}', ?1, 1)",
                rusqlite::params![id, room],
            )
            .unwrap();
        }
        MIGRATIONS.to_latest(&mut c).unwrap();
        let rooms: i64 = c
            .query_row("SELECT count(*) FROM rooms", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rooms, 1);
        let in_kitchen: i64 = c
            .query_row(
                "SELECT count(*) FROM device_rooms dr JOIN rooms r ON r.room_id = dr.room_id
                 WHERE r.room_name = 'Kitchen'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(in_kitchen, 2);
        // The old column is gone.
        assert!(c.prepare("SELECT room FROM devices").is_err());
    }

    #[test]
    fn timer_pauses_migration_keeps_timers_and_their_rows() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        MIGRATIONS.to_version(&mut c, 28).unwrap();
        c.execute_batch(
            "INSERT INTO timers (timer_id, timer_kind, set_on_device_id, timer_state, created_at)
                 VALUES ('t1', 'alarm', 'd1', 'ringing', 1);
             INSERT INTO timer_repeat_days (timer_id, weekday) VALUES ('t1', 2);
             INSERT INTO timer_rings (notification_id, timer_id, rang_at, due_at, settled_at)
                 VALUES ('n1', 't1', 5, 4, 6);
             INSERT INTO timer_device_rings (timer_id, due_at, device_id, rang_at)
                 VALUES ('t1', 4, 'd1', 5);",
        )
        .unwrap();
        MIGRATIONS.to_latest(&mut c).unwrap();
        let count = |table: &str| -> i64 {
            c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(count("timers"), 1);
        assert_eq!(count("timer_repeat_days"), 1);
        assert_eq!(count("timer_rings"), 1);
        assert_eq!(count("timer_device_rings"), 1);
        c.execute(
            "UPDATE timers SET timer_state = 'paused', remaining_ms = 5 WHERE timer_id = 't1'",
            [],
        )
        .unwrap();
    }

    #[test]
    fn own_accent_migration_keeps_the_household_and_device_accents() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        MIGRATIONS.to_version(&mut c, 60).unwrap();
        c.execute_batch(
            "INSERT INTO devices (device_id, device_kind, device_name,
                     capabilities_json, credential_hash, registered_at)
                 VALUES ('d1', 'household', 'x', '{}', 'd1', 1);
             INSERT INTO household_settings (household_id, accent_name) VALUES (1, 'ember');
             INSERT INTO device_settings (device_id, accent_name) VALUES ('d1', 'moss');",
        )
        .unwrap();
        MIGRATIONS.to_latest(&mut c).unwrap();
        for (table, kept) in [("household_settings", "ember"), ("device_settings", "moss")] {
            let name: String = c
                .query_row(&format!("SELECT accent_name FROM {table}"), [], |r| {
                    r.get(0)
                })
                .unwrap();
            assert_eq!(name, kept);
            let set =
                |name: &str| c.execute(&format!("UPDATE {table} SET accent_name = ?1"), [name]);
            set("own").unwrap();
            assert!(set("teal").is_err());
        }
    }

    #[test]
    fn device_form_migration_keeps_the_forms_and_the_requests_that_wait() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        MIGRATIONS.to_version(&mut c, 88).unwrap();
        c.execute_batch(
            "INSERT INTO devices (device_id, device_kind, device_name,
                     capabilities_json, credential_hash, registered_at)
                 VALUES ('d1', 'household', 'x', '{}', 'd1', 1);
             INSERT INTO device_forms (device_id, device_form, stated_at) VALUES ('d1', 'phone', 1);
             INSERT INTO waiting_devices (device_id, device_name, capabilities_json, invite_code,
                     waiting_token_hash, requested_at, approved_at)
                 VALUES ('d1', 'x', '{}', '123456', 'h1', 1, 2),
                        ('d2', 'y', '{}', NULL, 'h2', 1, NULL);",
        )
        .unwrap();
        MIGRATIONS.to_version(&mut c, 89).unwrap();
        let kept = |query: &str| -> String { c.query_row(query, [], |r| r.get(0)).unwrap() };
        assert_eq!(kept("SELECT device_form FROM device_forms"), "phone");
        assert_eq!(
            kept(
                "SELECT group_concat(device_id || ' ' || device_form || ' ' || waiting_token_hash
                     || ' ' || coalesce(invite_code, '-') || ' ' || coalesce(approved_at, '-'), ', ')
                 FROM (SELECT * FROM waiting_devices ORDER BY device_id)"
            ),
            "d1 phone h1 123456 2, d2 tablet h2 - -"
        );
    }

    #[test]
    fn old_place_migration_removes_the_admin_panels_and_the_undecided_requests() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        MIGRATIONS.to_version(&mut c, 92).unwrap();
        c.execute_batch(
            "INSERT INTO devices (device_id, device_kind, device_name,
                     capabilities_json, credential_hash, registered_at)
                 VALUES ('panel', 'personal', 'x', '{}', 'c1', 1),
                        ('phone', 'personal', 'y', '{}', 'c2', 1);
             INSERT INTO device_forms (device_id, device_form, stated_at)
                 VALUES ('panel', 'admin_panel', 1), ('phone', 'phone', 1);
             INSERT INTO waiting_devices (device_id, device_name, capabilities_json, device_form,
                     waiting_token_hash, requested_at, approved_at, rejected_at)
                 VALUES ('open', 'x', '{}', 'tablet', 'h1', 1, NULL, NULL),
                        ('approved', 'x', '{}', 'tablet', 'h2', 1, 2, NULL),
                        ('rejected', 'x', '{}', 'tablet', 'h3', 1, NULL, 2);",
        )
        .unwrap();
        MIGRATIONS.to_latest(&mut c).unwrap();
        let kept = |query: &str| -> String { c.query_row(query, [], |r| r.get(0)).unwrap() };
        let in_use = "SELECT group_concat(device_id) FROM devices WHERE revoked_at IS NULL";
        assert_eq!(kept(in_use), "phone");
        assert_eq!(
            kept("SELECT group_concat(device_id) FROM waiting_devices"),
            "rejected"
        );
    }

    #[test]
    fn migrations_validate() {
        MIGRATIONS.validate().unwrap();
    }
}
