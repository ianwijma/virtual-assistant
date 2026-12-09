-- The approvals and questions that assistants ask, so they survive a restart.
-- An approval without a settlement row is pending.

CREATE TABLE approvals (
    approval_id TEXT PRIMARY KEY,
    -- The kind the server uses. It may be stricter than the one the tool stated.
    approval_kind TEXT NOT NULL CHECK (approval_kind IN ('personal', 'household', 'admin')),
    -- An approval is answered yes or no, a question with a text.
    approval_form TEXT NOT NULL CHECK (approval_form IN ('approval', 'question')),
    -- The person the request is for.
    for_person_id TEXT NOT NULL,
    asked_by_assistant_id TEXT NOT NULL,
    -- Where it was asked: in a conversation or from background work.
    origin TEXT NOT NULL CHECK (origin IN ('conversation', 'background')),
    -- Null for background work.
    conversation_id TEXT,
    -- The device the person talked to. Null for background work.
    asked_on_device_id TEXT,
    prompt_text TEXT NOT NULL,
    -- When it was asked, in milliseconds since 1970.
    asked_at INTEGER NOT NULL,
    -- The time by which an answer is needed, in milliseconds since 1970.
    -- Null means it never expires.
    answer_needed_by INTEGER
);

-- Finds the pending approvals that have run out of time.
CREATE INDEX approvals_by_answer_needed_by ON approvals (answer_needed_by);

-- The tool call that runs once an approval is given. A plain question has none.
CREATE TABLE approval_waiting_tool_calls (
    approval_id TEXT PRIMARY KEY REFERENCES approvals (approval_id) ON DELETE CASCADE,
    -- The model's id for the call.
    call_id TEXT NOT NULL,
    tool_name TEXT NOT NULL,
    tool_arguments_json TEXT NOT NULL
);

-- How an approval ended. An answer is final, so there is one row at most.
CREATE TABLE approval_settlements (
    approval_id TEXT PRIMARY KEY REFERENCES approvals (approval_id) ON DELETE CASCADE,
    settlement TEXT NOT NULL CHECK (
        settlement IN ('approved', 'refused', 'answered', 'dismissed', 'expired', 'counted_as_no')
    ),
    -- The text answer to a question. Null otherwise.
    answer_text TEXT,
    -- Null when no person acted, for example when it expired.
    settled_by_person_id TEXT,
    settled_on_device_id TEXT,
    -- When it was settled, in milliseconds since 1970.
    settled_at INTEGER NOT NULL
);

-- A step after asking or settling that is still owed. A row is removed once the step is done.
-- A restart runs the same pass that completes them.
CREATE TABLE approval_owed_follow_ups (
    approval_id TEXT NOT NULL REFERENCES approvals (approval_id) ON DELETE CASCADE,
    follow_up TEXT NOT NULL CHECK (follow_up IN ('post_item', 'settle_item', 'start_turn')),
    -- When a worker claimed the step, in milliseconds since 1970. Null means not claimed.
    -- A restart clears every claim.
    claimed_at INTEGER,
    PRIMARY KEY (approval_id, follow_up)
);
