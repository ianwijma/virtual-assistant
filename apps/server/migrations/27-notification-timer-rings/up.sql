-- The timer a ring notification is for. A notification that is not the ring of
-- a timer has no row.
CREATE TABLE notification_timer_rings (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE,
    -- The timer that rang.
    timer_id TEXT NOT NULL,
    -- The due time the timer rang for, in milliseconds since 1970.
    due_at INTEGER NOT NULL
);
