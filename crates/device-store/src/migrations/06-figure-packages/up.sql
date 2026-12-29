-- The figure packages a device keeps: one row per zip. The zip itself is a
-- file in the `figures` folder next to the database, named `file_name`.

CREATE TABLE figure_packages (
    -- The SHA-256 of the zip, as lower-case hex.
    package_hash TEXT PRIMARY KEY NOT NULL,
    -- The figure, for example `axolotl`.
    figure_id TEXT NOT NULL,
    -- The version of the figure.
    figure_version TEXT NOT NULL,
    -- The size of the zip in bytes.
    byte_size INTEGER NOT NULL,
    -- The zip's file name in the `figures` folder.
    file_name TEXT NOT NULL,
    -- When the zip was kept, in milliseconds since 1970.
    stored_at_ms INTEGER NOT NULL,
    -- When the zip was last read, in milliseconds since 1970.
    last_used_at_ms INTEGER NOT NULL
);

-- The figure the server last told each assistant of this device to show. An
-- assistant told it has no figure has no row.
CREATE TABLE assistant_figures (
    assistant_id TEXT PRIMARY KEY NOT NULL,
    -- The figure, for example `axolotl`.
    figure_id TEXT NOT NULL,
    -- The version of the figure.
    figure_version TEXT NOT NULL,
    -- The SHA-256 of the figure's zip, as lower-case hex.
    package_hash TEXT NOT NULL,
    -- When the device was told, in milliseconds since 1970.
    told_at_ms INTEGER NOT NULL
);

-- The choice made for each option of an assistant's figure.
CREATE TABLE assistant_figure_choices (
    assistant_id TEXT NOT NULL REFERENCES assistant_figures (assistant_id) ON DELETE CASCADE,
    option_name TEXT NOT NULL,
    choice_name TEXT NOT NULL,
    PRIMARY KEY (assistant_id, option_name)
);

CREATE INDEX figure_packages_by_figure ON figure_packages (figure_id);
CREATE INDEX figure_packages_by_last_use ON figure_packages (last_used_at_ms);
