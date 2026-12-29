-- How often the launcher's actions were run, one row per action and day. The
-- launcher orders its list by these uses. Kept on the device and NOT emptied
-- with the synced state at sign-out: it is the device's own, like shortcuts.
-- Rows older than 90 days are deleted when the scores are read.

CREATE TABLE launcher_action_use_days (
    -- The named command of the launcher, such as `open_settings`.
    action_name TEXT NOT NULL,
    -- The local day of the uses, as YYYY-MM-DD.
    use_day TEXT NOT NULL,
    -- How often the action was run that day.
    use_count INTEGER NOT NULL CHECK (use_count > 0),
    PRIMARY KEY (action_name, use_day)
) WITHOUT ROWID;
