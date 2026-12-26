-- The changes of this device the server refused, until the person chooses: one
-- row per record.
CREATE TABLE refused_changes (
    record_key TEXT PRIMARY KEY NOT NULL,
    log_id TEXT NOT NULL,
    -- The newest refused change of the record. The page names the row by it.
    change_id TEXT NOT NULL UNIQUE,
    -- The name of the record as the person knew it. Null: not known.
    record_name TEXT,
    -- The person removed the record. Then there are no own fields.
    own_removed INTEGER NOT NULL,
    -- The person's own value: the newest of each field they wrote or chose.
    own_fields_json TEXT NOT NULL,
    refused_at_ms INTEGER NOT NULL,
    refusal TEXT NOT NULL CHECK (refusal IN ('changed_first', 'not_allowed', 'not_possible')),
    -- The value that stands. Null: the record was removed, or the person may not see it.
    standing_fields_json TEXT,
    -- The version of the record that stands. Set only for `changed_first`.
    standing_version INTEGER,
    CHECK (refusal = 'changed_first' OR standing_fields_json IS NULL)
);

-- The saved events of one record, for its refused change and to rebuild a timer.
CREATE INDEX saved_log_events_by_record ON saved_log_events (log_id, record_key);
