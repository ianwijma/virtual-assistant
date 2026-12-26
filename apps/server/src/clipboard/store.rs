//! The clipboard tables. A clipboard event goes into the event log and into these tables together.

use std::path::PathBuf;
use std::sync::Arc;

use heem_core::clipboard::{clean_html, clipboard_record_key};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_protocol::clipboard::{
    CLIPBOARD_COPIED, CLIPBOARD_DELETED, CLIPBOARD_EVENT_PREFIX, CLIPBOARD_HISTORY_LIMIT_CHANGED,
    CLIPBOARD_PINNED, CLIPBOARD_SENT, ClipboardContent, ClipboardCopied, ClipboardDeleted,
    ClipboardHistoryLimit, ClipboardHistoryLimitChanged, ClipboardItemId, ClipboardItemSummary,
    ClipboardPinned, ClipboardRetention, ClipboardSent, MAX_CLIPBOARD_CONTENT_BYTES,
};
use heem_protocol::ids::{DeviceId, LogId, PersonId, Timestamp, Version};
use rusqlite::{OptionalExtension, Transaction, params};

use crate::db::Database;
use crate::db::devices::{DeviceAccess, Devices};
use crate::db::event_log::append_in;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const HOUSEHOLD_SCOPE: &str = "household";

/// The clipboard tables of the database.
pub struct SqliteClipboardStore {
    db: Database,
    devices: Arc<dyn Devices>,
    clock: Arc<dyn Clock>,
    /// The folder of the content bytes. Files in it whose item is gone are removed.
    content_dir: Option<PathBuf>,
}

/// An event that does not fit the clipboard: nothing is written.
fn invalid() -> Appended {
    Appended::Refused {
        current: None,
        version: Version(0),
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && !id.contains(['/', ':'])
}

fn limit_name(limit: ClipboardHistoryLimit) -> &'static str {
    match limit {
        ClipboardHistoryLimit::Forever => "forever",
        ClipboardHistoryLimit::OneMonth => "one_month",
        ClipboardHistoryLimit::OneYear => "one_year",
    }
}

fn parse_limit(name: &str) -> ClipboardHistoryLimit {
    match name {
        "one_month" => ClipboardHistoryLimit::OneMonth,
        "one_year" => ClipboardHistoryLimit::OneYear,
        _ => ClipboardHistoryLimit::Forever,
    }
}

impl SqliteClipboardStore {
    /// A store over the database.
    pub fn new(db: Database, devices: Arc<dyn Devices>, clock: Arc<dyn Clock>) -> Self {
        Self {
            db,
            devices,
            clock,
            content_dir: None,
        }
    }

    /// Keep the content bytes in `folder`, and remove them with their item.
    pub fn with_content_dir(mut self, folder: PathBuf) -> Self {
        self.content_dir = Some(folder);
        self
    }

