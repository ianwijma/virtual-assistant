-- An alarm or a reminder can be set for a day further ahead, and a finished
-- timer is deleted after a while.

-- The day an alarm or reminder that rings once is due, in the household's
-- calendar, such as 2027-01-15. For one that repeats, the first day it may ring,
-- when a person chose one. Null for a timer.
ALTER TABLE timers ADD COLUMN due_date TEXT NULL
    CHECK (due_date GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]');

-- When the timer finished, in milliseconds since 1970. Null while it is not done.
ALTER TABLE timers ADD COLUMN finished_at INTEGER NULL;

-- When the timers that are done already finished is not known: they count from now.
UPDATE timers SET finished_at = CAST(strftime('%s', 'now') AS INTEGER) * 1000
    WHERE timer_state = 'done';

-- The household's time zone that the due times of the timers were worked out in.
-- When the household's setting says another one, the timers that wait are moved,
-- also when the server stopped in between. One row, or none before the first
-- start.
CREATE TABLE timer_time_zone (
    -- Always 1: there is one zone for all timers.
    time_zone_row INTEGER PRIMARY KEY CHECK (time_zone_row = 1),
    -- Its IANA name, such as Europe/Amsterdam.
    time_zone_name TEXT NOT NULL
);
