-- The microphone a desktop records from, by the name the system gives it.
-- Empty means the system default microphone.
ALTER TABLE device_settings ADD COLUMN microphone_name TEXT NOT NULL DEFAULT '';
