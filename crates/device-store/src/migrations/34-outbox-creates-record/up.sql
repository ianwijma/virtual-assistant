-- Whether the waiting change makes its record: the server refuses it when the
-- record is already there.
ALTER TABLE outbox_changes ADD COLUMN creates_record INTEGER NOT NULL DEFAULT 0;
