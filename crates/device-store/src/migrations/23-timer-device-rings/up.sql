-- An occurrence of a timer or alarm that rings on this device now: it was
-- rung here and nobody has stopped, snoozed or moved it on. The page reads it
-- as "ringing", and a stop or snooze names `due_at`.
CREATE TABLE timer_device_rings (
    -- The timer that rings. At most one ring each.
    timer_id TEXT PRIMARY KEY NOT NULL REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- The occurrence that rings: the time it was due, in milliseconds since 1970.
    due_at INTEGER NOT NULL,
    -- When this device rang it, in milliseconds since 1970.
    rang_at INTEGER NOT NULL
);
