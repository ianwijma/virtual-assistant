-- Since when a person's voice is recorded. One row per person whose voice is kept. Written when
-- the voice is first saved and again on a full "Record again", left as it is when only an added wake
-- word is recorded, removed with the voice (decision 1834).
CREATE TABLE recorded_voices (
    person_id TEXT PRIMARY KEY,
    -- Milliseconds since the Unix epoch, like the other times.
    recorded_since INTEGER NOT NULL
);
