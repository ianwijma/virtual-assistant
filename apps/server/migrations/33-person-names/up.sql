-- The name of a person, at most one. A person without a row has no name set.
CREATE TABLE person_names (
    -- The person the name belongs to.
    person_id TEXT PRIMARY KEY REFERENCES people (person_id),
    -- The name, as it was set.
    person_name TEXT NOT NULL,
    -- When the name was set, in milliseconds since 1970.
    named_at INTEGER NOT NULL
);
