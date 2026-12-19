-- What the update service remembers: the versions the admins skipped, which
-- version each update notice offers, and how long database copies are kept.

-- The notification kind of the notice that offers a new version.
INSERT INTO notification_kinds (notification_kind) VALUES ('update_notice');

-- One row per skipped version. The version that is ignored is the row with the
-- newest `skipped_at`; a newer version than that is announced again.
CREATE TABLE update_skipped_versions (
    version TEXT PRIMARY KEY,
    -- The admin who skipped it. Null when that person is gone.
    skipped_by TEXT REFERENCES people (person_id) ON DELETE SET NULL,
    -- When it was skipped, in milliseconds since 1970.
    skipped_at INTEGER NOT NULL
);

-- The version an update notice offers, one row per notice. There is no foreign
-- key to `notifications`: the hub saves its notifications by deleting and
-- writing them all again, which would delete these rows with them. A row whose
-- notification is gone is never read.
CREATE TABLE update_notices (
    notification_id TEXT PRIMARY KEY,
    version TEXT NOT NULL,
    -- The admin the notice is for.
    person_id TEXT NOT NULL REFERENCES people (person_id) ON DELETE CASCADE
);

CREATE INDEX update_notices_by_version ON update_notices (version);

-- How long a database copy is kept. At most one row. No row means the default,
-- 90 days.
CREATE TABLE database_copy_removal (
    copy_removal_id INTEGER PRIMARY KEY CHECK (copy_removal_id = 1),
    -- Days after which a copy is removed. Null: copies are never removed.
    removal_after_days INTEGER CHECK (removal_after_days IN (30, 90, 180, 365)),
    -- The admin who changed it. Null when that person is gone.
    changed_by TEXT REFERENCES people (person_id) ON DELETE SET NULL,
    -- When it was changed, in milliseconds since 1970.
    changed_at INTEGER NOT NULL
);
