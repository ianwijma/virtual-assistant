-- How an assistant speaks with a voice of ElevenLabs, its own or the household's.

-- One row per assistant that does not use the defaults. No row means the server's default
-- model, and stability and similarity as the voice has them at ElevenLabs. A company with
-- settings of its own gets a table of its own.
CREATE TABLE assistant_cloud_voice_settings (
    assistant_id TEXT PRIMARY KEY REFERENCES assistants (assistant_id) ON DELETE CASCADE,
    -- ElevenLabs' name of the model, for example `eleven_v4_turbo`.
    model_name TEXT NOT NULL,
    -- How steady the voice is, from 0 (lively) to 100 (always the same). NULL: nobody set it.
    stability_percent INTEGER CHECK (stability_percent BETWEEN 0 AND 100),
    -- How close it stays to the original voice. NULL: nobody set it.
    similarity_percent INTEGER CHECK (similarity_percent BETWEEN 0 AND 100)
);
