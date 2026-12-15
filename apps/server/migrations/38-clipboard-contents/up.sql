-- The bytes of an image or file copy. The row is written with the copy; the bytes arrive
-- later, from a device, over HTTP.

CREATE TABLE clipboard_item_contents (
    clipboard_item_id TEXT PRIMARY KEY REFERENCES clipboard_items (clipboard_item_id) ON DELETE CASCADE,
    -- The media type of the bytes, such as image/png.
    media_type TEXT NOT NULL,
    -- The file's name. Null for an image.
    file_name TEXT,
    -- The size the device announced, in bytes.
    size_bytes INTEGER NOT NULL,
    -- The SHA-256 of the bytes, in lower-case hex.
    content_sha256 TEXT NOT NULL,
    -- The name of the file in the clipboard folder of the data folder. Null until uploaded.
    stored_file_name TEXT,
    -- When the bytes arrived, in milliseconds since 1970. Null until uploaded.
    uploaded_at INTEGER
);
