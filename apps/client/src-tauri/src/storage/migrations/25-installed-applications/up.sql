-- The applications installed on this computer, read from its desktop entries,
-- one row per desktop file ID. The launcher finds them by name and starts them.
-- Kept on the device and NOT emptied with the synced state at sign-out: it is
-- the device's own, like shortcuts. The rows are replaced as a whole each time
-- the desktop entries are scanned.

CREATE TABLE installed_applications (
    -- The desktop file ID, such as `org.gnome.Calculator.desktop` (path under applications/ with `/` as `-`).
    desktop_file_id TEXT PRIMARY KEY NOT NULL,
    -- The Name of the entry, what the launcher shows and searches.
    application_name TEXT NOT NULL,
    -- The Exec line as written in the entry, field codes included.
    exec_line TEXT NOT NULL,
    -- The absolute path of the desktop entry it was read from.
    desktop_file_path TEXT NOT NULL,
    -- The Icon key, a theme icon name or a path; NULL when absent. Not shown yet.
    icon_name TEXT
) WITHOUT ROWID;
