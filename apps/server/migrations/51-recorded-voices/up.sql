-- Since when a person's voice is recorded. One row per person whose voice is kept. Written when
-- the voice is first saved, left as it is when recordings are added or replaced, removed with the voice.
CREATE TABLE recorded_voices (
    person_id TEXT PRIMARY KEY,
    -- Milliseconds since the Unix epoch, like the other times.
    recorded_since INTEGER NOT NULL
);
