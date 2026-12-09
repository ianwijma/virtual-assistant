-- The current value of each setting, and the audit log of every change to one.
-- The event log carries the changes to devices; these tables hold the result.

CREATE TABLE setting_values (
    -- Whose value it is: the whole household, one person or one device.
    setting_scope TEXT NOT NULL CHECK (setting_scope IN ('household', 'person', 'device')),
    -- Empty for the household, otherwise the person id or the device id.
    owner_key TEXT NOT NULL,
    setting_key TEXT NOT NULL,
    -- The value, as JSON.
    value_json TEXT NOT NULL,
    -- The record version in the event log: the Seq the value was stored at.
    version INTEGER NOT NULL,
    PRIMARY KEY (setting_scope, owner_key, setting_key)
);

CREATE TABLE setting_changes (
    setting_change_id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- The sync ChangeId of the event.
    change_id TEXT NOT NULL UNIQUE,
    -- Null when no person acted, for example on a household device.
    changed_by_person_id TEXT,
    changed_from_device_id TEXT,
    -- When it was changed, in milliseconds since 1970.
    changed_at INTEGER NOT NULL,
    setting_scope TEXT NOT NULL,
    owner_key TEXT NOT NULL,
    setting_key TEXT NOT NULL,
    -- Null when the setting had no value before.
    old_value_json TEXT,
    new_value_json TEXT NOT NULL,
    -- 1 when the change can be undone.
    undoable INTEGER NOT NULL CHECK (undoable IN (0, 1)),
    -- Why it cannot be undone, when undoable is 0.
    not_undoable_reason TEXT,
    -- The change this one undid, when it is an undo.
    undoes_setting_change_id INTEGER REFERENCES setting_changes (setting_change_id)
);

CREATE INDEX setting_changes_by_person ON setting_changes (changed_by_person_id, changed_at);
