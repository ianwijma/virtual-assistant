-- One row per vendor tool session that carries one of our conversations. A
-- restart reads it to resume the session, as the vendor's tool keeps the
-- history. The id never reaches a device.
CREATE TABLE vendor_conversation_sessions (
    conversation_id TEXT NOT NULL REFERENCES conversations (conversation_id) ON DELETE CASCADE,
    -- `claude_code` or `codex`: a session of one tool cannot be resumed by the other.
    tool_name TEXT NOT NULL,
    -- The tool's own id: Claude Code's session id, Codex's thread id.
    vendor_session_id TEXT NOT NULL,
    -- When the session was first stored, in milliseconds since 1970.
    started_at INTEGER NOT NULL,
    -- When a turn last gave the session id, in milliseconds since 1970.
    last_turn_at INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, tool_name)
);
