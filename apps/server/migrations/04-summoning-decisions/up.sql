-- The log of every decision to wake or to ignore, one row per change of state
-- or per ignored event.

CREATE TABLE summoning_decisions (
    decision_id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- When it happened, in milliseconds since 1970.
    decided_at INTEGER NOT NULL,
    -- The device the decision is about.
    device_id TEXT NOT NULL,
    -- The assistant, if known.
    assistant_id TEXT,
    -- The person, if known.
    person_id TEXT,
    -- The state of the device before, for example `idle`.
    from_state TEXT NOT NULL,
    -- The state after. The same as `from_state` for an ignored event.
    to_state TEXT NOT NULL,
    -- Why, as a short code for filtering, for example `another_device_answered`.
    reason_code TEXT NOT NULL,
    -- Why, as a short English text for the admin panel.
    reason_text TEXT NOT NULL
);

CREATE INDEX summoning_decisions_by_device ON summoning_decisions (device_id, decided_at);
