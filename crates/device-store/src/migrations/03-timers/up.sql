-- The timers, alarms and reminders a device holds, and the weekdays they repeat on.

CREATE TABLE timers (
    -- The timer's opaque id.
    timer_id TEXT PRIMARY KEY NOT NULL,
    -- What was set.
    timer_kind TEXT NOT NULL CHECK (timer_kind IN ('timer', 'alarm', 'reminder')),
    -- What the person called it. Empty when unnamed.
    label TEXT NOT NULL DEFAULT '',
    -- The person who set it. Null when nobody was recognised.
    set_by_person_id TEXT,
    -- The device it was set on.
    set_on_device_id TEXT NOT NULL,
    -- The device that rings it. Null: the device it was set on, or none for a reminder.
    ring_on_device_id TEXT,
    -- How long a timer runs, in milliseconds. Null for an alarm or a reminder.
    duration_ms INTEGER,
    -- The wall-clock minute an alarm or reminder is due, 0 to 1439. Null for a timer.
    minute_of_day INTEGER,
    -- When a timer was started, in milliseconds since 1970.
    started_at INTEGER,
    -- The next occurrence, in milliseconds since 1970. Null when it is finished.
    next_due_at INTEGER,
    -- Where the timer is.
    timer_state TEXT NOT NULL CHECK (timer_state IN ('running', 'ringing', 'done')),
    -- The occurrence this device last rang, or saw rung or stopped, by the moment it was due.
    last_rang_due_at INTEGER,
    -- The position in the log of the last event about the timer.
    version INTEGER NOT NULL
);

CREATE TABLE timer_repeat_days (
    timer_id TEXT NOT NULL REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- A weekday it repeats on: 0 is Monday, 6 is Sunday.
    weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6),
    PRIMARY KEY (timer_id, weekday)
);
