-- What the assistants know about a person: what the person wrote on their page "About
-- you", or agreed to. Only that person reads and changes it.

-- What has a field of its own. One row for each person who filled one in.
CREATE TABLE person_details (
    person_id TEXT PRIMARY KEY NOT NULL
        REFERENCES people (person_id) ON DELETE CASCADE,
    -- What the assistants call the person, when that is not their name. Null: not set.
    called_name TEXT,
    -- The birthday, such as `1990-05-14`. Null: not set.
    birthday TEXT,
    -- What the person does not eat, in their own words. Null: not set.
    food_to_avoid TEXT,
    -- When the row was last changed, in milliseconds since 1970.
    changed_at INTEGER NOT NULL
);

-- Everything else that is good to know: one sentence in each row.
CREATE TABLE remembered_facts (
    -- The fact's opaque id, made by the server.
    fact_id TEXT PRIMARY KEY NOT NULL,
    person_id TEXT NOT NULL REFERENCES people (person_id) ON DELETE CASCADE,
    fact_text TEXT NOT NULL,
    -- The assistant that kept it, when the person asked or agreed in a conversation.
    -- Null: the person wrote it on the page.
    kept_by_assistant_id TEXT,
    -- The conversation it came from. Null: the person wrote it on the page.
    conversation_id TEXT REFERENCES conversations (conversation_id) ON DELETE CASCADE,
    -- When it was kept, in milliseconds since 1970.
    kept_at INTEGER NOT NULL
);

CREATE INDEX remembered_facts_by_person ON remembered_facts (person_id, kept_at);
