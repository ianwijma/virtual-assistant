-- A timer can be paused: a paused state, and the time left while it is paused.

-- SQLite cannot change a CHECK in place, so `timers` is rebuilt. The tables that
-- point at it are copied aside and dropped first (a drop with foreign keys on
-- would delete their rows), then made again as they were and filled back.
CREATE TABLE timers_saved AS SELECT * FROM timers;
CREATE TABLE timer_repeat_days_saved AS SELECT * FROM timer_repeat_days;
CREATE TABLE timer_rings_saved AS SELECT * FROM timer_rings;
CREATE TABLE timer_device_rings_saved AS SELECT * FROM timer_device_rings;

DROP TABLE timer_device_rings;
DROP TABLE timer_rings;
DROP TABLE timer_repeat_days;
DROP TABLE timers;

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
    timer_state TEXT NOT NULL CHECK (timer_state IN ('running', 'paused', 'ringing', 'done')),
    -- When it rings next, in milliseconds since 1970. Null when it will not ring again,
    -- and while it is paused.
    next_due_at INTEGER,
    -- The time left while the timer is paused, in milliseconds. Null otherwise.
    remaining_ms INTEGER,
    -- 1 when the timer is done because a device rang it from its own copy and
    -- nobody stopped it. Only then does a done timer take "+1 minute" or "Restart".
    finished_by_device_ring INTEGER NOT NULL DEFAULT 0 CHECK (finished_by_device_ring IN (0, 1)),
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
    rang_at INTEGER NOT NULL,
    -- The occurrence the ring was sent for: the time the timer was due, in milliseconds since 1970.
    due_at INTEGER NOT NULL DEFAULT 0,
    -- When the ring's notification was settled, in milliseconds since 1970. Null while open.
    settled_at INTEGER NULL
);

CREATE INDEX timer_rings_by_timer_id ON timer_rings (timer_id);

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

INSERT INTO timers (timer_id, timer_kind, label, set_by_person_id, set_on_device_id,
                    ring_on_device_id, duration_ms, minute_of_day, timer_state,
                    next_due_at, created_at)
    SELECT timer_id, timer_kind, label, set_by_person_id, set_on_device_id,
           ring_on_device_id, duration_ms, minute_of_day, timer_state,
           next_due_at, created_at
    FROM timers_saved;
INSERT INTO timer_repeat_days (timer_id, weekday)
    SELECT timer_id, weekday FROM timer_repeat_days_saved;
INSERT INTO timer_rings (notification_id, timer_id, device_id, rang_at, due_at, settled_at)
    SELECT notification_id, timer_id, device_id, rang_at, due_at, settled_at
    FROM timer_rings_saved;
INSERT INTO timer_device_rings (timer_id, due_at, device_id, rang_at)
    SELECT timer_id, due_at, device_id, rang_at FROM timer_device_rings_saved;

DROP TABLE timer_device_rings_saved;
DROP TABLE timer_rings_saved;
DROP TABLE timer_repeat_days_saved;
DROP TABLE timers_saved;
