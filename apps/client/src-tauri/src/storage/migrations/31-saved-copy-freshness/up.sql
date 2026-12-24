-- When the saved copy was last up to date: at most one row.
CREATE TABLE saved_copy_freshness (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    up_to_date_at_ms INTEGER NOT NULL
);

-- The outbox keeps when each change was made. The table is made again, so the
-- changes that waited are dropped. A timer a dropped cancel hid comes back.
UPDATE timers SET cancel_pending_change_id = NULL;

DROP TABLE outbox_changes;

-- One row per change waiting in the outbox, in the order it was added.
-- A change id added twice makes a second row.
CREATE TABLE outbox_changes (
    outbox_position INTEGER PRIMARY KEY AUTOINCREMENT,
    change_id TEXT NOT NULL,
    log_id TEXT NOT NULL,
    record_key TEXT,
    based_on_version INTEGER,
    event_kind TEXT NOT NULL,
    event_fields_json TEXT NOT NULL,
    made_at_ms INTEGER NOT NULL
);

CREATE INDEX outbox_changes_by_change_id ON outbox_changes (change_id);
