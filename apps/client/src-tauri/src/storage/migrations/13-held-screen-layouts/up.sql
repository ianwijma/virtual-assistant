-- The screen layouts the server sent that this device holds, one row per
-- screen: the newest kept. The layouts bundled in the app are not stored.

CREATE TABLE held_screen_layouts (
    -- Our screen's name, for example `timers` or `lists`.
    screen TEXT PRIMARY KEY,
    -- The version of the layout; it rises by one with each change.
    layout_version INTEGER NOT NULL,
    -- The lowest A2UI catalog version the layout needs.
    min_a2ui_catalog INTEGER NOT NULL,
    -- The layout, as A2UI 1.0 JSON text.
    a2ui_layout TEXT NOT NULL,
    -- When the device received it, in unix milliseconds.
    received_at INTEGER NOT NULL
) WITHOUT ROWID;
