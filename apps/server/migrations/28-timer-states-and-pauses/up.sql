-- A timer can be paused, and every timer change is an event. This migration gives
-- the states a table of their own, keeps the time left of a paused timer, records the
-- due time of a ring, and remembers the temporary ids devices gave their timers.

-- The states a timer can be in. A new state is a new row, not a new CHECK.
CREATE TABLE timer_states (
    timer_state TEXT PRIMARY KEY
);

INSERT INTO timer_states (timer_state) VALUES ('running'), ('paused'), ('ringing'), ('done');

-- SQLite cannot change a CHECK, so `timers` is rebuilt (the steps of the SQLite manual,
-- "Making other kinds of table schema changes"). Foreign keys are on and cannot be
-- switched off inside a migration, so the two tables that point at `timers` are copied
-- aside, dropped, and made again after it.
CREATE TABLE timer_repeat_days_kept AS SELECT timer_id, weekday FROM timer_repeat_days;
CREATE TABLE timer_rings_kept AS
    SELECT notification_id, timer_id, device_id, rang_at FROM timer_rings;

DROP TABLE timer_repeat_days;
DROP TABLE timer_rings;

CREATE TABLE timers_rebuilt (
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
    timer_state TEXT NOT NULL REFERENCES timer_states (timer_state),
    -- When it rings next, in milliseconds since 1970. Null when it will not ring again,
    -- and while it is paused.
    next_due_at INTEGER,
    -- The time left of a paused timer, in milliseconds. Null otherwise.
    remaining_ms INTEGER,
    -- When it was set, in milliseconds since 1970.
    created_at INTEGER NOT NULL
);

INSERT INTO timers_rebuilt (
    timer_id, timer_kind, label, set_by_person_id, set_on_device_id, ring_on_device_id,
    duration_ms, minute_of_day, timer_state, next_due_at, remaining_ms, created_at
)
SELECT
    timer_id, timer_kind, label, set_by_person_id, set_on_device_id, ring_on_device_id,
    duration_ms, minute_of_day, timer_state, next_due_at, NULL, created_at
FROM timers;

DROP TABLE timers;
ALTER TABLE timers_rebuilt RENAME TO timers;

CREATE INDEX timers_by_next_due_at ON timers (next_due_at);

-- A weekday an alarm or reminder repeats on. Without a row it does not repeat.
CREATE TABLE timer_repeat_days (
    timer_id TEXT NOT NULL REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- 0 is Monday, 6 is Sunday.
    weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6),
    PRIMARY KEY (timer_id, weekday)
);

INSERT INTO timer_repeat_days (timer_id, weekday)
SELECT timer_id, weekday FROM timer_repeat_days_kept;

-- A ring that was sent: the notification that carried it.
CREATE TABLE timer_rings (
    notification_id TEXT PRIMARY KEY,
    timer_id TEXT NOT NULL REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- The device it was sent to. Null when it went to a person.
    device_id TEXT,
    -- When it rang, in milliseconds since 1970.
    rang_at INTEGER NOT NULL,
    -- The due time this ring was for, in milliseconds since 1970.
    due_at INTEGER NOT NULL DEFAULT 0
);

INSERT INTO timer_rings (notification_id, timer_id, device_id, rang_at)
SELECT notification_id, timer_id, device_id, rang_at FROM timer_rings_kept;

CREATE INDEX timer_rings_by_timer_id_due_at ON timer_rings (timer_id, due_at);

DROP TABLE timer_repeat_days_kept;
DROP TABLE timer_rings_kept;

-- The temporary id a device gave a timer it set while the server could not be reached,
-- and the real id the server made for it. Later changes that still name the temporary
-- id are mapped to the real one.
CREATE TABLE timer_temporary_ids (
    timer_id TEXT PRIMARY KEY REFERENCES timers (timer_id) ON DELETE CASCADE,
    -- The device that made the temporary id.
    set_on_device_id TEXT NOT NULL,
    temporary_timer_id TEXT NOT NULL,
    UNIQUE (set_on_device_id, temporary_timer_id)
);
