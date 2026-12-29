-- Images and files in the copy history, the household's history limit, and the
-- rows kept on this device only.
--
-- `content_kind` now also allows `image` and `file`. SQLite cannot change a
-- CHECK, so the items table is rebuilt, with its pins, its text index and its
-- triggers. The rows and their rowids are kept.

CREATE TABLE device_clipboard_items_rebuilt (
    clipboard_item_id TEXT PRIMARY KEY NOT NULL,
    content_kind TEXT NOT NULL CHECK (content_kind IN ('text', 'html', 'image', 'file')),
    plain_text TEXT NOT NULL,
    cleaned_html TEXT,
    source_app_name TEXT,
    source_device_id TEXT NOT NULL,
    copied_at_ms INTEGER NOT NULL,
    from_password_manager INTEGER NOT NULL DEFAULT 0,
    arrived_at_ms INTEGER
);

INSERT INTO device_clipboard_items_rebuilt
    (rowid, clipboard_item_id, content_kind, plain_text, cleaned_html, source_app_name,
     source_device_id, copied_at_ms, from_password_manager, arrived_at_ms)
SELECT rowid, clipboard_item_id, content_kind, plain_text, cleaned_html, source_app_name,
       source_device_id, copied_at_ms, from_password_manager, arrived_at_ms
FROM device_clipboard_items;

CREATE TABLE device_clipboard_item_pins_rebuilt (
    clipboard_item_id TEXT PRIMARY KEY NOT NULL
        REFERENCES device_clipboard_items_rebuilt (clipboard_item_id) ON DELETE CASCADE,
    pinned_at_ms INTEGER NOT NULL
);

INSERT INTO device_clipboard_item_pins_rebuilt SELECT clipboard_item_id, pinned_at_ms
FROM device_clipboard_item_pins;

DROP TRIGGER device_clipboard_items_text_added;
DROP TRIGGER device_clipboard_items_text_removed;
DROP TRIGGER device_clipboard_items_text_changed;
DROP TABLE device_clipboard_item_texts;
DROP TABLE device_clipboard_item_pins;
DROP TABLE device_clipboard_items;

ALTER TABLE device_clipboard_items_rebuilt RENAME TO device_clipboard_items;
ALTER TABLE device_clipboard_item_pins_rebuilt RENAME TO device_clipboard_item_pins;

CREATE INDEX device_clipboard_items_by_copied_at ON device_clipboard_items (copied_at_ms);

CREATE VIRTUAL TABLE device_clipboard_item_texts USING fts5(
    plain_text,
    content = 'device_clipboard_items',
    content_rowid = 'rowid',
    tokenize = 'trigram'
);

INSERT INTO device_clipboard_item_texts (device_clipboard_item_texts) VALUES ('rebuild');

CREATE TRIGGER device_clipboard_items_text_added AFTER INSERT ON device_clipboard_items
BEGIN
    INSERT INTO device_clipboard_item_texts (rowid, plain_text) VALUES (new.rowid, new.plain_text);
END;

CREATE TRIGGER device_clipboard_items_text_removed AFTER DELETE ON device_clipboard_items
BEGIN
    INSERT INTO device_clipboard_item_texts (device_clipboard_item_texts, rowid, plain_text)
    VALUES ('delete', old.rowid, old.plain_text);
END;

CREATE TRIGGER device_clipboard_items_text_changed AFTER UPDATE OF plain_text ON device_clipboard_items
BEGIN
    INSERT INTO device_clipboard_item_texts (device_clipboard_item_texts, rowid, plain_text)
    VALUES ('delete', old.rowid, old.plain_text);
    INSERT INTO device_clipboard_item_texts (rowid, plain_text) VALUES (new.rowid, new.plain_text);
END;

-- The bytes of an image or file item. The bytes are a private file in the
-- `clipboard_contents` folder next to the database, named by the item id.
CREATE TABLE device_clipboard_item_contents (
    clipboard_item_id TEXT PRIMARY KEY NOT NULL
        REFERENCES device_clipboard_items (clipboard_item_id) ON DELETE CASCADE,
    -- The media type of the bytes, such as `image/png`.
    media_type TEXT NOT NULL,
    -- The file's name. Null for an image.
    file_name TEXT,
    size_bytes INTEGER NOT NULL,
    -- The SHA-256 of the bytes, in lower-case hex.
    content_sha256 TEXT NOT NULL,
    -- The file in the folder. Null: the bytes are not on this device yet.
    local_file_name TEXT,
    -- When the bytes reached the server, in milliseconds since 1970. Null: not yet.
    uploaded_at_ms INTEGER
);

-- The household's history limit, as the server last announced it. One row per
-- scope; the household is the only scope for now.
CREATE TABLE device_clipboard_history_limits (
    limit_scope TEXT PRIMARY KEY NOT NULL,
    -- `forever`, `one_month` or `one_year`.
    history_limit TEXT NOT NULL
);

-- Items copied on this device that are not synced: oversized text or content,
-- and copies from a password manager. The device prunes them by the limit.
CREATE TABLE device_clipboard_local_only_items (
    clipboard_item_id TEXT PRIMARY KEY NOT NULL
        REFERENCES device_clipboard_items (clipboard_item_id) ON DELETE CASCADE
);
