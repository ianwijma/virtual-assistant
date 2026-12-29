//! The copy history of the device store: the items, and which of them are pinned.
use heem_core::clipboard::device::{self, DeviceClipboardHistory};
use heem_core::ports::PortError;
use heem_protocol::clipboard::{
    ClipboardContent, ClipboardCopied, ClipboardHistoryLimit, ClipboardItemId, ClipboardItemSummary,
};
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
    /// The bytes of an image or file item.
    pub content: Option<StoredClipboardContent>,
}

/// The bytes of an image or file item, and where they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredClipboardContent {
    /// The media type of the bytes, such as `image/png`.
    pub media_type: String,
    /// The file's name. `None` for an image.
    pub file_name: Option<String>,
    /// The size of the bytes.
    pub size_bytes: u64,
    /// The SHA-256 of the bytes, in lower-case hex.
    pub content_sha256: String,
    /// The file in the contents folder. `None`: the bytes are not on this device.
    pub local_file_name: Option<String>,
    /// When the bytes reached the server. `None`: not yet.
    pub uploaded_at_ms: Option<i64>,
}

/// What a launcher action does to this device's own history.
pub enum ClipboardEffect {
    /// Pin the item, at this time.
    Pin { pinned_at_ms: i64 },
    /// Unpin the item.
    Unpin,
    /// Remove the item.
    Delete,
    /// Only the change is queued.
    Nothing,
}

/// An item with its pin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredClipboardRow {
    pub item: StoredClipboardItem,
    pub pinned: bool,
    /// Kept on this device only: not synced.
    pub local_only: bool,
}

/// The item as the device keeps it.
pub fn stored_item(copied: &ClipboardCopied) -> StoredClipboardItem {
    StoredClipboardItem {
        clipboard_item_id: copied.clipboard_item_id.0.clone(),
        content_kind: copied.content_kind.clone(),
        plain_text: copied.plain_text.clone(),
        cleaned_html: copied.cleaned_html.clone(),
        source_app_name: copied.source_app_name.clone(),
        source_device_id: copied.source_device_id.0.clone(),
        copied_at_ms: copied.copied_at.0,
        from_password_manager: copied.from_password_manager,
        arrived_at_ms: None,
        content: copied
            .content
            .as_ref()
            .map(|content| StoredClipboardContent {
                media_type: content.media_type.clone(),
                file_name: content.file_name.clone(),
                size_bytes: content.size_bytes,
                content_sha256: content.content_sha256.clone(),
                local_file_name: None,
                uploaded_at_ms: None,
            }),
    }
}

fn summary(row: StoredClipboardRow) -> ClipboardItemSummary {
    let StoredClipboardRow {
        item,
        pinned,
        local_only,
    } = row;
    let content_on_device = item
        .content
        .as_ref()
        .is_some_and(|content| content.local_file_name.is_some());
    ClipboardItemSummary {
        clipboard_item_id: ClipboardItemId(item.clipboard_item_id),
        content_kind: item.content_kind,
        plain_text: item.plain_text,
        content: item.content.map(|content| ClipboardContent {
            media_type: content.media_type,
            file_name: content.file_name,
            size_bytes: content.size_bytes,
            content_sha256: content.content_sha256,
        }),
        content_on_device,
        arrived_at: item.arrived_at_ms.map(Timestamp),
        cleaned_html: item.cleaned_html,
        source_app_name: item.source_app_name,
        source_device_id: DeviceId(item.source_device_id),
        copied_at: Timestamp(item.copied_at_ms),
        pinned,
        from_password_manager: item.from_password_manager,
        local_only,
    }
}

impl DeviceClipboardHistory for DeviceStore {
    fn upsert_copied(&self, copied: &ClipboardCopied) -> Result<(), PortError> {
        self.insert_clipboard_item(&stored_item(copied))
    }

