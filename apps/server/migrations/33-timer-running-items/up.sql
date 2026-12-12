-- The "being worked on" notification of a running timer.

CREATE TABLE timer_running_items (
    -- The timer (no foreign key: the row outlives a cancelled timer until its item is removed).
    timer_id TEXT PRIMARY KEY,
    -- The notification that shows the running timer.
    notification_id TEXT NOT NULL UNIQUE,
    -- When the item was posted, in milliseconds since 1970.
    posted_at INTEGER NOT NULL
);
