-- The changes of this device the server refused, until the person chooses: one
-- row per record, with the person's newest value.
CREATE TABLE refused_changes (
    change_id TEXT PRIMARY KEY NOT NULL,
    log_id TEXT NOT NULL,
    record_key TEXT NOT NULL UNIQUE,
    event_kind TEXT NOT NULL,
    -- The person's own value: the fields of the change as they were sent.
    event_fields_json TEXT NOT NULL,
    -- The version of the record the person saw. Null: the change made the record.
    based_on_version INTEGER,
    refused_at_ms INTEGER NOT NULL,
    refusal TEXT NOT NULL CHECK (refusal IN ('changed_first', 'not_allowed', 'not_possible')),
    -- The value that stands. Null: the record was removed, or the person may not see it.
    standing_fields_json TEXT,
    -- The version of the record that stands. Set only for `changed_first`.
    standing_version INTEGER,
    CHECK (refusal = 'changed_first' OR standing_fields_json IS NULL)
);
