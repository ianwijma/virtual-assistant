-- One row per finished voice request. Timings only, no text.
CREATE TABLE request_timelines (
    request_timeline_id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- When the request finished, in milliseconds since the Unix epoch.
    finished_at INTEGER NOT NULL
);
CREATE INDEX request_timelines_finished_at ON request_timelines (finished_at);

-- The steps of a request, one row each, in the order they happened.
CREATE TABLE request_timeline_steps (
    request_timeline_id INTEGER NOT NULL
        REFERENCES request_timelines (request_timeline_id) ON DELETE CASCADE,
    step_position INTEGER NOT NULL,
    step_kind TEXT NOT NULL CHECK (step_kind IN (
        'speech_started', 'speech_stopped', 'assistant_asked', 'assistant_first_text',
        'voice_asked', 'voice_first_audio', 'first_sound_sent', 'first_sound_played',
        'paused', 'resumed', 'interrupted', 'finished')),
    -- Milliseconds since the request's first step.
    at_ms INTEGER NOT NULL,
    PRIMARY KEY (request_timeline_id, step_position)
);
