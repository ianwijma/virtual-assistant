-- The clipboard: what people copied, kept per person, with pins, sends and a search index.

CREATE TABLE clipboard_items (
    -- The item's opaque id, made by the device that copied it.
    clipboard_item_id TEXT PRIMARY KEY,
    -- The person whose private history holds the item.
    person_id TEXT NOT NULL,
    -- text: only the text. html: the text and its cleaned html. image, file: see clipboard_item_contents.
    content_kind TEXT NOT NULL CHECK (content_kind IN ('text', 'html', 'image', 'file')),
    -- The copied text. For html, the text without its tags.
    plain_text TEXT NOT NULL,
    -- The html, cleaned of scripts and remote resources. Null for text.
    cleaned_html TEXT,
    -- The app it was copied from, when known.
    source_app_name TEXT,
    -- The device it was copied on.
    source_device_id TEXT NOT NULL,
    -- When it was copied, in milliseconds since 1970.
    copied_at INTEGER NOT NULL,
    -- The text came from a password manager.
    from_password_manager INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX clipboard_items_person_copied ON clipboard_items (person_id, copied_at);

-- A pinned item is kept when old history is removed.
CREATE TABLE clipboard_item_pins (
    clipboard_item_id TEXT PRIMARY KEY REFERENCES clipboard_items (clipboard_item_id) ON DELETE CASCADE,
    -- When it was pinned, in milliseconds since 1970.
    pinned_at INTEGER NOT NULL
);

-- An item sent to another device of the person.
CREATE TABLE clipboard_item_sends (
    clipboard_item_id TEXT NOT NULL REFERENCES clipboard_items (clipboard_item_id) ON DELETE CASCADE,
    -- The device it was sent to.
    to_device_id TEXT NOT NULL,
    -- When it was sent, in milliseconds since 1970.
    sent_at INTEGER NOT NULL,
    PRIMARY KEY (clipboard_item_id, to_device_id, sent_at)
);

-- How long unpinned history is kept. One row for the household; a row per person fits later.
CREATE TABLE clipboard_history_limits (
    -- 'household', and later 'person:<id>'.
    limit_scope TEXT PRIMARY KEY,
    history_limit TEXT NOT NULL CHECK (history_limit IN ('forever', 'one_month', 'one_year')),
    -- When it was set, in milliseconds since 1970.
    changed_at INTEGER NOT NULL
);

-- The search index over the copied text. Three-letter pieces, so any part of a word is found.
CREATE VIRTUAL TABLE clipboard_item_texts USING fts5(
    plain_text,
    content = 'clipboard_items',
    content_rowid = 'rowid',
    tokenize = 'trigram'
);

CREATE TRIGGER clipboard_items_text_added AFTER INSERT ON clipboard_items BEGIN
    INSERT INTO clipboard_item_texts (rowid, plain_text) VALUES (new.rowid, new.plain_text);
END;

CREATE TRIGGER clipboard_items_text_removed AFTER DELETE ON clipboard_items BEGIN
    INSERT INTO clipboard_item_texts (clipboard_item_texts, rowid, plain_text)
    VALUES ('delete', old.rowid, old.plain_text);
END;

CREATE TRIGGER clipboard_items_text_changed AFTER UPDATE ON clipboard_items BEGIN
    INSERT INTO clipboard_item_texts (clipboard_item_texts, rowid, plain_text)
    VALUES ('delete', old.rowid, old.plain_text);
    INSERT INTO clipboard_item_texts (rowid, plain_text) VALUES (new.rowid, new.plain_text);
END;
