-- The newest layout of each of our screens, as A2UI 1.0 JSON. One row for each
-- screen; only the newest version is kept. Devices that hold an older version
-- are sent this one.

CREATE TABLE screen_layouts (
    screen TEXT PRIMARY KEY,
    layout_version INTEGER NOT NULL CHECK (layout_version >= 1),
    min_a2ui_catalog INTEGER NOT NULL,
    a2ui_layout_json TEXT NOT NULL,
    published_at INTEGER NOT NULL
);
