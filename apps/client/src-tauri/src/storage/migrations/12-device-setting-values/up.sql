-- The setting values the device holds, one row per value, filled from the
-- synced `setting.changed` events. The device keeps a copy of the server's
-- values for reading only; the server validates. A row per value lets a later
-- setting arrive without a migration. Emptied with the other synced state.

CREATE TABLE device_setting_values (
    -- Whose value it is: the household, a person or a device.
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('household', 'person', 'device')),
    -- The person or device id; empty for the household.
    owner_id TEXT NOT NULL DEFAULT '',
    -- Which setting of that owner.
    setting_key TEXT NOT NULL,
    -- The value, as JSON text.
    value_json TEXT NOT NULL,
    -- The record version of the event that set it (its seq); the latest wins.
    record_version INTEGER NOT NULL,
    PRIMARY KEY (owner_kind, owner_id, setting_key)
) WITHOUT ROWID;
