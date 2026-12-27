-- When speech over an answer interrupts it, and which silence ends a person's turn. Both
-- are set for the household and for one device, whose value wins. Null is not set.

-- The household has the three interruption numbers already (migration 14), without an upper
-- limit. No screen sets them yet, so they are made again with the limits.
ALTER TABLE household_settings DROP COLUMN interruption_pause_after_ms;
ALTER TABLE household_settings DROP COLUMN interruption_silence_reset_ms;
ALTER TABLE household_settings DROP COLUMN interruption_resume_after_ms;
ALTER TABLE household_settings ADD COLUMN interruption_pause_after_ms INTEGER
    CHECK (interruption_pause_after_ms BETWEEN 100 AND 10000);
ALTER TABLE household_settings ADD COLUMN interruption_silence_reset_ms INTEGER
    CHECK (interruption_silence_reset_ms BETWEEN 100 AND 5000);
ALTER TABLE household_settings ADD COLUMN interruption_resume_after_ms INTEGER
    CHECK (interruption_resume_after_ms BETWEEN 500 AND 30000);

ALTER TABLE device_settings ADD COLUMN interruption_pause_after_ms INTEGER
    CHECK (interruption_pause_after_ms BETWEEN 100 AND 10000);
ALTER TABLE device_settings ADD COLUMN interruption_silence_reset_ms INTEGER
    CHECK (interruption_silence_reset_ms BETWEEN 100 AND 5000);
ALTER TABLE device_settings ADD COLUMN interruption_resume_after_ms INTEGER
    CHECK (interruption_resume_after_ms BETWEEN 500 AND 30000);

ALTER TABLE household_settings ADD COLUMN turn_end_silence_ms INTEGER
    CHECK (turn_end_silence_ms BETWEEN 300 AND 5000);
ALTER TABLE device_settings ADD COLUMN turn_end_silence_ms INTEGER
    CHECK (turn_end_silence_ms BETWEEN 300 AND 5000);

-- One more kind of step: a turn said while the assistant thought was dropped. A check cannot
-- be changed, so the table is made again.
CREATE TABLE request_timeline_steps_with_dropped_turns (
    request_timeline_id INTEGER NOT NULL
        REFERENCES request_timelines (request_timeline_id) ON DELETE CASCADE,
    step_position INTEGER NOT NULL,
    step_kind TEXT NOT NULL CHECK (step_kind IN (
        'speech_started', 'speech_stopped', 'assistant_asked', 'assistant_first_text',
        'voice_asked', 'voice_first_audio', 'first_sound_sent', 'first_sound_played',
        'paused', 'resumed', 'interrupted', 'finished', 'kept_turn_dropped')),
    -- Milliseconds since the request's first step.
    at_ms INTEGER NOT NULL,
    PRIMARY KEY (request_timeline_id, step_position)
);
INSERT INTO request_timeline_steps_with_dropped_turns
    (request_timeline_id, step_position, step_kind, at_ms)
    SELECT request_timeline_id, step_position, step_kind, at_ms FROM request_timeline_steps;
DROP TABLE request_timeline_steps;
ALTER TABLE request_timeline_steps_with_dropped_turns RENAME TO request_timeline_steps;
