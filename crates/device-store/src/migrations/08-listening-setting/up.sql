-- The listening setting of this desktop: whether it listens always. One row;
-- no row means off, which is how a desktop starts.

CREATE TABLE listening_setting (
    -- Always 1: there is one row.
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- 1 when the desktop listens always (while the computer is unlocked).
    always_listening_on INTEGER NOT NULL CHECK (always_listening_on IN (0, 1)),
    -- When the person last changed it, in milliseconds since 1970.
    changed_at INTEGER NOT NULL
);

-- The global shortcuts that hold the microphone open while pressed
-- (push-to-talk). None at first. A row each, so a later feature can allow
-- more than one.
CREATE TABLE push_to_talk_shortcuts (
    -- The shortcut as the global shortcut parser reads it, such as
    -- "Control+Shift+Space".
    key_combination TEXT PRIMARY KEY,
    -- When the person chose it, in milliseconds since 1970.
    chosen_at INTEGER NOT NULL
);
