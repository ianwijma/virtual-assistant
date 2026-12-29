-- Who a private list is shared with, one row for each person. The lists of the person
-- who is signed in, and the lists that others share with them.
CREATE TABLE list_shares (
    list_id TEXT NOT NULL,
    shared_with_person_id TEXT NOT NULL,
    -- The person whose list it is.
    owner_person_id TEXT NOT NULL,
    -- 0: only look. 1: also change the items.
    may_change INTEGER NOT NULL CHECK (may_change IN (0, 1)),
    PRIMARY KEY (list_id, shared_with_person_id)
) WITHOUT ROWID;

-- A list that its owner stopped sharing with the person who is signed in, until the Lists
-- area has said so.
CREATE TABLE ended_list_shares (
    list_id TEXT NOT NULL PRIMARY KEY,
    owner_person_id TEXT NOT NULL,
    -- What the list was called when it went.
    list_name TEXT NOT NULL
) WITHOUT ROWID;
