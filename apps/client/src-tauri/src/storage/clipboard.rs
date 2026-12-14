//! The copy history of the device store: the items, and which of them are pinned.
use heem_core::clipboard::device::{self, DeviceClipboardHistory};
use heem_core::ports::PortError;
use heem_protocol::clipboard::{ClipboardCopied, ClipboardItemId, ClipboardItemSummary};
use heem_protocol::ids::{DeviceId, LogId, Seq, Timestamp};
use heem_protocol::sync::{Change, LogEvent};
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    DeviceStore, from_sql_integer, insert_outbox_change, log_id_text, port_error, to_sql_integer,
};

/// One copied item as the device keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredClipboardItem {
    /// The item's id.
    pub clipboard_item_id: String,
    /// `text` or `html`.
    pub content_kind: String,
    /// The text.
    pub plain_text: String,
    /// The cleaned html. Only for `html`.
    pub cleaned_html: Option<String>,
    /// The name of the app it was copied from, when known.
    pub source_app_name: Option<String>,
    /// The device it was copied on.
    pub source_device_id: String,
    /// When it was copied, in milliseconds since 1970.
    pub copied_at_ms: i64,
    /// The text came from a password manager.
    pub from_password_manager: bool,
    /// When another device sent it here. `None`: not sent here.
    pub arrived_at_ms: Option<i64>,
}

/// An item with its pin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredClipboardRow {
    pub item: StoredClipboardItem,
    pub pinned: bool,
}

fn insert_item(connection: &Connection, item: &StoredClipboardItem) -> Result<(), PortError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO device_clipboard_items
                (clipboard_item_id, content_kind, plain_text, cleaned_html, source_app_name,
                 source_device_id, copied_at_ms, from_password_manager, arrived_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                item.clipboard_item_id,
                item.content_kind,
                item.plain_text,
                item.cleaned_html,
                item.source_app_name,
                item.source_device_id,
                item.copied_at_ms,
                item.from_password_manager,
                item.arrived_at_ms
            ],
        )
        .map(|_| ())
        .map_err(port_error)
}

/// The phrase a trigram search looks for: quoted, so words are not operators.
fn match_phrase(query: &str) -> String {
    format!("\"{}\"", query.replace('"', "\"\""))
}

