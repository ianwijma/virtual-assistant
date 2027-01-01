-- A device that is set up again takes its old place, and a household device is approved
-- before it gets its name (decisions 2826 to 2836).

-- When the sign-in of a device was ended while the device stays in the list, in
-- milliseconds since 1970. Its credential does not work then. Null while it is signed in;
-- set up again, it is null again.
ALTER TABLE devices ADD COLUMN signed_out_at INTEGER;

-- Which browser a device is, so that it stays the same device after a new sign-in. One row
-- per device that is in a browser, of any form: the admin panel, the web app and any later
-- one. Its form and its person are with the device, so one browser can be several devices.
-- It signs nobody in.
CREATE TABLE browser_devices (
    device_id TEXT PRIMARY KEY REFERENCES devices (device_id),
    -- The SHA-256 of the random key the browser keeps, as lowercase hex. The key itself is
    -- not kept.
    browser_key_hash TEXT NOT NULL,
    -- When the browser became that device, in milliseconds since 1970.
    created_at INTEGER NOT NULL
);
CREATE INDEX browser_devices_by_browser_key ON browser_devices (browser_key_hash);

-- Every sign-in to the admin panel made a device of its own until now. They go once, and
-- each browser makes one that stays at its next sign-in.
UPDATE devices SET revoked_at = CAST(strftime('%s', 'now') AS INTEGER) * 1000
WHERE revoked_at IS NULL
  AND device_id IN (SELECT device_id FROM device_forms WHERE device_form = 'admin_panel');

-- A request to join has no name and no room any more: the device gets them when it
-- registers, after the approval. The requests that are open or approved are asked again. A
-- rejected one stays, as its device is still to be told.
--
-- The device of an approved request stays too. Its request was kept until its next hello,
-- also when it had its credential and was in use, so nothing here tells one that never got
-- its credential from one that works. An admin can remove the first.
DELETE FROM waiting_devices WHERE rejected_at IS NULL;
ALTER TABLE waiting_devices DROP COLUMN device_name;
ALTER TABLE waiting_devices DROP COLUMN room;
-- The number of two digits that the device and the admin panel show. Null only on a request
-- that was rejected before there were numbers.
ALTER TABLE waiting_devices ADD COLUMN match_number INTEGER
    CHECK (match_number BETWEEN 10 AND 99);
-- The device the approved request became. Null until it registers. It is the request's own
-- `device_id` for a new device, and another one when it took the place of that device.
ALTER TABLE waiting_devices ADD COLUMN registered_device_id TEXT
    REFERENCES devices (device_id);