    /// Remove the content files whose item is gone.
    fn remove_orphan_contents(&self) {
        let Some(folder) = &self.content_dir else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        let kept: std::collections::HashSet<String> = match self.db.with(|connection| {
            // The file of an item is named by its id, so an item with a row keeps its file.
            let mut statement =
                connection.prepare("SELECT clipboard_item_id FROM clipboard_item_contents")?;
            statement.query_map([], |row| row.get(0))?.collect()
        }) {
            Ok(kept) => kept,
            // Without the list of kept items every file would look orphaned.
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            // A temporary file of an upload under way has a random name; leave it.
            if !kept.contains(&name) && !name.starts_with(".tmp") {
                // The snapshot may be older than the file: look again, and unlink, while
                // holding the database, so an item announced since keeps its file.
                let _ = self.db.with(|connection| {
                    let referenced: bool = connection.query_row(
                        "SELECT EXISTS (SELECT 1 FROM clipboard_item_contents
                                        WHERE clipboard_item_id = ?1)",
                        params![name],
                        |row| row.get(0),
                    )?;
                    if !referenced {
                        let _ = std::fs::remove_file(entry.path());
                    }
                    Ok(())
                });
            }
        }
    }

    /// Add a clipboard event to `log` and to the tables, in one transaction.
    ///
    /// Only a person's own log holds clipboard events. An event that is a resend or does
    /// not fit the clipboard is returned as the event log says, and nothing is written.
    pub fn record(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        self.record_from(None, log, event)
    }

    /// [`record`](Self::record) for an event pushed by `sender`. HTML is cleaned here again,
    /// and a send must go to another active device of the same person.
    pub fn record_from(
        &self,
        sender: Option<&DeviceId>,
        log: &LogId,
        mut event: NewEvent,
    ) -> Result<Appended, PortError> {
        let at = self.clock.now();
        if event.kind == CLIPBOARD_COPIED
            && let Ok(mut copied) = serde_json::from_value::<ClipboardCopied>(event.data.clone())
        {
            copied.cleaned_html = copied.cleaned_html.as_deref().map(clean_html);
            event.data =
                serde_json::to_value(&copied).map_err(|e| PortError::other(e.to_string()))?;
        }
        if event.kind == CLIPBOARD_SENT
            && let Ok(mut sent) = serde_json::from_value::<ClipboardSent>(event.data.clone())
        {
            // The sender does not say who it is: the connection does.
            sent.sending_device_id = sender.cloned();
            event.data =
                serde_json::to_value(&sent).map_err(|e| PortError::other(e.to_string()))?;
            // Looked up before the database is entered: the devices may use it too.
            let target = self.devices.access(&sent.to_device_id)?;
            let fits = match (log, target) {
                (LogId::Person(person), Some(DeviceAccess::Personal(owner))) => {
                    &owner == person && sender != Some(&sent.to_device_id)
                }
                _ => false,
            };
            if !fits {
                return Ok(invalid());
            }
        }
        let appended = self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let appended = append_in(&transaction, log, at, &event)?;
            if matches!(appended, Appended::Stored(_)) && !apply(&transaction, log, at, &event)? {
                // Dropping the transaction rolls the log entry back too.
                return Ok(invalid());
            }
            transaction.commit()?;
            Ok(appended)
        })?;
        // A deletion, or history that expired with a new copy, leaves bytes without an item.
        if matches!(appended, Appended::Stored(_))
            && (event.kind == CLIPBOARD_DELETED || event.kind == CLIPBOARD_COPIED)
        {
            self.remove_orphan_contents();
        }
        Ok(appended)
    }

    /// Search the history of `person`, newest first. An empty query lists everything.
    pub fn search(
        &self,
        person: &PersonId,
        query: &str,
        limit: u32,
    ) -> Result<Vec<ClipboardItemSummary>, PortError> {
        let query = query.trim();
        let columns = "i.clipboard_item_id, i.content_kind, i.plain_text, i.cleaned_html,
                       i.source_app_name, i.source_device_id, i.copied_at,
                       p.clipboard_item_id IS NOT NULL,
                       c.media_type, c.file_name, c.size_bytes, c.content_sha256,
                       i.from_password_manager";
        let from = "FROM clipboard_items i
                    LEFT JOIN clipboard_item_pins p ON p.clipboard_item_id = i.clipboard_item_id
                    LEFT JOIN clipboard_item_contents c ON c.clipboard_item_id = i.clipboard_item_id";
        // The same order as the device's own read, so the two lists agree.
        let order = "ORDER BY i.copied_at DESC, i.clipboard_item_id DESC LIMIT ?3";
        self.db.with(|connection| {
            if query.is_empty() {
                let mut statement = connection.prepare(&format!(
                    "SELECT {columns} {from} WHERE i.person_id = ?1 AND ?2 = '' {order}"
                ))?;
                return statement
                    .query_map(params![person.0, query, limit], summary_row)?
                    .collect();
            }
            if query.chars().count() < 3 {
                let pattern = format!(
                    "%{}%",
                    query
                        .replace('\\', "\\\\")
                        .replace('%', "\\%")
                        .replace('_', "\\_")
                );
                let mut statement = connection.prepare(&format!(
                    "SELECT {columns} {from}
                     WHERE i.person_id = ?1 AND i.plain_text LIKE ?2 ESCAPE '\\' {order}"
                ))?;
                return statement
                    .query_map(params![person.0, pattern, limit], summary_row)?
                    .collect();
            }
            let phrase = format!("\"{}\"", query.replace('"', "\"\""));
            let mut statement = connection.prepare(&format!(
                "SELECT {columns} {from}
                 WHERE i.person_id = ?1
                   AND i.rowid IN (SELECT rowid FROM clipboard_item_texts
                                   WHERE clipboard_item_texts MATCH ?2)
                 {order}"
            ))?;
            statement
                .query_map(params![person.0, phrase, limit], summary_row)?
                .collect()
        })
    }

    /// The retention setting and how much history is kept, for every person.
    pub fn retention(&self) -> Result<ClipboardRetention, PortError> {
        self.db.with(|connection| retention_in(connection))
    }

    /// Remove the expired history of every person. True when something was deleted.
    pub fn prune_expired(&self) -> Result<bool, PortError> {
        let now = self.clock.now();
        let deleted = self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let deleted = prune(&transaction, now, None)?;
            transaction.commit()?;
            Ok(deleted)
        })?;
        // Also when nothing expired: an upload may have outlived its item.
        self.remove_orphan_contents();
        Ok(deleted)
    }

    /// Set the retention and remove the history older than it. The flag is true
    /// when something was deleted.
    pub fn set_retention(
        &self,
        history_limit: ClipboardHistoryLimit,
    ) -> Result<(ClipboardRetention, bool), PortError> {
        let now = self.clock.now();
        let result = self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO clipboard_history_limits (limit_scope, history_limit, changed_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT (limit_scope) DO UPDATE
                 SET history_limit = excluded.history_limit, changed_at = excluded.changed_at",
                params![HOUSEHOLD_SCOPE, limit_name(history_limit), now.0],
            )?;
            // The devices learn the limit from the Household log, so they can prune
            // the history they keep only on the device.
            append_in(
                &transaction,
                &LogId::Household,
                now,
                &NewEvent {
                    change: None,
                    kind: CLIPBOARD_HISTORY_LIMIT_CHANGED.to_string(),
                    record_key: None,
                    based_on: None,
                    creates_record: false,
                    by: None,
                    data: serde_json::to_value(ClipboardHistoryLimitChanged { history_limit })
                        .unwrap_or_default(),
                },
            )?;
            let deleted = prune(&transaction, now, None)?;
            transaction.commit()?;
            Ok((retention_in(connection)?, deleted))
        })?;
        if result.1 {
            self.remove_orphan_contents();
        }
        Ok(result)
    }
}

