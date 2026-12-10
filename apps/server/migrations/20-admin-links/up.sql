-- The codes an admin or a signed-in device makes without a mail, and the
-- one-time links that open the admin panel signed in.

INSERT INTO sign_in_code_sources (sign_in_code_source) VALUES ('admin_issued'), ('from_device');

-- A one-time link. Only the hash of its token is kept. The row is deleted when
-- the link is used; one past its time is swept away.
CREATE TABLE admin_links (
    admin_link_id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- The SHA-256 of the link's token, as lowercase hex. The token itself is not kept.
    link_token_hash TEXT NOT NULL UNIQUE,
    -- The person the link signs in.
    person_id TEXT NOT NULL REFERENCES people (person_id),
    -- The device that made the link.
    issued_by_device TEXT NOT NULL REFERENCES devices (device_id),
    -- When the link was made, in milliseconds since 1970.
    issued_at INTEGER NOT NULL,
    -- Until when the link works, in milliseconds since 1970.
    valid_until INTEGER NOT NULL
);

CREATE INDEX admin_links_by_valid_until ON admin_links (valid_until);
