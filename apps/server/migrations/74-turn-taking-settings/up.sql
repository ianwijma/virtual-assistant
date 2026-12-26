-- When speech over an answer interrupts it, and which silence ends a person's turn. Both
-- are set for the household and for one device, whose value wins. Null is not set.

-- The household has the three interruption numbers already (migration 14).
ALTER TABLE device_settings ADD COLUMN interruption_pause_after_ms INTEGER
    CHECK (interruption_pause_after_ms >= 0);
ALTER TABLE device_settings ADD COLUMN interruption_silence_reset_ms INTEGER
    CHECK (interruption_silence_reset_ms >= 0);
ALTER TABLE device_settings ADD COLUMN interruption_resume_after_ms INTEGER
    CHECK (interruption_resume_after_ms >= 0);

ALTER TABLE household_settings ADD COLUMN turn_end_silence_ms INTEGER
    CHECK (turn_end_silence_ms BETWEEN 300 AND 5000);
ALTER TABLE device_settings ADD COLUMN turn_end_silence_ms INTEGER
    CHECK (turn_end_silence_ms BETWEEN 300 AND 5000);
