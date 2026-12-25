-- How a conversation goes on and ends (decisions 1498 to 1505).

-- The close time and the time a conversation is remembered are gone.
ALTER TABLE household_settings DROP COLUMN conversation_close_seconds;
ALTER TABLE device_settings DROP COLUMN conversation_close_seconds;
ALTER TABLE household_settings DROP COLUMN conversation_memory_seconds;
ALTER TABLE person_settings DROP COLUMN conversation_memory_seconds;

-- How a conversation started by the wake word goes on after an answer.
ALTER TABLE household_settings ADD COLUMN conversation_mode TEXT
    CHECK (conversation_mode IN ('assistant_decides', 'continuous'));
ALTER TABLE device_settings ADD COLUMN conversation_mode TEXT
    CHECK (conversation_mode IN ('assistant_decides', 'continuous'));

-- The long silence that ends it.
ALTER TABLE household_settings ADD COLUMN conversation_silence_seconds INTEGER
    CHECK (conversation_silence_seconds BETWEEN 5 AND 3600);
ALTER TABLE device_settings ADD COLUMN conversation_silence_seconds INTEGER
    CHECK (conversation_silence_seconds BETWEEN 5 AND 3600);

-- When the conversation was ended, in milliseconds since 1970. Null while it was not:
-- it then stops by itself two minutes after its last entry. The next request after
-- either starts a new conversation.
ALTER TABLE conversations ADD COLUMN ended_at INTEGER;
