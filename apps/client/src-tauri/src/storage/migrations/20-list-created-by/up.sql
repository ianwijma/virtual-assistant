-- The person who made a list. Only that person may make a household list private.
-- Null when nobody was recognised.
ALTER TABLE lists ADD COLUMN created_by_person_id TEXT;
