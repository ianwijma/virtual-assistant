-- How strict an assistant is in recognising a voice.

-- One row per assistant that does not use the default. No row means 60.
CREATE TABLE assistant_recognition_strictness (
    assistant_id TEXT PRIMARY KEY REFERENCES assistants (assistant_id) ON DELETE CASCADE,
    -- The lowest cosine similarity that counts as a match, in hundredths.
    strictness_percent INTEGER NOT NULL CHECK (strictness_percent BETWEEN 1 AND 100)
);
