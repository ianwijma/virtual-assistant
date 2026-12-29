-- The microphone this desktop records from, when the person chose one. At most
-- one row; no row means the system default microphone. Kept on the device only.

CREATE TABLE chosen_microphones (
    -- Always 1: there is one row.
    chosen_microphone_slot INTEGER PRIMARY KEY CHECK (chosen_microphone_slot = 1),
    -- The sound library's stable id of the input. It tells apart two inputs
    -- with the same name, and is what the desktop opens.
    microphone_device_id TEXT NOT NULL,
    -- The name of the input, as the sound library lists it. Shown in the
    -- picker while the input is not listed.
    microphone_name TEXT NOT NULL,
    -- When the person chose it, in milliseconds since 1970.
    chosen_at INTEGER NOT NULL
);
