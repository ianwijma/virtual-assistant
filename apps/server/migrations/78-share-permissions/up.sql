-- What the person a record is shared with may do. The owner chooses it for each person.
-- 0: only look. 1: also change what is in it.
ALTER TABLE shares ADD COLUMN may_change INTEGER NOT NULL DEFAULT 0 CHECK (may_change IN (0, 1));
