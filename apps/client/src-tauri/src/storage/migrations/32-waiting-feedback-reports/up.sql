-- One row per bug report or suggestion this device has not been told is filed.
CREATE TABLE waiting_feedback_reports (
    device_report_key TEXT PRIMARY KEY,
    report_kind TEXT NOT NULL CHECK (report_kind IN ('bug_report', 'suggestion')),
    words TEXT NOT NULL,
    app_version TEXT NOT NULL,
    device_type TEXT NOT NULL CHECK (device_type IN ('phone', 'tablet', 'desktop')),
    written_at_ms INTEGER NOT NULL
);

-- One row per log line of a waiting report, the oldest first from 0.
CREATE TABLE waiting_feedback_report_log_lines (
    device_report_key TEXT NOT NULL
        REFERENCES waiting_feedback_reports (device_report_key) ON DELETE CASCADE,
    line_position INTEGER NOT NULL,
    log_line TEXT NOT NULL,
    PRIMARY KEY (device_report_key, line_position)
);
