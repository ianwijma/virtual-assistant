-- The models that do background work: work the server does outside any
-- conversation, such as the summary of a new email. One row per use. Without a
-- row for a use, no text goes to an AI for it.

CREATE TABLE background_models (
    -- What the model is used for. 'household': all background work of the
    -- household, set by the admin. A later kind of work can add its own use.
    background_use TEXT PRIMARY KEY CHECK (background_use IN ('household')),
    -- The AI provider, as an assistant names it.
    provider_name TEXT NOT NULL,
    -- The model of that provider.
    model_name TEXT NOT NULL,
    -- When it was set, in milliseconds since 1970.
    set_at INTEGER NOT NULL,
    -- The admin who set it. Null when that person is gone.
    set_by_person_id TEXT REFERENCES people (person_id) ON DELETE SET NULL
);
