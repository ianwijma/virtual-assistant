-- Each share gets an id of its own, so that sharing again after an end is a new
-- share. Nothing shares yet, so the table is made again.
DROP TABLE shares;

-- One row per record of a person's log that one other person may read.
CREATE TABLE shares (
    -- The share. An id is never used again.
    share_id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- The person whose log holds the record.
    owner TEXT NOT NULL,
    -- The key of the shared record.
    record_key TEXT NOT NULL,
    -- The person who may read the record.
    shared_with TEXT NOT NULL,
    UNIQUE (owner, record_key, shared_with)
);

-- One row per device that has stored the history of a shared record: the events
-- from before the share started. A device without a row still gets it.
CREATE TABLE share_history_deliveries (
    share_id INTEGER NOT NULL REFERENCES shares (share_id) ON DELETE CASCADE,
    -- The device that stored the history.
    device TEXT NOT NULL,
    PRIMARY KEY (share_id, device)
);
