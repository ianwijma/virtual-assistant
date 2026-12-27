-- The microphones that once gave sound on this device, one row each. A
-- household computer says that its microphone is gone only when it had one that
-- worked. Kept on the device only.

CREATE TABLE heard_microphones (
    -- The sound library's id of the chosen input, as in `chosen_microphones`.
    -- Empty for the system default.
    microphone_device_id TEXT PRIMARY KEY NOT NULL,
    -- When it was first heard, in milliseconds since 1970.
    first_heard_at INTEGER NOT NULL
);
