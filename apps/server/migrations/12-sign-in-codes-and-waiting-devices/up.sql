-- The sign-in codes that were made and not used yet, and the household
-- devices that wait for an admin's approval, so a restart loses none.

-- Where a code comes from. A new source is a new row, not a new CHECK:
-- the codes an admin issues add their own row with their package.
CREATE TABLE sign_in_code_sources (
    sign_in_code_source TEXT PRIMARY KEY
);

INSERT INTO sign_in_code_sources (sign_in_code_source) VALUES ('emailed');

-- A code is deleted when it is used; one past its time is swept away.
CREATE TABLE sign_in_codes (
    -- Which issuance this is. Never reused, also not after a restart.
    sign_in_code_id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- The address the code signs in, normalized (lowercase).
    email TEXT NOT NULL,
    -- The six digits.
    sign_in_code TEXT NOT NULL,
    sign_in_code_source TEXT NOT NULL REFERENCES sign_in_code_sources (sign_in_code_source),
    -- How many wrong codes were tried for it. Enough of them lock it until it runs out.
    wrong_tries INTEGER NOT NULL DEFAULT 0,
    -- When it was made, in milliseconds since 1970.
    issued_at INTEGER NOT NULL,
    -- Until when it works, in milliseconds since 1970.
    valid_until INTEGER NOT NULL
);

CREATE INDEX sign_in_codes_by_email ON sign_in_codes (email);
CREATE INDEX sign_in_codes_by_valid_until ON sign_in_codes (valid_until);

-- A household device's request to join. It stays until an admin approves or
-- refuses it, also while the device is away.
CREATE TABLE waiting_devices (
    -- The id the device gets when it is approved, made by the server.
    device_id TEXT PRIMARY KEY,
    -- The name of the device.
    device_name TEXT NOT NULL,
    -- The room the device is in, if it has one.
    room TEXT,
    -- What the device can do, as JSON text.
    capabilities_json TEXT NOT NULL,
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
