-- The id this device has on the server it is signed in to. One row. The
-- device keeps it so it can ring its own timers while the server is out of reach.

CREATE TABLE signed_in_device (
    -- Always 1: there is one row.
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- The device's id, as the server gave it in the welcome or the grant.
    device_id TEXT NOT NULL,
    -- When the device last heard its id, in milliseconds since 1970.
    signed_in_at INTEGER NOT NULL
);
