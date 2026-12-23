-- The feedback report a notification is about, one row each.

CREATE TABLE notification_feedback_reports (
    notification_id TEXT PRIMARY KEY NOT NULL
        REFERENCES notifications (notification_id) ON DELETE CASCADE,
    -- The report the notification opens.
    report_key TEXT NOT NULL
        REFERENCES feedback_reports (report_key) ON DELETE CASCADE
);
