-- How far the device has taken each log's saved events into its timer copy.
-- Kept with the timer rows and emptied with them, so a reset or a new server
-- applies its events from the start again.

CREATE TABLE timer_applied_positions (
    -- The log, stored as text: `household` or `person:<id>`, as in `log_read_positions`.
    log_key TEXT PRIMARY KEY NOT NULL,
    -- The seq of the last event of that log taken into the timer copy.
    applied_seq INTEGER NOT NULL
);
