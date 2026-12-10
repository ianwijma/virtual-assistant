-- The household's speech: which provider, which language and which voice.
ALTER TABLE household_settings ADD COLUMN speech_provider TEXT;
ALTER TABLE household_settings ADD COLUMN speech_language TEXT;
ALTER TABLE household_settings ADD COLUMN speech_voice TEXT;