/// The pattern of a LIKE search: the query between `%`, with its own `%`, `_`
/// and `\` taken literally.
fn like_pattern(query: &str) -> String {
    let mut pattern = String::from("%");
    for character in query.chars() {
        if matches!(character, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

fn set_pin(
    connection: &Connection,
    clipboard_item_id: &str,
    pinned: bool,
    pinned_at_ms: i64,
) -> Result<(), PortError> {
    let result = if pinned {
        connection.execute(
            "INSERT OR REPLACE INTO device_clipboard_item_pins
                (clipboard_item_id, pinned_at_ms)
             SELECT clipboard_item_id, ?2 FROM device_clipboard_items
             WHERE clipboard_item_id = ?1",
            params![clipboard_item_id, pinned_at_ms],
        )
    } else {
        connection.execute(
            "DELETE FROM device_clipboard_item_pins WHERE clipboard_item_id = ?1",
            params![clipboard_item_id],
        )
    };
    result.map(|_| ()).map_err(port_error)
}

fn delete_item(connection: &Connection, clipboard_item_id: &str) -> Result<(), PortError> {
    connection
        .execute(
            "DELETE FROM device_clipboard_items WHERE clipboard_item_id = ?1",
            params![clipboard_item_id],
        )
        .map(|_| ())
        .map_err(port_error)
}

fn mark_arrived(
    connection: &Connection,
    clipboard_item_id: &str,
    arrived_at_ms: i64,
) -> Result<(), PortError> {
    connection
        .execute(
            "UPDATE device_clipboard_items SET arrived_at_ms = ?2
             WHERE clipboard_item_id = ?1 AND arrived_at_ms IS NOT ?2",
            params![clipboard_item_id, arrived_at_ms],
        )
        .map(|_| ())
        .map_err(port_error)
}

/// The write side of the history on one connection or transaction, so a fold
/// can run inside the caller's transaction. It cannot read.
struct ClipboardWriter<'a>(&'a Connection);

impl DeviceClipboardHistory for ClipboardWriter<'_> {
    fn upsert_copied(&self, copied: &ClipboardCopied) -> Result<(), PortError> {
        insert_item(self.0, &crate::device_clipboard::stored_item(copied))
    }

    fn set_pinned(
        &self,
        clipboard_item_id: &ClipboardItemId,
        pinned: bool,
        at: Timestamp,
    ) -> Result<(), PortError> {
        set_pin(self.0, &clipboard_item_id.0, pinned, at.0)
    }

    fn delete(&self, clipboard_item_id: &ClipboardItemId) -> Result<(), PortError> {
        delete_item(self.0, &clipboard_item_id.0)
    }

    fn mark_arrived(
        &self,
        clipboard_item_id: &ClipboardItemId,
        at: Timestamp,
    ) -> Result<(), PortError> {
        mark_arrived(self.0, &clipboard_item_id.0, at.0)
    }

    fn list(&self, _: Option<&str>, _: u32) -> Result<Vec<ClipboardItemSummary>, PortError> {
        Err(PortError::other("the clipboard writer cannot read"))
    }

    fn get(&self, _: &ClipboardItemId) -> Result<Option<ClipboardItemSummary>, PortError> {
        Err(PortError::other("the clipboard writer cannot read"))
    }
}

impl DeviceStore {
    /// Keep an item copied on this device, at once. An item with the same id stays as it is.
    pub fn insert_clipboard_item(&self, item: &StoredClipboardItem) -> Result<(), PortError> {
        insert_item(&*self.lock()?, item)
    }

    /// Keep a copy made on this device and queue its change for the log, in one
    /// transaction. Writes nothing and returns false when a reset happened since
    /// `generation` was read.
    pub fn capture_clipboard_copy(
        &self,
        generation: u64,
        item: &StoredClipboardItem,
        change: &Change,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        // Resets bump the generation while holding this lock.
        if self.reset_generation() != generation {
            return Ok(false);
        }
        let transaction = connection.transaction().map_err(port_error)?;
        insert_item(&transaction, item)?;
        insert_outbox_change(&transaction, change)?;
        transaction.commit().map_err(port_error)?;
        Ok(true)
    }

    /// Keep a copy made on this device that is not queued for the log. Writes
    /// nothing and returns false when a reset happened since `generation` was read.
    pub fn capture_local_clipboard_copy(
        &self,
        generation: u64,
        item: &StoredClipboardItem,
    ) -> Result<bool, PortError> {
        let connection = self.lock()?;
        if self.reset_generation() != generation {
            return Ok(false);
        }
        insert_item(&connection, item)?;
        Ok(true)
    }

    /// The seq of the last event of `log` taken into the history, if any.
    pub fn clipboard_applied_seq(&self, log: &LogId) -> Result<Option<Seq>, PortError> {
        let seq: Option<i64> = self
            .lock()?
            .query_row(
                "SELECT applied_seq FROM device_clipboard_applied_positions WHERE log_key = ?1",
                params![log_id_text(log)],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        seq.map(|seq| from_sql_integer(seq).map(Seq)).transpose()
    }

    /// Fold a batch of `log`'s clipboard events into the history and move the
    /// log's applied position to `applied_seq`, in one transaction. Writes
    /// nothing and returns false when a reset happened since `generation` was read.
    pub fn apply_clipboard_events(
        &self,
        generation: u64,
        log: &LogId,
        events: &[LogEvent],
        own_device: Option<&DeviceId>,
        applied_seq: Seq,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        if self.reset_generation() != generation {
            return Ok(false);
        }
        let transaction = connection.transaction().map_err(port_error)?;
        // Read inside the transaction: a batch that was read earlier than a
        // concurrent fold must not bring back what that fold deleted.
        let already: Option<i64> = transaction
            .query_row(
                "SELECT applied_seq FROM device_clipboard_applied_positions WHERE log_key = ?1",
                params![log_id_text(log)],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        let already = already.map(from_sql_integer).transpose()?.unwrap_or(0);
        let writer = ClipboardWriter(&transaction);
        for event in events.iter().filter(|event| event.seq.0 > already) {
            device::fold_event(&writer, own_device, event)?;
        }
        // The position never moves backwards.
        transaction
            .execute(
                "INSERT INTO device_clipboard_applied_positions (log_key, applied_seq)
                 VALUES (?1, ?2)
                 ON CONFLICT (log_key) DO UPDATE
                 SET applied_seq = MAX(applied_seq, excluded.applied_seq)",
                params![log_id_text(log), to_sql_integer(applied_seq.0)?],
            )
            .map_err(port_error)?;
        transaction.commit().map_err(port_error)?;
        Ok(true)
    }

    /// Pin an item at `pinned_at_ms`, or unpin it. An unknown id is ignored.
    pub fn set_clipboard_pin(
        &self,
        clipboard_item_id: &str,
        pinned: bool,
        pinned_at_ms: i64,
    ) -> Result<(), PortError> {
        set_pin(&*self.lock()?, clipboard_item_id, pinned, pinned_at_ms)
    }

    /// Remove an item; its pin goes with it.
    pub fn delete_clipboard_item(&self, clipboard_item_id: &str) -> Result<(), PortError> {
        delete_item(&*self.lock()?, clipboard_item_id)
    }

    /// Note when another device sent an item here.
    pub fn mark_clipboard_arrived(
        &self,
        clipboard_item_id: &str,
        arrived_at_ms: i64,
    ) -> Result<(), PortError> {
        mark_arrived(&*self.lock()?, clipboard_item_id, arrived_at_ms)
    }

    /// The items, newest first. A query of three characters or more is searched in
    /// the trigram index, a shorter one with LIKE; none lists the newest.
    pub fn clipboard_rows(
        &self,
        query: Option<&str>,
        limit: u32,
    ) -> Result<Vec<StoredClipboardRow>, PortError> {
        let connection = self.lock()?;
        let columns = "i.clipboard_item_id, i.content_kind, i.plain_text, i.cleaned_html,
                       i.source_app_name, i.source_device_id, i.copied_at_ms,
                       i.from_password_manager, i.arrived_at_ms, p.clipboard_item_id IS NOT NULL";
        let from = "FROM device_clipboard_items i
                    LEFT JOIN device_clipboard_item_pins p
                           ON p.clipboard_item_id = i.clipboard_item_id";
        let query = query.map(str::trim).filter(|query| !query.is_empty());
        let (sql, argument) = match query {
            None => (
                format!(
                    "SELECT {columns} {from} ORDER BY i.copied_at_ms DESC, i.rowid DESC LIMIT ?1"
                ),
                None,
            ),
            Some(query) if query.chars().count() >= 3 => (
                format!(
                    "SELECT {columns} {from}
                     JOIN device_clipboard_item_texts t ON t.rowid = i.rowid
                     WHERE device_clipboard_item_texts MATCH ?2
                     ORDER BY i.copied_at_ms DESC, i.rowid DESC LIMIT ?1"
                ),
                Some(match_phrase(query)),
            ),
            Some(query) => (
                format!(
                    "SELECT {columns} {from}
                     WHERE i.plain_text LIKE ?2 ESCAPE '\\'
                     ORDER BY i.copied_at_ms DESC, i.rowid DESC LIMIT ?1"
                ),
                Some(like_pattern(query)),
            ),
        };
        let mut statement = connection.prepare(&sql).map_err(port_error)?;
        let map = |row: &rusqlite::Row<'_>| {
            Ok(StoredClipboardRow {
                item: StoredClipboardItem {
                    clipboard_item_id: row.get(0)?,
                    content_kind: row.get(1)?,
                    plain_text: row.get(2)?,
                    cleaned_html: row.get(3)?,
                    source_app_name: row.get(4)?,
                    source_device_id: row.get(5)?,
                    copied_at_ms: row.get(6)?,
                    from_password_manager: row.get(7)?,
                    arrived_at_ms: row.get(8)?,
                },
                pinned: row.get(9)?,
            })
        };
        let rows = match &argument {
            None => statement.query_map(params![limit], map),
            Some(argument) => statement.query_map(params![limit, argument], map),
        }
        .map_err(port_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(port_error)
    }

    /// One item by its id.
    pub fn clipboard_item(
        &self,
        clipboard_item_id: &str,
    ) -> Result<Option<StoredClipboardItem>, PortError> {
        self.lock()?
            .query_row(
                "SELECT clipboard_item_id, content_kind, plain_text, cleaned_html,
                        source_app_name, source_device_id, copied_at_ms,
                        from_password_manager, arrived_at_ms
                 FROM device_clipboard_items WHERE clipboard_item_id = ?1",
                params![clipboard_item_id],
                |row| {
                    Ok(StoredClipboardItem {
                        clipboard_item_id: row.get(0)?,
                        content_kind: row.get(1)?,
                        plain_text: row.get(2)?,
                        cleaned_html: row.get(3)?,
                        source_app_name: row.get(4)?,
                        source_device_id: row.get(5)?,
                        copied_at_ms: row.get(6)?,
                        from_password_manager: row.get(7)?,
                        arrived_at_ms: row.get(8)?,
                    })
                },
            )
            .optional()
            .map_err(port_error)
    }
}
