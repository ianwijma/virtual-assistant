-- The form of each device: what it is, as the app said when it signed in.
-- The routing finds a person's phone from it.
CREATE TABLE device_forms (
    -- The device. One row per device.
    device_id TEXT PRIMARY KEY REFERENCES devices (device_id),
    -- `phone`, `tablet` or `desktop`.
    device_form TEXT NOT NULL CHECK (device_form IN ('phone', 'tablet', 'desktop')),
    -- When the device last said its form, in milliseconds since 1970.
    stated_at INTEGER NOT NULL
);
