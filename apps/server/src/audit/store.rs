//! The audit log of setting changes, kept in the `setting_changes` table.

use heem_core::ports::PortError;
use heem_core::settings::SettingOwner;
use heem_protocol::ids::{ChangeId, DeviceId, PersonId, Timestamp};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use crate::db::Database;
use crate::settings::store::{owner_columns, owner_from_columns};

/// One change to a setting, as the audit log holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingChangeEntry {
    /// The entry's id. Zero in an entry that is about to be recorded.
    pub setting_change_id: i64,
    /// The sync id of the change.
    pub change: ChangeId,
    /// Who made it. None when no person acted.
    pub changed_by: Option<PersonId>,
    /// The device it came from.
    pub changed_from_device: Option<DeviceId>,
    /// When.
    pub changed_at: Timestamp,
    /// Whose value changed.
    pub owner: SettingOwner,
    /// Which setting.
    pub setting_key: String,
    /// The value before. None when there was none.
    pub old_value: Option<Value>,
    /// The value after.
    pub new_value: Value,
    /// Whether it can be undone.
    pub undoable: bool,
    /// Why not, when it cannot.
    pub not_undoable_reason: Option<String>,
    /// The entry this one undid, when it is an undo.
    pub undoes: Option<i64>,
}

/// What the audit log is filtered by. An empty filter lists everything.
#[derive(Clone, Debug, Default)]
pub struct AuditFilter {
    /// Only changes made by this person.
    pub person: Option<PersonId>,
    /// Only changes to this setting.
    pub setting_key: Option<String>,
    /// Only changes at or after this time.
    pub since: Option<Timestamp>,
    /// Only changes at or before this time.
    pub until: Option<Timestamp>,
}

/// The `setting_changes` table.
pub struct SqliteAuditLog {
    db: Database,
}

const COLUMNS: &str = "setting_change_id, change_id, changed_by_person_id, \
    changed_from_device_id, changed_at, setting_scope, owner_key, setting_key, \
    old_value_json, new_value_json, undoable, not_undoable_reason, undoes_setting_change_id";

impl SqliteAuditLog {
    /// An audit log over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Add an entry. Returns its id.
    pub fn record(&self, entry: &SettingChangeEntry) -> Result<i64, PortError> {
        self.db.with(|connection| record_in(connection, entry))
    }

    /// One entry.
    pub fn entry(&self, id: i64) -> Result<Option<SettingChangeEntry>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    &format!("SELECT {COLUMNS} FROM setting_changes WHERE setting_change_id = ?1"),
                    params![id],
                    row_entry,
                )
                .optional()
        })
    }

    /// Whether a later entry undid this one. That entry is the record of it.
    pub fn is_undone(&self, id: i64) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM setting_changes WHERE undoes_setting_change_id = ?1)",
                params![id],
                |row| row.get(0),
            )
        })
    }

    /// The entries that match the filter, newest first.
    pub fn list(&self, filter: &AuditFilter) -> Result<Vec<SettingChangeEntry>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(&format!(
                "SELECT {COLUMNS} FROM setting_changes \
                 WHERE (?1 IS NULL OR changed_by_person_id = ?1) \
                 AND (?2 IS NULL OR setting_key = ?2) \
                 AND (?3 IS NULL OR changed_at >= ?3) \
                 AND (?4 IS NULL OR changed_at <= ?4) \
                 ORDER BY setting_change_id DESC"
            ))?;
            statement
                .query_map(
                    params![
                        filter.person.as_ref().map(|p| &p.0),
                        filter.setting_key,
                        filter.since.map(|t| t.0),
                        filter.until.map(|t| t.0),
                    ],
                    row_entry,
                )?
                .collect()
        })
    }

    /// Remove at most `most_changes` changes from before `limit`, each with its undo, the
    /// undo of that one, and so on. They go in one statement, and only when all of them
    /// are from before `limit`: a change never stays without its undo, since it could
    /// then be undone again. Returns how many entries went.
    pub fn remove_older_than(
        &self,
        limit: Timestamp,
        most_changes: usize,
    ) -> Result<usize, PortError> {
        self.db.with(|connection| {
            connection.execute(
                "WITH RECURSIVE undo_chains (first_id, setting_change_id, changed_at) AS ( \
                     SELECT setting_change_id, setting_change_id, changed_at \
                         FROM setting_changes \
                         WHERE undoes_setting_change_id IS NULL AND changed_at < ?1 \
                     UNION ALL \
                     SELECT undo_chains.first_id, undo.setting_change_id, undo.changed_at \
                         FROM undo_chains JOIN setting_changes undo \
                         ON undo.undoes_setting_change_id = undo_chains.setting_change_id), \
                 old_chains (first_id) AS ( \
                     SELECT first_id FROM undo_chains GROUP BY first_id \
                         HAVING MAX(changed_at) < ?1 ORDER BY first_id DESC LIMIT ?2) \
                 DELETE FROM setting_changes WHERE setting_change_id IN \
                     (SELECT setting_change_id FROM undo_chains \
                      WHERE first_id IN (SELECT first_id FROM old_chains))",
                params![limit.0, most_changes as i64],
            )
        })
    }
}

fn bad(column: usize, text: String) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        rusqlite::types::Type::Text,
        Box::new(std::io::Error::other(text)),
    )
}

fn json_column(row: &rusqlite::Row<'_>, column: usize) -> rusqlite::Result<Option<Value>> {
    let text: Option<String> = row.get(column)?;
    text.map(|text| serde_json::from_str(&text).map_err(|error| bad(column, error.to_string())))
        .transpose()
}

/// Add an entry inside the caller's connection or transaction. Returns its id.
pub fn record_in(
    connection: &rusqlite::Connection,
    entry: &SettingChangeEntry,
) -> rusqlite::Result<i64> {
    let (scope, owner_key) = owner_columns(&entry.owner);
    connection.execute(
        "INSERT INTO setting_changes \
         (change_id, changed_by_person_id, changed_from_device_id, changed_at, \
          setting_scope, owner_key, setting_key, old_value_json, new_value_json, \
          undoable, not_undoable_reason, undoes_setting_change_id) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            entry.change.0,
            entry.changed_by.as_ref().map(|p| &p.0),
            entry.changed_from_device.as_ref().map(|d| &d.0),
            entry.changed_at.0,
            scope,
            owner_key,
            entry.setting_key,
            entry.old_value.as_ref().map(Value::to_string),
            entry.new_value.to_string(),
            entry.undoable,
            entry.not_undoable_reason,
            entry.undoes,
        ],
    )?;
    Ok(connection.last_insert_rowid())
}

fn row_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<SettingChangeEntry> {
    let scope: String = row.get(5)?;
    let owner_key: String = row.get(6)?;
    let owner =
        owner_from_columns(&scope, &owner_key).ok_or_else(|| bad(5, format!("scope {scope}")))?;
    Ok(SettingChangeEntry {
        setting_change_id: row.get(0)?,
        change: ChangeId(row.get(1)?),
        changed_by: row.get::<_, Option<String>>(2)?.map(PersonId),
        changed_from_device: row.get::<_, Option<String>>(3)?.map(DeviceId),
        changed_at: Timestamp(row.get(4)?),
        owner,
        setting_key: row.get(7)?,
        old_value: json_column(row, 8)?,
        new_value: json_column(row, 9)?.unwrap_or(Value::Null),
        undoable: row.get(10)?,
        not_undoable_reason: row.get(11)?,
        undoes: row.get(12)?,
    })
}
