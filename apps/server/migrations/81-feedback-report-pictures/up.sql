-- The pictures people added to a feedback report, one row for each. The file itself is
-- in the data folder. It holds only what is seen: the server made it anew, without the
-- place, the device and the time a photo can carry.

CREATE TABLE feedback_report_pictures (
    report_key TEXT NOT NULL REFERENCES feedback_reports (report_key) ON DELETE CASCADE,
    -- The place in the report, from 0.
    picture_position INTEGER NOT NULL,
    -- The name of the JPEG file in the folder `feedback-pictures`.
    picture_file_name TEXT NOT NULL UNIQUE,
    width_pixels INTEGER NOT NULL,
    height_pixels INTEGER NOT NULL,
    -- The admin who left it out of the issue. Null: it goes with the issue.
    removed_by_person_key TEXT,
    -- When that was, in milliseconds since 1970.
    removed_at INTEGER,
    PRIMARY KEY (report_key, picture_position)
);
