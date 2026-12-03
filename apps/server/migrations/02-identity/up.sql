-- People, devices and invites of the household.

-- The household itself. At most one row.
CREATE TABLE household (
    -- Always 1: the table holds one row.
    household_id INTEGER PRIMARY KEY CHECK (household_id = 1),
    -- The name of the household. Until it is set there is no row and the name is "Heem".
    household_name TEXT NOT NULL
);

-- The people of the household.
CREATE TABLE people (
    -- The person's opaque id, made by the server.
    person_id TEXT PRIMARY KEY,
    -- The email address, in lowercase.
    email TEXT NOT NULL UNIQUE,
    -- What the person may do: `admin` or `member`.
    role TEXT NOT NULL CHECK (role IN ('admin', 'member')),
    -- When the person was invited (or became the first admin), in milliseconds since 1970.
    invited_at INTEGER NOT NULL,
    -- When the person was removed, in milliseconds since 1970. Null while the person is not removed.
    removed_at INTEGER
);

-- The devices that were approved or signed in, with their credentials.
CREATE TABLE devices (
    -- The device's opaque id, made by the server.
    device_id TEXT PRIMARY KEY,
    -- `personal` or `household`.
    device_kind TEXT NOT NULL CHECK (device_kind IN ('personal', 'household')),
    -- The person a personal device belongs to. Null for a household device.
    person_id TEXT REFERENCES people (person_id),
    -- The name of the device.
    device_name TEXT NOT NULL,
    -- The room the device is in, if it has one.
    room TEXT,
    -- What the device can do, as JSON text.
    capabilities_json TEXT NOT NULL,
    -- The SHA-256 of the device's credential, as lowercase hex. The credential itself is not kept.
    credential_hash TEXT NOT NULL UNIQUE,
    -- When the device was registered, in milliseconds since 1970.
    registered_at INTEGER NOT NULL,
    -- When the device was revoked, in milliseconds since 1970. Null while its credential works.
    revoked_at INTEGER
);

CREATE INDEX devices_person ON devices (person_id);

-- The invite codes an admin made for household devices.
CREATE TABLE device_invites (
    -- The six digit code.
    invite_code TEXT PRIMARY KEY,
    -- How many devices the invite may add. Null means unlimited.
    max_devices INTEGER,
    -- Until when the invite works, in milliseconds since 1970. Null means unlimited.
    valid_until INTEGER,
    -- How many devices were approved with this invite so far.
    devices_added INTEGER NOT NULL DEFAULT 0,
    -- The admin who made the invite.
    created_by_person TEXT NOT NULL REFERENCES people (person_id),
    -- When the invite was made, in milliseconds since 1970.
    created_at INTEGER NOT NULL,
    -- When the invite was withdrawn, in milliseconds since 1970. Null while it can be used.
    withdrawn_at INTEGER
);