fn retention_in(connection: &rusqlite::Connection) -> rusqlite::Result<ClipboardRetention> {
    let (count, bytes): (i64, i64) = connection.query_row(
        "SELECT COUNT(*), COALESCE(SUM(length(CAST(plain_text AS BLOB))), 0)
         FROM clipboard_items",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(ClipboardRetention {
        history_limit: current_limit(connection)?,
        kept_item_count: count as u64,
        kept_text_bytes: bytes as u64,
    })
}

fn current_limit(connection: &rusqlite::Connection) -> rusqlite::Result<ClipboardHistoryLimit> {
    let name: Option<String> = connection
        .query_row(
            "SELECT history_limit FROM clipboard_history_limits WHERE limit_scope = ?1",
            params![HOUSEHOLD_SCOPE],
            |row| row.get(0),
        )
        .optional()?;
    Ok(name.map_or(ClipboardHistoryLimit::Forever, |name| parse_limit(&name)))
}

/// Remove the unpinned items older than the limit, for one person or for everyone.
/// True when something was deleted.
fn prune(
    transaction: &Transaction<'_>,
    now: Timestamp,
    person: Option<&PersonId>,
) -> rusqlite::Result<bool> {
    let days = match current_limit(transaction)? {
        ClipboardHistoryLimit::Forever => return Ok(false),
        ClipboardHistoryLimit::OneMonth => 30,
        ClipboardHistoryLimit::OneYear => 365,
    };
    let expired: Vec<(String, String)> = {
        let mut statement = transaction.prepare(
            "SELECT person_id, clipboard_item_id FROM clipboard_items
             WHERE copied_at < ?1
               AND (?2 IS NULL OR person_id = ?2)
               AND clipboard_item_id NOT IN (SELECT clipboard_item_id FROM clipboard_item_pins)",
        )?;
        statement
            .query_map(
                params![now.0 - days * DAY_MS, person.map(|p| &p.0)],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?
            .collect::<rusqlite::Result<_>>()?
    };
    let deleted = !expired.is_empty();
    for (person_id, item_id) in expired {
        let item = ClipboardItemId(item_id);
        // The devices replay the log, so the removal must reach it too.
        append_in(
            transaction,
            &LogId::Person(PersonId(person_id)),
            now,
            &NewEvent {
                change: None,
                kind: CLIPBOARD_DELETED.to_string(),
                record_key: Some(clipboard_record_key(&item)),
                based_on: None,
                creates_record: false,
                by: None,
                data: serde_json::to_value(ClipboardDeleted {
                    clipboard_item_id: item.clone(),
                })
                .unwrap_or_default(),
            },
        )?;
        transaction.execute(
            "DELETE FROM clipboard_items WHERE clipboard_item_id = ?1",
            params![item.0],
        )?;
    }
    Ok(deleted)
}

fn summary_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClipboardItemSummary> {
    Ok(ClipboardItemSummary {
        clipboard_item_id: ClipboardItemId(row.get(0)?),
        content_kind: row.get(1)?,
        plain_text: row.get(2)?,
        content: match row.get::<_, Option<String>>(8)? {
            Some(media_type) => Some(ClipboardContent {
                media_type,
                file_name: row.get(9)?,
                size_bytes: row.get::<_, i64>(10)? as u64,
                content_sha256: row.get(11)?,
            }),
            None => None,
        },
        content_on_device: false,
        arrived_at: None,
        cleaned_html: row.get(3)?,
        source_app_name: row.get(4)?,
        source_device_id: DeviceId(row.get(5)?),
        copied_at: Timestamp(row.get(6)?),
        pinned: row.get(7)?,
        from_password_manager: row.get(12)?,
        local_only: false,
    })
}

/// A text or html copy has no content; an image or file copy has content that fits.
fn content_fits(copied: &ClipboardCopied) -> bool {
    match (copied.content_kind.as_str(), &copied.content) {
        ("text" | "html", None) => true,
        ("image" | "file", Some(content)) => {
            !content.media_type.is_empty()
                && content.size_bytes <= MAX_CLIPBOARD_CONTENT_BYTES
                && content.content_sha256.len() == 64
                && content
                    .content_sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }
        _ => false,
    }
}

/// The person whose item it is, when the item exists.
fn item_owner(
    transaction: &Transaction<'_>,
    item: &ClipboardItemId,
) -> rusqlite::Result<Option<String>> {
    transaction
        .query_row(
            "SELECT person_id FROM clipboard_items WHERE clipboard_item_id = ?1",
            params![item.0],
            |row| row.get(0),
        )
        .optional()
}

/// Write a stored event into the tables. `false` when the event does not fit.
fn apply(
    transaction: &Transaction<'_>,
    log: &LogId,
    at: Timestamp,
    event: &NewEvent,
) -> rusqlite::Result<bool> {
    let LogId::Person(person) = log else {
        return Ok(false);
    };
    if !event.kind.starts_with(CLIPBOARD_EVENT_PREFIX) {
        return Ok(false);
    }
    let Some(record_key) = event.record_key.as_deref() else {
        return Ok(false);
    };
    let data = event.data.clone();
    match event.kind.as_str() {
        CLIPBOARD_COPIED => {
            let Ok(copied) = serde_json::from_value::<ClipboardCopied>(data) else {
                return Ok(false);
            };
            if !valid_id(&copied.clipboard_item_id.0)
                || record_key != clipboard_record_key(&copied.clipboard_item_id)
                || !content_fits(&copied)
                || item_owner(transaction, &copied.clipboard_item_id)?.is_some()
            {
                return Ok(false);
            }
            transaction.execute(
                "INSERT INTO clipboard_items (clipboard_item_id, person_id, content_kind,
                     plain_text, cleaned_html, source_app_name, source_device_id, copied_at,
                     from_password_manager)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    copied.clipboard_item_id.0,
                    person.0,
                    copied.content_kind,
                    copied.plain_text,
                    copied.cleaned_html,
                    copied.source_app_name,
                    copied.source_device_id.0,
                    copied.copied_at.0,
                    copied.from_password_manager
                ],
            )?;
            if let Some(content) = &copied.content {
                transaction.execute(
                    "INSERT INTO clipboard_item_contents (clipboard_item_id, media_type,
                         file_name, size_bytes, content_sha256)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        copied.clipboard_item_id.0,
                        content.media_type,
                        content.file_name,
                        content.size_bytes as i64,
                        content.content_sha256
                    ],
                )?;
            }
            prune(transaction, at, Some(person))?;
            Ok(true)
        }
        CLIPBOARD_PINNED => {
            let Ok(pinned) = serde_json::from_value::<ClipboardPinned>(data) else {
                return Ok(false);
            };
            if record_key != clipboard_record_key(&pinned.clipboard_item_id)
                || item_owner(transaction, &pinned.clipboard_item_id)?.as_deref()
                    != Some(person.0.as_str())
            {
                return Ok(false);
            }
            if pinned.pinned {
                transaction.execute(
                    "INSERT OR IGNORE INTO clipboard_item_pins (clipboard_item_id, pinned_at)
                     VALUES (?1, ?2)",
                    params![pinned.clipboard_item_id.0, at.0],
                )?;
            } else {
                transaction.execute(
                    "DELETE FROM clipboard_item_pins WHERE clipboard_item_id = ?1",
                    params![pinned.clipboard_item_id.0],
                )?;
            }
            Ok(true)
        }
        CLIPBOARD_DELETED => {
            let Ok(deleted) = serde_json::from_value::<ClipboardDeleted>(data) else {
                return Ok(false);
            };
            if record_key != clipboard_record_key(&deleted.clipboard_item_id)
                || item_owner(transaction, &deleted.clipboard_item_id)?.as_deref()
                    != Some(person.0.as_str())
            {
                return Ok(false);
            }
            transaction.execute(
                "DELETE FROM clipboard_items WHERE clipboard_item_id = ?1",
                params![deleted.clipboard_item_id.0],
            )?;
            Ok(true)
        }
        CLIPBOARD_SENT => {
            let Ok(sent) = serde_json::from_value::<ClipboardSent>(data) else {
                return Ok(false);
            };
            if record_key != clipboard_record_key(&sent.clipboard_item_id)
                || item_owner(transaction, &sent.clipboard_item_id)?.as_deref()
                    != Some(person.0.as_str())
            {
                return Ok(false);
            }
            transaction.execute(
                "INSERT OR IGNORE INTO clipboard_item_sends
                     (clipboard_item_id, to_device_id, sent_at)
                 VALUES (?1, ?2, ?3)",
                params![
                    sent.clipboard_item_id.0,
                    sent.to_device_id.0,
                    sent.sent_at.0
                ],
            )?;
            Ok(true)
        }
        _ => Ok(false),
    }
}
