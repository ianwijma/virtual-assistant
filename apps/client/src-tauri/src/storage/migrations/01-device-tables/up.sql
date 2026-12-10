-- A log id is stored as text: `household` or `person:<id>`, as on the server.

-- One row per change waiting in the outbox, in the order it was added.
-- A change id added twice makes a second row.
CREATE TABLE outbox_changes (
    outbox_position INTEGER PRIMARY KEY AUTOINCREMENT,
    change_id TEXT NOT NULL,
    log_id TEXT NOT NULL,
    record_key TEXT,
    based_on_version INTEGER,
    event_kind TEXT NOT NULL,
    event_fields_json TEXT NOT NULL
);

CREATE INDEX outbox_changes_by_change_id ON outbox_changes (change_id);

-- One row per log: how far the device has stored it.
CREATE TABLE log_read_positions (
    log_id TEXT PRIMARY KEY NOT NULL,
    stored_up_to_seq INTEGER NOT NULL
) WITHOUT ROWID;

-- One row per saved event of a log.
CREATE TABLE saved_log_events (
    log_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    event_kind TEXT NOT NULL,
    record_key TEXT,
    by_person_id TEXT,
    stored_at_ms INTEGER NOT NULL,
    event_fields_json TEXT NOT NULL,
    PRIMARY KEY (log_id, seq)
) WITHOUT ROWID;

-- The kept sign-in: at most one row.
CREATE TABLE kept_sign_in (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    server_address TEXT NOT NULL,
    server_key_fingerprint TEXT,
    credential TEXT NOT NULL
);

-- The last page location the UI reported: at most one row.
CREATE TABLE last_page (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    page_location TEXT NOT NULL
);
