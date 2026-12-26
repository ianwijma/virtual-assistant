-- Indexes for the hourly clean-up of the logs.

-- For each setting change that is deleted, the undo that points at it is looked for.
CREATE INDEX setting_changes_undoes ON setting_changes (undoes_setting_change_id);

-- The old decisions of every device are looked for by their time.
CREATE INDEX summoning_decisions_decided_at ON summoning_decisions (decided_at);
