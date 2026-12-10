-- The voices and the models a person starred in the admin panel's selector.
-- Each person has their own.

CREATE TABLE favourite_voices (
    -- The person who starred the voice.
    person_id TEXT NOT NULL REFERENCES people (person_id) ON DELETE CASCADE,
    -- The id of the voice.
    voice_id TEXT NOT NULL,
    -- When it was starred, in milliseconds since 1970.
    added_at INTEGER NOT NULL,
    PRIMARY KEY (person_id, voice_id)
);

CREATE TABLE favourite_models (
    -- The person who starred the model.
    person_id TEXT NOT NULL REFERENCES people (person_id) ON DELETE CASCADE,
    -- The AI provider, for example `openrouter`.
    provider_name TEXT NOT NULL,
    -- The name the provider knows the model by.
    model_name TEXT NOT NULL,
    -- When it was starred, in milliseconds since 1970.
    added_at INTEGER NOT NULL,
    PRIMARY KEY (person_id, provider_name, model_name)
);
