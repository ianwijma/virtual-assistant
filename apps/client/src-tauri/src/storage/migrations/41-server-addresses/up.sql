-- The addresses the server can be reached at, one row for each. They belong to
-- the server's key: another server on one of these addresses has another key.
CREATE TABLE server_addresses (
    server_key_fingerprint TEXT NOT NULL,
    -- A host and port, as the device connects to it.
    server_address TEXT NOT NULL,
    address_kind TEXT NOT NULL CHECK (address_kind IN ('home', 'home_name', 'tailscale')),
    -- The place in the list the server told last. Empty: the server does not
    -- tell this address, and the device was set up with it.
    told_position INTEGER,
    -- When the device last connected at this address. Empty: never.
    last_connected_at_ms INTEGER,
    PRIMARY KEY (server_key_fingerprint, server_address)
) WITHOUT ROWID;
