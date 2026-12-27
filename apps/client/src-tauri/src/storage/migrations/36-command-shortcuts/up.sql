-- The global shortcuts that run a command of the app from anywhere, such as
-- opening the launcher or muting the microphone. A row for each command whose
-- shortcut the person changed: without a row a command has the shortcut it
-- starts with (Ctrl+Space for the launcher, none for the mute).

CREATE TABLE command_shortcuts (
    -- The command, such as "open_launcher" or "toggle_mute".
    command_name TEXT PRIMARY KEY,
    -- The shortcut as the global shortcut parser reads it, such as
    -- "Control+Space". NULL when the person removed it.
    key_combination TEXT UNIQUE,
    -- When the person chose or removed it, in milliseconds since 1970.
    chosen_at INTEGER NOT NULL
);