    fn set_pinned(
        &self,
        clipboard_item_id: &ClipboardItemId,
        pinned: bool,
        at: Timestamp,
    ) -> Result<(), PortError> {
        self.set_clipboard_pin(&clipboard_item_id.0, pinned, at.0)
    }

    fn delete(&self, clipboard_item_id: &ClipboardItemId) -> Result<(), PortError> {
        self.delete_clipboard_item(&clipboard_item_id.0)
    }

    fn mark_arrived(
        &self,
        clipboard_item_id: &ClipboardItemId,
        at: Timestamp,
    ) -> Result<(), PortError> {
        self.mark_clipboard_arrived(&clipboard_item_id.0, at.0)
    }

    fn set_history_limit(&self, history_limit: ClipboardHistoryLimit) -> Result<(), PortError> {
        self.set_clipboard_history_limit(history_limit)
    }

    fn list(
        &self,
        query: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ClipboardItemSummary>, PortError> {
        Ok(self
            .clipboard_rows(query, limit)?
            .into_iter()
            .map(summary)
            .collect())
    }

    fn get(
        &self,
        clipboard_item_id: &ClipboardItemId,
    ) -> Result<Option<ClipboardItemSummary>, PortError> {
        Ok(self.clipboard_item(&clipboard_item_id.0)?.map(summary))
    }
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
        .map_err(port_error)?;
    if let Some(content) = &item.content {
        connection
            .execute(
                "INSERT OR IGNORE INTO device_clipboard_item_contents
                    (clipboard_item_id, media_type, file_name, size_bytes, content_sha256,
                     local_file_name, uploaded_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    item.clipboard_item_id,
                    content.media_type,
                    content.file_name,
                    to_sql_integer(content.size_bytes)?,
                    content.content_sha256,
                    content.local_file_name,
                    content.uploaded_at_ms
                ],
            )
            .map_err(port_error)?;
    }
    Ok(())
}

fn limit_text(limit: ClipboardHistoryLimit) -> &'static str {
    match limit {
        ClipboardHistoryLimit::Forever => "forever",
        ClipboardHistoryLimit::OneMonth => "one_month",
        ClipboardHistoryLimit::OneYear => "one_year",
    }
}

fn set_limit(connection: &Connection, limit: ClipboardHistoryLimit) -> Result<(), PortError> {
    connection
        .execute(
            "INSERT INTO device_clipboard_history_limits (limit_scope, history_limit)
             VALUES ('household', ?1)
             ON CONFLICT (limit_scope) DO UPDATE SET history_limit = excluded.history_limit",
            params![limit_text(limit)],
        )
        .map(|_| ())
        .map_err(port_error)
}

/// The columns of an item with its pin and its content, in the order `read_row` takes them.
const ROW_COLUMNS: &str = "i.clipboard_item_id, i.content_kind, i.plain_text, i.cleaned_html,
    i.source_app_name, i.source_device_id, i.copied_at_ms, i.from_password_manager,
    i.arrived_at_ms, p.clipboard_item_id IS NOT NULL,
    c.media_type, c.file_name, c.size_bytes, c.content_sha256, c.local_file_name,
    c.uploaded_at_ms, l.clipboard_item_id IS NOT NULL";

/// The tables `ROW_COLUMNS` read from.
const ROW_FROM: &str = "FROM device_clipboard_items i
    LEFT JOIN device_clipboard_item_pins p ON p.clipboard_item_id = i.clipboard_item_id
    LEFT JOIN device_clipboard_local_only_items l ON l.clipboard_item_id = i.clipboard_item_id
    LEFT JOIN device_clipboard_item_contents c ON c.clipboard_item_id = i.clipboard_item_id";

