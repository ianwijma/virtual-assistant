-- How long an assistant listens after its wake word with nothing after it.

-- One row per assistant that does not use the default. No row means 8 seconds.
CREATE TABLE assistant_listening_windows (
    assistant_id TEXT PRIMARY KEY REFERENCES assistants (assistant_id) ON DELETE CASCADE,
    -- The time to listen after a wake word, in milliseconds.
    listen_after_wake_ms INTEGER NOT NULL CHECK (listen_after_wake_ms > 0)
);
