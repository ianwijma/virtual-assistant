-- The cards an assistant showed, one row each. What a person entered on a card
-- stays in the conversation, not here.

CREATE TABLE composed_cards (
    -- The card's id, made by the server.
    card_id TEXT PRIMARY KEY NOT NULL,
    -- The conversation the card was made in. Its answer goes there.
    conversation_id TEXT NOT NULL
        REFERENCES conversations (conversation_id) ON DELETE CASCADE,
    -- The device the card was sent to.
    device_id TEXT NOT NULL,
    -- The card as the model wrote it, in A2UI Express.
    card_text TEXT NOT NULL,
    -- 1 when the conversation held content from outside the house when the card
    -- was made: the answer is then marked too.
    from_outside INTEGER NOT NULL CHECK (from_outside IN (0, 1)),
    -- When the card was shown, in milliseconds since 1970.
    shown_at INTEGER NOT NULL,
    -- The conversation entry that holds the answer. Null until answered.
    answer_entry_number INTEGER,
    FOREIGN KEY (conversation_id, answer_entry_number)
        REFERENCES conversation_entries (conversation_id, entry_number)
);

CREATE INDEX composed_cards_of_conversation ON composed_cards (conversation_id);