/// Newest first, and the item id for the same moment, so every device lists alike.
const ROW_ORDER: &str = "ORDER BY i.copied_at_ms DESC, i.clipboard_item_id DESC";

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredClipboardRow> {
    let media_type: Option<String> = row.get(10)?;
    let content = match media_type {
        Some(media_type) => Some(StoredClipboardContent {
            media_type,
            file_name: row.get(11)?,
            size_bytes: u64::try_from(row.get::<_, i64>(12)?).unwrap_or(0),
            content_sha256: row.get(13)?,
            local_file_name: row.get(14)?,
            uploaded_at_ms: row.get(15)?,
        }),
        None => None,
    };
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
            content,
        },
        pinned: row.get(9)?,
        local_only: row.get(16)?,
    })
}

/// An id is a plain token, so it can never name a path outside the folder.
/// The subfolders of the contents folder that hold one folder of copies per item.
const PER_ITEM_FOLDERS: [&str; 2] = ["pasted-files", "opened-files"];

fn is_token(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn io_error(error: std::io::Error) -> PortError {
    PortError::other(format!("clipboard content: {error}"))
}

/// A content file written beside the folder's files, and the path it takes once
/// published: (temp path, final path).
pub type StagedContentFile = (std::path::PathBuf, std::path::PathBuf);

/// Rename the staged file into place. The caller holds the database lock.
fn publish_staged(staged: Option<&StagedContentFile>) -> Result<(), PortError> {
    if let Some((temp_path, final_path)) = staged {
        std::fs::rename(temp_path, final_path).map_err(io_error)?;
    }
    Ok(())
}

/// Remove the staged file unless the capture was kept (then it is renamed away).
fn discard_staged_unless(staged: Option<&StagedContentFile>, kept: &Result<bool, PortError>) {
    if let Some((temp_path, _)) = staged
        && !matches!(kept, Ok(true))
    {
        let _ = std::fs::remove_file(temp_path);
    }
}

/// Create `path` and its missing parents, readable only by the owner (mode 0700).
pub fn create_private_dir_all(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;

        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(path)
    }
}

/// Create or replace a file that only its owner may read (mode 0600), with `content`.
pub fn write_private_file(
    path: &std::path::Path,
    content: &mut dyn std::io::Read,
) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;

        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    std::io::copy(content, &mut file)?;
    Ok(())
}

