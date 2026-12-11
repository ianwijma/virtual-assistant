-- The timers, alarms and reminders a device holds: its copy of the synced ones,
-- and the ones it set itself that the server has not answered yet.

CREATE TABLE device_timers (
    -- The timer's opaque id: the real one, or a temporary one until the server answers.
    timer_id TEXT PRIMARY KEY NOT NULL,
    -- A countdown, an alarm or a reminder.
    timer_kind TEXT NOT NULL CHECK (timer_kind IN ('timer', 'alarm', 'reminder')),
    -- What the timer is called.
    label TEXT NOT NULL DEFAULT '',
    -- The person it belongs to. Null: the household.
    owner_person_id TEXT,
    -- The person who set it. Null when nobody was recognised.
    set_by_person_id TEXT,
    -- The device it was set on.
    set_on_device_id TEXT NOT NULL,
    -- The device that rings. Null: the device it was set on.
    ring_on_device_id TEXT,
    -- The length of a countdown, in milliseconds.
    duration_ms INTEGER,
    -- The time of day of an alarm or reminder, in minutes after midnight.
    minute_of_day INTEGER CHECK (minute_of_day BETWEEN 0 AND 1439),
    -- Where the timer is in its life.
    timer_state TEXT NOT NULL CHECK (timer_state IN ('running', 'paused', 'ringing', 'done')),
    -- When it rings next, in milliseconds since 1970. Null while paused.
    next_due_at_ms INTEGER,
    -- The time left while it is paused.
    remaining_ms INTEGER,
    -- The due this device already rang itself, so the ring is not repeated.
    rang_here_for_due_at_ms INTEGER,
    -- The position in the log of the last event about the timer. 0 while not yet sent.
    timer_version INTEGER NOT NULL,
    -- When it was set, in milliseconds since 1970.
    created_at_ms INTEGER NOT NULL
);

CREATE TABLE device_timer_repeat_days (
    -- A new id carries the days along.
    timer_id TEXT NOT NULL REFERENCES device_timers (timer_id) ON DELETE CASCADE ON UPDATE CASCADE,
    -- The weekday it repeats on, 0 to 6.
    weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6),
    PRIMARY KEY (timer_id, weekday)
);
