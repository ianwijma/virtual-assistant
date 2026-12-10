-- The admin access log: each time an admin read or changed another person's
-- things. An admin's own things and the household's are not logged.

CREATE TABLE admin_access_entries (
    admin_access_entry_id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- When it happened, in milliseconds since 1970.
    accessed_at INTEGER NOT NULL,
    -- The admin who acted.
    admin_person_id TEXT NOT NULL,
    -- The device they acted from.
    admin_device_id TEXT NOT NULL,
    -- Whose things were read or changed.
    accessed_person_id TEXT NOT NULL,
    -- Whether the admin only looked or also changed something.
    access_kind TEXT NOT NULL CHECK (access_kind IN ('read', 'change')),
    -- The message the admin sent, for example `people.get`.
    request_type TEXT NOT NULL
);

CREATE INDEX admin_access_entries_accessed_at ON admin_access_entries (accessed_at);
CREATE INDEX admin_access_entries_admin ON admin_access_entries (admin_person_id, accessed_at);
CREATE INDEX admin_access_entries_accessed_person ON admin_access_entries (accessed_person_id, accessed_at);
