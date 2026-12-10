-- The lists: a checklist or a note, and the lines they hold.

CREATE TABLE lists (
    -- The list's opaque id, made by the server.
    list_id TEXT PRIMARY KEY,
    -- The person who owns a private list. Null: the household.
    owner_person_id TEXT REFERENCES people (person_id),
    -- What the list is called.
    list_name TEXT NOT NULL,
    -- A checklist shows ticks, a note shows plain lines.
    list_kind TEXT NOT NULL CHECK (list_kind IN ('checklist', 'note')),
    -- The person who made it. Null when nobody was recognised.
    created_by_person_id TEXT,
    -- When it was made, in milliseconds since 1970.
    created_at INTEGER NOT NULL
);

CREATE INDEX lists_owner ON lists (owner_person_id);

CREATE TABLE list_items (
    list_id TEXT NOT NULL REFERENCES lists (list_id) ON DELETE CASCADE,
    -- The line's opaque id.
    item_id TEXT NOT NULL,
    -- The text of the line.
    item_text TEXT NOT NULL,
    -- Kept while the list is a note: the tick memory.
    ticked INTEGER NOT NULL DEFAULT 0,
    -- The order in the list, and the line order of a note.
    position INTEGER NOT NULL,
    -- The person who added it. Null when nobody was recognised.
    added_by_person_id TEXT,
    -- When it was added, in milliseconds since 1970.
    added_at INTEGER NOT NULL,
    PRIMARY KEY (list_id, item_id)
);
