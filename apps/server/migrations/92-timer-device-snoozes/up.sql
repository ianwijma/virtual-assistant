-- A snooze that a web app keeps itself (decision 2770). When the web app does not say
-- that it rings again at the end of it, the server rings the other devices.
--
-- A row goes when the snooze is over: the web app rang again, a person stopped the
-- occurrence, the timer changed, a newer occurrence rang, or the other devices were rung.
CREATE TABLE timer_device_snoozes (
    -- The timer that is snoozed.
    timer_id TEXT NOT NULL REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- The occurrence that is snoozed: the time the timer was due, in milliseconds since 1970.
    due_at INTEGER NOT NULL,
    -- The device that keeps the snooze.
    device_id TEXT NOT NULL,
    -- When it rings again, in milliseconds since 1970.
    snoozed_until INTEGER NOT NULL,
    -- When the server heard of the snooze, in milliseconds since 1970. It may be after the
    -- end: the web app was away. It then gets its time to ring again from this moment.
    heard_at INTEGER NOT NULL,
    PRIMARY KEY (timer_id, due_at, device_id)
);
