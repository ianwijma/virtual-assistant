-- The announcement of a household device that waits for an admin, so that it can
-- announce itself again after a restart. One row at most: it goes with the write
-- that keeps the sign-in.
CREATE TABLE waiting_household_registration (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- The secret of `signin.waiting`, which shows home that the request is ours.
    waiting_token TEXT NOT NULL,
    device_name TEXT NOT NULL,
    -- Empty: the device was given no room.
    room_name TEXT
);
