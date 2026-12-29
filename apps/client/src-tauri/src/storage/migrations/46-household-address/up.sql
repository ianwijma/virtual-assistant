-- A server tells a fourth kind of address: the household's own. SQLite changes
-- a CHECK only by making the table again.
CREATE TABLE server_addresses_with_household (
    server_key_fingerprint TEXT NOT NULL,
    -- A host and port, as the device connects to it.
    server_address TEXT NOT NULL,
    address_kind TEXT NOT NULL
        CHECK (address_kind IN ('household', 'home', 'home_name', 'tailscale')),
    -- The place in the list the server told last. Empty: the server does not
    -- tell this address, and the device was set up with it.
    told_position INTEGER,
    -- When the device last connected at this address. Empty: never.
    last_connected_at_ms INTEGER,
    PRIMARY KEY (server_key_fingerprint, server_address)
) WITHOUT ROWID;

INSERT INTO server_addresses_with_household
    (server_key_fingerprint, server_address, address_kind, told_position, last_connected_at_ms)
SELECT server_key_fingerprint, server_address, address_kind, told_position, last_connected_at_ms
FROM server_addresses;

DROP TABLE server_addresses;
ALTER TABLE server_addresses_with_household RENAME TO server_addresses;
