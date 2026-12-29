-- The lists a device holds: a checklist or a note, and the lines they hold.

CREATE TABLE lists (
    -- The list's opaque id, made by the server.
    list_id TEXT PRIMARY KEY NOT NULL,
    -- The person who owns a private list. Null: the household.
    owner_person_id TEXT,
    -- What the list is called.
    list_name TEXT NOT NULL,
    -- A checklist shows ticks, a note shows plain lines.
    list_kind TEXT NOT NULL CHECK (list_kind IN ('checklist', 'note')),
    -- The position in the log of the last event about the list.
    list_version INTEGER NOT NULL
);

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
    added_at_ms INTEGER NOT NULL,
    -- The position in the log of the last event about the line.
    item_version INTEGER NOT NULL,
    PRIMARY KEY (list_id, item_id)
);
