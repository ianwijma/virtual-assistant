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

-- How it went to put the pictures of a report into its issue, one row for each report
-- that was sent with pictures.
CREATE TABLE feedback_picture_uploads (
    report_key TEXT PRIMARY KEY REFERENCES feedback_reports (report_key) ON DELETE CASCADE,
    -- `left_out`: it failed, and an admin chose to leave it at that.
    upload_state TEXT NOT NULL
        CHECK (upload_state IN ('running', 'added', 'failed', 'left_out')),
    -- Why it failed, for the admin. Null when it did not.
    failure_text TEXT,
    -- When the state was written, in milliseconds since 1970.
    changed_at INTEGER NOT NULL
);
