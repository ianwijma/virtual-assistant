-- The household's speech provider, chosen per side: one for speech to text and
-- one for text to speech. They replace the single speech_provider.
ALTER TABLE household_settings DROP COLUMN speech_provider;
ALTER TABLE household_settings ADD COLUMN speech_to_text_provider TEXT;
ALTER TABLE household_settings ADD COLUMN text_to_speech_provider TEXT;