/// A new file only its owner may read (mode 0600).
#[cfg(unix)]
fn private_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;

    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn private_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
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
        insert_item(self.0, &stored_item(copied))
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

    fn set_history_limit(&self, history_limit: ClipboardHistoryLimit) -> Result<(), PortError> {
        set_limit(self.0, history_limit)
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
    ///
    /// `staged` is the content file written beside the folder's files (see
    /// [`write_clipboard_temp_file`](Self::write_clipboard_temp_file)). It is renamed into
    /// place under the same lock as the row, and removed when nothing is written.
    pub fn capture_clipboard_copy(
        &self,
        generation: u64,
        item: &StoredClipboardItem,
        change: &Change,
        staged: Option<&StagedContentFile>,
    ) -> Result<bool, PortError> {
        let kept = (|| {
            let mut connection = self.lock()?;
            // Resets bump the generation while holding this lock.
            if self.reset_generation() != generation {
                return Ok(false);
            }
            let transaction = connection.transaction().map_err(port_error)?;
            insert_item(&transaction, item)?;
            insert_outbox_change(&transaction, change)?;
            publish_staged(staged)?;
            if let Err(error) = transaction.commit() {
                if let Some((_, final_path)) = staged {
                    let _ = std::fs::remove_file(final_path);
                }
                return Err(port_error(error));
            }
            Ok(true)
        })();
        discard_staged_unless(staged, &kept);
        if matches!(kept, Ok(true)) {
            self.outbox_changed();
        }
        kept
    }

    /// Do a launcher action on an item: apply it to this device's history and
    /// queue its change for the person's log, in one transaction. An item that
    /// stays on this device is changed here only. True when the change was
    /// queued; false when it was not, or when a reset happened since `generation`.
    pub fn capture_clipboard_action(
        &self,
        generation: u64,
        effect: &ClipboardEffect,
        change: &Change,
        clipboard_item_id: &str,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        if self.reset_generation() != generation {
            return Ok(false);
        }
        let transaction = connection.transaction().map_err(port_error)?;
        // Read before the effect: deleting the item cascades its local-only marker away.
        let local_only: bool = transaction
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM device_clipboard_local_only_items
                                WHERE clipboard_item_id = ?1)",
                params![clipboard_item_id],
                |row| row.get(0),
            )
            .map_err(port_error)?;
        match effect {
            ClipboardEffect::Pin { pinned_at_ms } => {
                set_pin(&transaction, clipboard_item_id, true, *pinned_at_ms)?;
            }
            ClipboardEffect::Unpin => set_pin(&transaction, clipboard_item_id, false, 0)?,
            ClipboardEffect::Delete => delete_item(&transaction, clipboard_item_id)?,
            ClipboardEffect::Nothing => {}
        }
        if !local_only {
            insert_outbox_change(&transaction, change)?;
        }
        transaction.commit().map_err(port_error)?;
        drop(connection);
        if !local_only {
            self.outbox_changed();
        }
        Ok(!local_only)
    }

    /// Keep a copy made on this device that is not queued for the log. Writes
    /// nothing and returns false when a reset happened since `generation` was read.
    /// `staged` is published and removed as in
    /// [`capture_clipboard_copy`](Self::capture_clipboard_copy).
    pub fn capture_local_clipboard_copy(
        &self,
        generation: u64,
        item: &StoredClipboardItem,
        staged: Option<&StagedContentFile>,
    ) -> Result<bool, PortError> {
        let kept = (|| {
            let mut connection = self.lock()?;
            if self.reset_generation() != generation {
                return Ok(false);
            }
            // The row and its local-only marker are one transaction: a failure between
            // them would leave a row that cannot be pasted.
            let transaction = connection.transaction().map_err(port_error)?;
            insert_item(&transaction, item)?;
            transaction
                .execute(
                    "INSERT OR IGNORE INTO device_clipboard_local_only_items
                         (clipboard_item_id) VALUES (?1)",
                    params![item.clipboard_item_id],
                )
                .map_err(port_error)?;
            publish_staged(staged)?;
            if let Err(error) = transaction.commit() {
                if let Some((_, final_path)) = staged {
                    let _ = std::fs::remove_file(final_path);
                }
                return Err(port_error(error));
            }
            Ok(true)
        })();
        discard_staged_unless(staged, &kept);
        kept
    }

    /// Keep the household's history limit.
    pub fn set_clipboard_history_limit(
        &self,
        history_limit: ClipboardHistoryLimit,
    ) -> Result<(), PortError> {
        set_limit(&*self.lock()?, history_limit)
    }

    /// The household's history limit as the server last announced it.
    pub fn clipboard_history_limit(&self) -> Result<ClipboardHistoryLimit, PortError> {
        let name: Option<String> = self
            .lock()?
            .query_row(
                "SELECT history_limit FROM device_clipboard_history_limits
                 WHERE limit_scope = 'household'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        Ok(match name.as_deref() {
            Some("one_month") => ClipboardHistoryLimit::OneMonth,
            Some("one_year") => ClipboardHistoryLimit::OneYear,
            _ => ClipboardHistoryLimit::Forever,
        })
    }

    /// Remove the unpinned items kept on this device only that are older than the
    /// household's history limit. Returns how many went. The synced items are
    /// removed by the server's own deletions.
    pub fn prune_local_only_clipboard_items(&self, now_ms: i64) -> Result<usize, PortError> {
        let days: i64 = match self.clipboard_history_limit()? {
            ClipboardHistoryLimit::Forever => return Ok(0),
            ClipboardHistoryLimit::OneMonth => 30,
            ClipboardHistoryLimit::OneYear => 365,
        };
        self.lock()?
            .execute(
                "DELETE FROM device_clipboard_items
                 WHERE copied_at_ms < ?1
                   AND clipboard_item_id IN
                       (SELECT clipboard_item_id FROM device_clipboard_local_only_items)
                   AND clipboard_item_id NOT IN
                       (SELECT clipboard_item_id FROM device_clipboard_item_pins)",
                params![now_ms - days * 86_400_000],
            )
            .map_err(port_error)
    }

    /// The items copied on `own_device_id` whose bytes are kept here and not yet
    /// on the server.
    pub fn pending_clipboard_uploads(
        &self,
        own_device_id: &str,
    ) -> Result<Vec<StoredClipboardRow>, PortError> {
        let connection = self.lock()?;
        let sql = format!(
            "SELECT {ROW_COLUMNS} {ROW_FROM}
             WHERE i.source_device_id = ?1 AND c.local_file_name IS NOT NULL
               AND c.uploaded_at_ms IS NULL
               AND i.clipboard_item_id NOT IN
                   (SELECT clipboard_item_id FROM device_clipboard_local_only_items)
             {ROW_ORDER}"
        );
        let mut statement = connection.prepare(&sql).map_err(port_error)?;
        let rows = statement
            .query_map(params![own_device_id], read_row)
            .map_err(port_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(port_error)
    }

    /// Note that the bytes of an item reached the server.
    pub fn mark_clipboard_content_uploaded(
        &self,
        clipboard_item_id: &str,
        at_ms: i64,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "UPDATE device_clipboard_item_contents SET uploaded_at_ms = ?2
                 WHERE clipboard_item_id = ?1",
                params![clipboard_item_id, at_ms],
            )
            .map(|_| ())
            .map_err(port_error)
    }

    /// Keep the bytes of an item in the contents folder and note the file in its
    /// row. Written to a temp file and renamed, so a crash never leaves half a file.
    /// False when the item has no content row.
    ///
    /// `generation` is the reset generation read before the bytes were fetched. When a
    /// reset happened since, or the item is gone, no file is kept and this is false.
    pub fn keep_clipboard_content_bytes(
        &self,
        clipboard_item_id: &str,
        content_bytes: &[u8],
        generation: u64,
    ) -> Result<bool, PortError> {
        let (temp_path, final_path) = self.write_clipboard_temp_file(
            clipboard_item_id,
            &mut std::io::Cursor::new(content_bytes),
        )?;
        let kept = (|| {
            let connection = self.lock()?;
            // Resets bump the generation while holding this lock.
            if self.reset_generation() != generation {
                return Ok(false);
            }
            let changed = connection
                .execute(
                    "UPDATE device_clipboard_item_contents SET local_file_name = ?2
                     WHERE clipboard_item_id = ?1",
                    params![clipboard_item_id, clipboard_item_id],
                )
                .map_err(port_error)?;
            if changed == 0 {
                return Ok(false);
            }
            std::fs::rename(&temp_path, &final_path).map_err(io_error)?;
            Ok(true)
        })();
        if !matches!(kept, Ok(true)) {
            let _ = std::fs::remove_file(&temp_path);
        }
        kept
    }

    /// Write the bytes to a temp file of the contents folder. Returns the temp path
    /// and the path the file has once it is renamed into place.
    pub fn write_clipboard_temp_file(
        &self,
        clipboard_item_id: &str,
        content: &mut dyn std::io::Read,
    ) -> Result<(std::path::PathBuf, std::path::PathBuf), PortError> {
        if !is_token(clipboard_item_id) {
            return Err(PortError::other("clipboard content: not an id"));
        }
        create_private_dir_all(&self.clipboard_contents_folder).map_err(io_error)?;
        let temp_path = self
            .clipboard_contents_folder
            .join(format!("{clipboard_item_id}.{}.tmp", uuid::Uuid::new_v4()));
        let final_path = self.clipboard_contents_folder.join(clipboard_item_id);
        let written = (|| {
            let mut file = private_file(&temp_path)?;
            std::io::copy(content, &mut file)?;
            file.sync_all()
        })();
        if let Err(error) = written {
            let _ = std::fs::remove_file(&temp_path);
            return Err(io_error(error));
        }
        Ok((temp_path, final_path))
    }

    /// The path of a kept content file, when it is still there.
    pub fn clipboard_content_path(&self, local_file_name: &str) -> Option<std::path::PathBuf> {
        if !is_token(local_file_name) {
            return None;
        }
        let path = self.clipboard_contents_folder.join(local_file_name);
        path.is_file().then_some(path)
    }

    /// Remove the files of the contents folder that no row names, except those
    /// written in the last minute (a capture writes the file before its row).
    pub fn remove_orphan_clipboard_content_files(&self) {
        let Ok(entries) = std::fs::read_dir(&self.clipboard_contents_folder) else {
            return;
        };
        let lookup = |sql: &str| -> Option<std::collections::HashSet<String>> {
            let connection = self.lock().ok()?;
            let mut statement = connection.prepare(sql).ok()?;
            let names = statement
                .query_map([], |row| row.get::<_, String>(0))
                .ok()?;
            names.collect::<Result<_, _>>().ok()
        };
        // Without the lists, every file would look orphaned: stop.
        let Some(kept) = lookup(
            "SELECT local_file_name FROM device_clipboard_item_contents
             WHERE local_file_name IS NOT NULL",
        ) else {
            return;
        };
        let Some(item_ids) = lookup("SELECT clipboard_item_id FROM device_clipboard_items") else {
            return;
        };
        // Copies made for pasting or opening sit in a folder per item.
        for subfolder in PER_ITEM_FOLDERS {
            let Ok(folders) = std::fs::read_dir(self.clipboard_contents_folder.join(subfolder))
            else {
                continue;
            };
            for folder in folders.flatten() {
                let name = folder.file_name().to_string_lossy().into_owned();
                if !item_ids.contains(&name) {
                    let _ = std::fs::remove_dir_all(folder.path());
                }
            }
        }
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let recent = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_none_or(|age| age < std::time::Duration::from_secs(60));
            if !recent && !kept.contains(&name) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    /// Remove every content file. The rows go with the sync state.
    pub(super) fn remove_clipboard_content_files(&self) {
        match std::fs::remove_dir_all(&self.clipboard_contents_folder) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => eprintln!("heem: clipboard contents: {error}"),
        }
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
        let columns = ROW_COLUMNS;
        let from = ROW_FROM;
        let order = ROW_ORDER;
        let query = query.map(str::trim).filter(|query| !query.is_empty());
        let (sql, argument) = match query {
            None => (format!("SELECT {columns} {from} {order} LIMIT ?1"), None),
            Some(query) if query.chars().count() >= 3 => (
                format!(
                    "SELECT {columns} {from}
                     JOIN device_clipboard_item_texts t ON t.rowid = i.rowid
                     WHERE device_clipboard_item_texts MATCH ?2
                     {order} LIMIT ?1"
                ),
                Some(match_phrase(query)),
            ),
            Some(query) => (
                format!(
                    "SELECT {columns} {from}
                     WHERE i.plain_text LIKE ?2 ESCAPE '\\'
                     {order} LIMIT ?1"
                ),
                Some(like_pattern(query)),
            ),
        };
        let mut statement = connection.prepare(&sql).map_err(port_error)?;
        let rows = match &argument {
            None => statement.query_map(params![limit], read_row),
            Some(argument) => statement.query_map(params![limit, argument], read_row),
        }
        .map_err(port_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(port_error)
    }

    /// One item by its id, with its pin.
    pub fn clipboard_item(
        &self,
        clipboard_item_id: &str,
    ) -> Result<Option<StoredClipboardRow>, PortError> {
        let sql = format!("SELECT {ROW_COLUMNS} {ROW_FROM} WHERE i.clipboard_item_id = ?1");
        self.lock()?
            .query_row(&sql, params![clipboard_item_id], read_row)
            .optional()
            .map_err(port_error)
    }
}
