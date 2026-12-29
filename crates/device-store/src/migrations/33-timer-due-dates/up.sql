-- The day an alarm or reminder that rings once is due, such as 2027-01-15. For
-- one that repeats, the first day it may ring, when a person chose one. Null for
-- a timer.
ALTER TABLE timers ADD COLUMN due_date TEXT NULL
    CHECK (due_date GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]');
