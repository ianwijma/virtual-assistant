-- A timer or alarm the person snoozed on this device. It rings again at
-- `snoozed_until`, also while the server cannot be reached.
CREATE TABLE timer_snoozes (
    -- The timer that was snoozed. At most one snooze each.
    timer_id TEXT PRIMARY KEY NOT NULL REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- The occurrence that was snoozed: the time it was due, in milliseconds since 1970.
    due_at INTEGER NOT NULL,
    -- When it rings again, in milliseconds since 1970.
    snoozed_until INTEGER NOT NULL
);
