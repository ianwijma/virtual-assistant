-- Where the words of a request are: in its conversation. The words are not
-- kept a second time, so they are gone from the request list when they are
-- gone from the conversation.
CREATE TABLE request_timeline_conversations (
    request_timeline_id INTEGER PRIMARY KEY
        REFERENCES request_timelines (request_timeline_id) ON DELETE CASCADE,
    conversation_id TEXT NOT NULL,
    -- The entry with the person's words. The answer is in the entries after it.
    words_entry_number INTEGER NOT NULL,
    FOREIGN KEY (conversation_id, words_entry_number)
        REFERENCES conversation_entries (conversation_id, entry_number) ON DELETE CASCADE
);
CREATE INDEX request_timeline_conversations_by_entry
    ON request_timeline_conversations (conversation_id, words_entry_number);

-- The tools an assistant used in a request, one row for each call. Never what
-- a tool was given or gave back.
CREATE TABLE request_timeline_tool_calls (
    request_timeline_id INTEGER NOT NULL
        REFERENCES request_timelines (request_timeline_id) ON DELETE CASCADE,
    -- 1 for the first call of the request.
    call_number INTEGER NOT NULL,
    tool_name TEXT NOT NULL,
    -- Milliseconds since the request's first step.
    started_at_ms INTEGER NOT NULL,
    ended_at_ms INTEGER NOT NULL,
    call_outcome TEXT NOT NULL CHECK (call_outcome IN (
        'done', 'failed', 'refused', 'timed_out', 'approval_needed', 'cut_off')),
    PRIMARY KEY (request_timeline_id, call_number)
);
