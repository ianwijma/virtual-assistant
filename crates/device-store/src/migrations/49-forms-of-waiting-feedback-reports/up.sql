-- A report can wait on a web app too. The check on the form of its device knew only
-- a phone, a tablet and a desktop.

-- What a device can be. A new form is a new row, not a new CHECK.
CREATE TABLE device_form_names (
    device_form TEXT PRIMARY KEY NOT NULL
);

INSERT INTO device_form_names (device_form)
    VALUES ('phone'), ('tablet'), ('desktop'), ('web_app'), ('admin_panel');

-- A check cannot be changed, so the table is made again, with those that name it.
CREATE TABLE waiting_feedback_reports_rebuilt (
    device_report_key TEXT PRIMARY KEY NOT NULL,
    report_kind TEXT NOT NULL CHECK (report_kind IN ('bug_report', 'suggestion')),
    words TEXT NOT NULL,
    app_version TEXT NOT NULL,
    device_form TEXT NOT NULL REFERENCES device_form_names (device_form),
    written_at_ms INTEGER NOT NULL
);

INSERT INTO waiting_feedback_reports_rebuilt
    (device_report_key, report_kind, words, app_version, device_form, written_at_ms)
SELECT device_report_key, report_kind, words, app_version, device_type, written_at_ms
FROM waiting_feedback_reports ORDER BY rowid;

CREATE TABLE waiting_feedback_report_log_lines_rebuilt (
    device_report_key TEXT NOT NULL
        REFERENCES waiting_feedback_reports_rebuilt (device_report_key) ON DELETE CASCADE,
    line_position INTEGER NOT NULL,
    log_line TEXT NOT NULL,
    PRIMARY KEY (device_report_key, line_position)
);

INSERT INTO waiting_feedback_report_log_lines_rebuilt
    (device_report_key, line_position, log_line)
SELECT device_report_key, line_position, log_line FROM waiting_feedback_report_log_lines;

CREATE TABLE waiting_feedback_report_pictures_rebuilt (
    device_report_key TEXT NOT NULL
        REFERENCES waiting_feedback_reports_rebuilt (device_report_key) ON DELETE CASCADE,
    picture_position INTEGER NOT NULL,
    -- The picture file as base64, as it is sent.
    picture_base64 TEXT NOT NULL,
    PRIMARY KEY (device_report_key, picture_position)
);

INSERT INTO waiting_feedback_report_pictures_rebuilt
    (device_report_key, picture_position, picture_base64)
SELECT device_report_key, picture_position, picture_base64 FROM waiting_feedback_report_pictures;

DROP TABLE waiting_feedback_report_pictures;
DROP TABLE waiting_feedback_report_log_lines;
DROP TABLE waiting_feedback_reports;

ALTER TABLE waiting_feedback_reports_rebuilt RENAME TO waiting_feedback_reports;
ALTER TABLE waiting_feedback_report_log_lines_rebuilt RENAME TO waiting_feedback_report_log_lines;
ALTER TABLE waiting_feedback_report_pictures_rebuilt RENAME TO waiting_feedback_report_pictures;
