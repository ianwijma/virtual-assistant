-- Two new device forms, the web app and the admin panel. A request to join says its form.

-- What a device can be. A new form is a new row, not a new CHECK.
CREATE TABLE device_form_names (
    device_form TEXT PRIMARY KEY
);

INSERT INTO device_form_names (device_form)
    VALUES ('phone'), ('tablet'), ('desktop'), ('web_app'), ('admin_panel');

-- A check cannot be changed, so the table is made again.
CREATE TABLE device_forms_by_name (
    -- The device. One row per device.
    device_id TEXT PRIMARY KEY REFERENCES devices (device_id),
    device_form TEXT NOT NULL REFERENCES device_form_names (device_form),
    -- When the device last said its form, in milliseconds since 1970.
    stated_at INTEGER NOT NULL
);
INSERT INTO device_forms_by_name (device_id, device_form, stated_at)
    SELECT device_id, device_form, stated_at FROM device_forms;
DROP TABLE device_forms;
ALTER TABLE device_forms_by_name RENAME TO device_forms;

-- A household device's request to join. It stays until an admin approves or
-- refuses it, also while the device is away.
CREATE TABLE waiting_devices_with_form (
    -- The id the device gets when it is approved, made by the server.
    device_id TEXT PRIMARY KEY,
    -- The name of the device.
    device_name TEXT NOT NULL,
    -- The room the device is in, if it has one.
    room TEXT,
    -- What the device can do, as JSON text.
    capabilities_json TEXT NOT NULL,
    -- What the device is.
    device_form TEXT NOT NULL REFERENCES device_form_names (device_form),
    -- The invite code the device used, if any.
    invite_code TEXT,
    -- The SHA-256 of the device's secret waiting token, as lowercase hex. The token itself is not kept.
    waiting_token_hash TEXT NOT NULL UNIQUE,
    -- When the device first asked, in milliseconds since 1970.
    requested_at INTEGER NOT NULL,
    -- When an admin approved it while it was away, in milliseconds since 1970.
    -- Null while it waits. The device is granted when it announces itself again.
    approved_at INTEGER
);
-- A request of before said no form. It counts as a tablet, unless the device has a form
-- already; the device says its form again when it comes back.
INSERT INTO waiting_devices_with_form
    (device_id, device_name, room, capabilities_json, device_form, invite_code,
     waiting_token_hash, requested_at, approved_at)
    SELECT w.device_id, w.device_name, w.room, w.capabilities_json,
           COALESCE(f.device_form, 'tablet'), w.invite_code,
           w.waiting_token_hash, w.requested_at, w.approved_at
    FROM waiting_devices w
    LEFT JOIN device_forms f ON f.device_id = w.device_id;
DROP TABLE waiting_devices;
ALTER TABLE waiting_devices_with_form RENAME TO waiting_devices;

-- A page in a browser no longer reaches the guest assistant by a setting.
ALTER TABLE household_settings DROP COLUMN any_browser_reaches_guest_assistant;
