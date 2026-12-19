//! What the update service remembers, in tables of its own: the versions the
//! admins skipped, which version each update notice offers, and how long the
//! database copies are kept.

use heem_core::ports::PortError;
use heem_protocol::ids::{PersonId, Timestamp};
use heem_protocol::notifications::NotificationId;
use rusqlite::{OptionalExtension, params};

use crate::db::Database;

/// How long a database copy is kept when nobody chose.
pub const DEFAULT_REMOVAL_AFTER_DAYS: u16 = 90;

/// The update service's memory.
pub trait UpdateStateStore: Send + Sync {
    /// The version the admins skipped last, if any.
    fn ignored_version(&self) -> Result<Option<String>, PortError>;
    /// Whether the admins skipped this version, at any time.
    fn is_skipped(&self, version: &str) -> Result<bool, PortError>;
    /// Skip a version: it is not announced again. Each version has a row of its
    /// own, so a later skip of another version does not undo this one.
    fn skip_version(
        &self,
        version: &str,
        skipped_by: Option<&PersonId>,
        skipped_at: Timestamp,
    ) -> Result<(), PortError>;
    /// The version an update notice offers. `None` for any other notification.
    fn notice_version(&self, notification_id: &NotificationId)
    -> Result<Option<String>, PortError>;
    /// Record that a notification is the notice of a version, for a person.
    fn link_notice(
        &self,
        notification_id: &NotificationId,
        version: &str,
        person: &PersonId,
    ) -> Result<(), PortError>;
    /// Days after which a database copy is removed. `None`: copies are kept.
    fn copy_removal_after_days(&self) -> Result<Option<u16>, PortError>;
    /// Choose the days after which a database copy is removed. `None`: never.
    fn set_copy_removal_after_days(
        &self,
        removal_after_days: Option<u16>,
        changed_by: Option<&PersonId>,
        changed_at: Timestamp,
    ) -> Result<(), PortError>;
}

/// The store in the server's database.
pub struct SqliteUpdateStateStore {
    db: Database,
}

impl SqliteUpdateStateStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl UpdateStateStore for SqliteUpdateStateStore {
    fn ignored_version(&self) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT version FROM update_skipped_versions \
                     ORDER BY skipped_at DESC, rowid DESC LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .optional()
        })
    }

    fn is_skipped(&self, version: &str) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM update_skipped_versions WHERE version = ?1)",
                [version],
                |row| row.get(0),
            )
        })
    }

    fn skip_version(
        &self,
        version: &str,
        skipped_by: Option<&PersonId>,
        skipped_at: Timestamp,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "INSERT INTO update_skipped_versions (version, skipped_by, skipped_at) \
                     VALUES (?1, ?2, ?3) \
                     ON CONFLICT (version) DO UPDATE SET \
                     skipped_by = excluded.skipped_by, skipped_at = excluded.skipped_at",
                    params![version, skipped_by.map(|p| p.0.as_str()), skipped_at.0],
                )
                .map(|_| ())
        })
    }

    fn notice_version(
        &self,
        notification_id: &NotificationId,
    ) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT version FROM update_notices WHERE notification_id = ?1",
                    [&notification_id.0],
                    |row| row.get(0),
                )
                .optional()
        })
    }

    fn link_notice(
        &self,
        notification_id: &NotificationId,
        version: &str,
        person: &PersonId,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "INSERT OR REPLACE INTO update_notices (notification_id, version, person_id) \
                     VALUES (?1, ?2, ?3)",
                    params![notification_id.0, version, person.0],
                )
                .map(|_| ())
        })
    }

    fn copy_removal_after_days(&self) -> Result<Option<u16>, PortError> {
        self.db.with(|connection| {
            let row: Option<Option<u16>> = connection
                .query_row(
                    "SELECT removal_after_days FROM database_copy_removal \
                     WHERE copy_removal_id = 1",
                    [],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(row.unwrap_or(Some(DEFAULT_REMOVAL_AFTER_DAYS)))
        })
    }

    fn set_copy_removal_after_days(
        &self,
        removal_after_days: Option<u16>,
        changed_by: Option<&PersonId>,
        changed_at: Timestamp,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "INSERT INTO database_copy_removal \
                     (copy_removal_id, removal_after_days, changed_by, changed_at) \
                     VALUES (1, ?1, ?2, ?3) \
                     ON CONFLICT (copy_removal_id) DO UPDATE SET \
                     removal_after_days = excluded.removal_after_days, \
                     changed_by = excluded.changed_by, changed_at = excluded.changed_at",
                    params![
                        removal_after_days,
                        changed_by.map(|p| p.0.as_str()),
                        changed_at.0
                    ],
                )
                .map(|_| ())
        })
    }
}
