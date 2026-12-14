-- The copy history a device holds: what was copied on the person's devices, and
-- what was sent here. Tables are modular: a pin has a table of its own.

CREATE TABLE device_clipboard_items (
    -- The item's opaque id, made by the device that copied it.
    clipboard_item_id TEXT PRIMARY KEY NOT NULL,
    -- `text` or `html`.
    content_kind TEXT NOT NULL CHECK (content_kind IN ('text', 'html')),
    -- The text. For html, the text of the page without its tags.
    plain_text TEXT NOT NULL,
    -- The html, cleaned of scripts and remote resources. Only for `html`.
    cleaned_html TEXT,
    -- The name of the app it was copied from, when known.
    source_app_name TEXT,
    -- The device it was copied on.
    source_device_id TEXT NOT NULL,
    -- When it was copied, in milliseconds since 1970.
    copied_at_ms INTEGER NOT NULL,
    -- The text came from a password manager.
    from_password_manager INTEGER NOT NULL DEFAULT 0,
    -- When another device sent it here, in milliseconds since 1970. Null: not sent here.
    arrived_at_ms INTEGER
);

CREATE INDEX device_clipboard_items_by_copied_at ON device_clipboard_items (copied_at_ms);

CREATE TABLE device_clipboard_item_pins (
    clipboard_item_id TEXT PRIMARY KEY NOT NULL
        REFERENCES device_clipboard_items (clipboard_item_id) ON DELETE CASCADE,
    -- When it was pinned, in milliseconds since 1970.
    pinned_at_ms INTEGER NOT NULL
);

-- The trigram index of the text, for words in the middle of a word too.
-- How far the device has taken each log's saved events into the copy history.
-- Emptied with the history, so a new sign-in folds from the start.
CREATE TABLE device_clipboard_applied_positions (
    -- The log, stored as text: `household` or `person:<id>`.
    log_key TEXT PRIMARY KEY NOT NULL,
    -- The seq of the last event of that log taken into the history.
    applied_seq INTEGER NOT NULL
);

CREATE VIRTUAL TABLE device_clipboard_item_texts USING fts5(
    plain_text,
    content = 'device_clipboard_items',
    content_rowid = 'rowid',
    tokenize = 'trigram'
);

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
