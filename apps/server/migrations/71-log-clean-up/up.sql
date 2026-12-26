-- What the hourly clean-up of the logs needs: two indexes, and the time it ran last.

-- For each setting change that is deleted, the undo that points at it is looked for.
CREATE INDEX setting_changes_undoes ON setting_changes (undoes_setting_change_id);

-- The old decisions of every device are looked for by their time.
CREATE INDEX summoning_decisions_decided_at ON summoning_decisions (decided_at);

-- When the clean-up last ran with a clock it believed. At most one row. A clock that is
-- far ahead of it is wrong, or the server was off for long: nothing is deleted for a day.
-- No row: the clean-up never ran with a clock it believed.
CREATE TABLE log_clean_up_last_pass (
    last_pass_id INTEGER PRIMARY KEY CHECK (last_pass_id = 1),
    -- In milliseconds since 1970.
    passed_at INTEGER NOT NULL
);
