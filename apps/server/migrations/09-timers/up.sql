-- The timers, alarms and reminders that are set, so they survive a restart.

-- The kinds a timer can have. A new kind is a new row, not a new CHECK.
CREATE TABLE timer_kinds (
    timer_kind TEXT PRIMARY KEY
);

INSERT INTO timer_kinds (timer_kind) VALUES ('timer'), ('alarm'), ('reminder');

CREATE TABLE timers (
    -- The timer's opaque id, made by the server.
    timer_id TEXT PRIMARY KEY,
    timer_kind TEXT NOT NULL REFERENCES timer_kinds (timer_kind),
    -- What it is called. May be empty.
    label TEXT NOT NULL DEFAULT '',
    -- The person who set it. Null when nobody was recognised.
    set_by_person_id TEXT,
    -- The device it was set on.
    set_on_device_id TEXT NOT NULL,
    -- The device it rings on. Null for a reminder.
    ring_on_device_id TEXT,
    -- How long a timer counts down, in milliseconds.
    duration_ms INTEGER,
    -- The local time of an alarm or reminder, in minutes since midnight.
    minute_of_day INTEGER CHECK (minute_of_day BETWEEN 0 AND 1439),
    timer_state TEXT NOT NULL CHECK (timer_state IN ('running', 'ringing', 'done')),
    -- When it rings next, in milliseconds since 1970. Null when it will not ring again.
    next_due_at INTEGER,
    -- When it was set, in milliseconds since 1970.
    created_at INTEGER NOT NULL
);

CREATE INDEX timers_by_next_due_at ON timers (next_due_at);

-- A weekday an alarm or reminder repeats on. Without a row it does not repeat.
CREATE TABLE timer_repeat_days (
    timer_id TEXT NOT NULL REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- 0 is Monday, 6 is Sunday.
    weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6),
    PRIMARY KEY (timer_id, weekday)
);

-- A ring that was sent: the notification that carried it.
CREATE TABLE timer_rings (
    notification_id TEXT PRIMARY KEY,
    timer_id TEXT NOT NULL REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- The device it was sent to. Null when it went to a person.
    device_id TEXT,
    -- When it rang, in milliseconds since 1970.
    rang_at INTEGER NOT NULL
);

CREATE INDEX timer_rings_by_timer_id ON timer_rings (timer_id);
