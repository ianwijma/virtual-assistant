-- The microphone this desktop records from, when the person chose one. At most
-- one row; no row means the system default microphone. Kept on the device only.

CREATE TABLE chosen_microphones (
    -- Always 1: there is one row.
    chosen_microphone_slot INTEGER PRIMARY KEY CHECK (chosen_microphone_slot = 1),
    -- The name of the input, as the sound library lists it.
    microphone_name TEXT NOT NULL,
    -- When the person chose it, in milliseconds since 1970.
    chosen_at INTEGER NOT NULL
);
