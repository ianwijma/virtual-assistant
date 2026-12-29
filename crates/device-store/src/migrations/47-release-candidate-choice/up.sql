-- Whether the desktop app may offer a release candidate as its update. One row
-- at most: without it the switch is on when the installed version is a
-- candidate and off when it is a release.

CREATE TABLE release_candidate_choices (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    -- The switch as the person left it: 1 when candidates are offered.
    release_candidates_allowed INTEGER NOT NULL CHECK (release_candidates_allowed IN (0, 1)),
    -- When the person last moved the switch, in milliseconds since 1970.
    chosen_at INTEGER NOT NULL
);
