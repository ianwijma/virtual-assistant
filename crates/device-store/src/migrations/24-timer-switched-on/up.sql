-- An alarm can be switched off. 1 when it is on, 0 when it is off. An alarm that
-- is off has no next due time and rings nowhere. Every other timer is on.
ALTER TABLE timers ADD COLUMN switched_on INTEGER NOT NULL DEFAULT 1 CHECK (switched_on IN (0, 1));
