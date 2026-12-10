-- Which occurrence a ring was for, and the occurrences devices rang from their own copy.

-- The occurrence a server ring was sent for: the time the timer was due, in
-- milliseconds since 1970. A timer and its due time name one occurrence.
ALTER TABLE timer_rings ADD COLUMN due_at INTEGER NOT NULL DEFAULT 0;

-- When the ring's notification was settled (acknowledged, or settled by a
-- device's report or a stop), in milliseconds since 1970. NULL while it is
-- open. The row stays after settling, so its occurrence stays known.
ALTER TABLE timer_rings ADD COLUMN settled_at INTEGER NULL;

-- An occurrence of a timer that a device rang from its own copy and reported.
CREATE TABLE timer_device_rings (
    -- The timer that rang.
    timer_id TEXT NOT NULL REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- The occurrence it rang for: the time the timer was due, in milliseconds since 1970.
    due_at INTEGER NOT NULL,
    -- The device that rang it.
    device_id TEXT NOT NULL,
    -- When the device rang it, in milliseconds since 1970.
    rang_at INTEGER NOT NULL,
    PRIMARY KEY (timer_id, due_at, device_id)
);
