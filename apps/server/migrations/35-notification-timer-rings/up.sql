-- The timer occurrence a ring notification is for.

CREATE TABLE notification_timer_rings (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE,
    -- The timer that rang.
    timer_id TEXT NOT NULL,
    -- The occurrence it rang for: the time the timer was due, in milliseconds since 1970.
    due_at INTEGER NOT NULL
);
