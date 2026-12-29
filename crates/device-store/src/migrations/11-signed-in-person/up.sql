-- The person this device is signed in as. One row, and none on a household
-- device. The device keeps it so the page can know who it is while the server
-- is out of reach.
CREATE TABLE signed_in_person (
    -- Always 1: there is one row.
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- The person's id, as the server gave it in the welcome or the grant.
    person_id TEXT NOT NULL
);
