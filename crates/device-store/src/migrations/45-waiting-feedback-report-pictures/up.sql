-- One row per picture of a report that waits for home, in the order they were added,
-- the first 0. They go with the report once home has it.
CREATE TABLE waiting_feedback_report_pictures (
    device_report_key TEXT NOT NULL
        REFERENCES waiting_feedback_reports (device_report_key) ON DELETE CASCADE,
    picture_position INTEGER NOT NULL,
    -- The picture file as base64, as it is sent.
    picture_base64 TEXT NOT NULL,
    PRIMARY KEY (device_report_key, picture_position)
);
