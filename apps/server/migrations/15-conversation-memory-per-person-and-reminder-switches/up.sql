-- How long a conversation is remembered is set per person, then for the
-- household: there is no device value (decision 1275).
ALTER TABLE device_settings DROP COLUMN conversation_memory_seconds;
DROP TABLE person_device_conversation_memory;

-- The approval reminders are two switches, on when not set (decision 1261).
-- They replace the two counts of the settings tables.
ALTER TABLE person_settings DROP COLUMN approval_reminder_after_answers;
ALTER TABLE person_settings DROP COLUMN approval_reminder_after_silence_seconds;
ALTER TABLE person_settings ADD COLUMN approval_reminder_after_answers INTEGER CHECK (approval_reminder_after_answers IN (0, 1));
ALTER TABLE person_settings ADD COLUMN approval_reminder_on_silence INTEGER CHECK (approval_reminder_on_silence IN (0, 1));
