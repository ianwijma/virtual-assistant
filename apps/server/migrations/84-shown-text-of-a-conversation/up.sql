-- What the person saw as this entry, when that is not `entry_text`: words can be saved
-- the way the model gets them, such as "About the email 12: when is it?". Empty when no
-- line was shown, as for a press on a card. Null when it is `entry_text` itself, and for
-- what was saved before this column.
ALTER TABLE conversation_entries ADD COLUMN shown_text TEXT;

-- A person's list of conversations, newest first.
CREATE INDEX conversations_by_person
    ON conversations (person_id, last_active_at, conversation_id);
