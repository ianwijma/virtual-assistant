-- Assistants, and the conversations people have with them.

-- The assistants of the household.
CREATE TABLE assistants (
    -- The assistant's opaque id, made by the server.
    assistant_id TEXT PRIMARY KEY,
    -- The name of the assistant.
    name TEXT NOT NULL,
    -- The language the assistant speaks.
    language TEXT NOT NULL DEFAULT 'en',
    -- Whether the assistant serves guests (people who are not signed in).
    serves_guests INTEGER NOT NULL CHECK (serves_guests IN (0, 1)),
    -- The person the assistant belongs to. Null means the whole household.
    owner_person_id TEXT,
    -- Whether the person's own assistant also answers the rest of the household.
    -- Only used when `owner_person_id` is set.
    shared_with_household INTEGER NOT NULL DEFAULT 0 CHECK (shared_with_household IN (0, 1)),
    -- The assistant's personality and purpose, in words. Part of its instructions. Null means none.
    personality_text TEXT,
    -- The AI provider the assistant uses, for example `openrouter`.
    provider_name TEXT NOT NULL,
    -- The model at that provider.
    model_name TEXT NOT NULL,
    -- Whether the assistant is on every device. When 0, see `assistant_devices`.
    on_every_device INTEGER NOT NULL CHECK (on_every_device IN (0, 1)),
    -- Whether the assistant has every module. When 0, see `assistant_modules`.
    has_every_module INTEGER NOT NULL CHECK (has_every_module IN (0, 1)),
    -- When the assistant was made, in milliseconds since 1970.
    created_at INTEGER NOT NULL
);

-- The modules of an assistant that does not have every module.
CREATE TABLE assistant_modules (
    assistant_id TEXT NOT NULL REFERENCES assistants (assistant_id) ON DELETE CASCADE,
    module_name TEXT NOT NULL,
    PRIMARY KEY (assistant_id, module_name)
);

-- The devices of an assistant that is not on every device.
CREATE TABLE assistant_devices (
    assistant_id TEXT NOT NULL REFERENCES assistants (assistant_id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    PRIMARY KEY (assistant_id, device_id)
);

-- One conversation: a person (or the guests) with an assistant. Kept for good.
CREATE TABLE conversations (
    -- The conversation's opaque id, made by the server.
    conversation_id TEXT PRIMARY KEY,
    -- The assistant spoken to.
    assistant_id TEXT NOT NULL,
    -- The person who speaks. Null means the guests, who share one memory.
    person_id TEXT,
    -- When the conversation started, in milliseconds since 1970.
    started_at INTEGER NOT NULL,
    -- When the last entry was added, in milliseconds since 1970.
    last_active_at INTEGER NOT NULL
);

CREATE INDEX conversations_by_speaker
    ON conversations (assistant_id, person_id, last_active_at);

-- What was said and done in a conversation. Entries are only added, never changed.
CREATE TABLE conversation_entries (
    conversation_id TEXT NOT NULL REFERENCES conversations (conversation_id),
    -- 1 for the first entry, then counting up.
    entry_number INTEGER NOT NULL,
    -- `user`, `assistant` or `tool`.
    role TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'tool')),
    -- The words, or for a tool the result as JSON text.
    entry_text TEXT NOT NULL,
    -- For an assistant entry that asks for tools: the calls, as JSON text. Otherwise null.
    tool_calls_json TEXT,
    -- For a tool entry: the id of the call it answers. Otherwise null.
    tool_call_id TEXT,
    -- The device the entry came from or went to.
    device_id TEXT NOT NULL,
    -- Whether the person typed the words (1) or said them aloud (0).
    was_typed INTEGER NOT NULL CHECK (was_typed IN (0, 1)),
    -- When the entry was added, in milliseconds since 1970.
    created_at INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, entry_number)
);
