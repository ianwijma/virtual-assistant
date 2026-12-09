-- The reminder counters of a conversation with an approval the person may still
-- answer. One row per conversation; removed once nothing answerable is pending
-- or the conversation stops.
CREATE TABLE approval_reminder_counters (
    conversation_id TEXT PRIMARY KEY
        REFERENCES conversations (conversation_id) ON DELETE CASCADE,
    -- Answers of the assistant since the last reminder (or since the asking turn).
    answers_since_reminder INTEGER NOT NULL CHECK (answers_since_reminder >= 0),
    -- The last answer end, person's message or reminder, in milliseconds since 1970.
    last_activity_at INTEGER NOT NULL
);
