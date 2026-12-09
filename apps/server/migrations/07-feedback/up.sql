-- Bug reports and feature suggestions people give the assistant, kept until an
-- admin reviews them and sends them to GitHub as an issue.

CREATE TABLE feedback_reports (
    -- The report's opaque key, made by the server.
    report_key TEXT PRIMARY KEY,
    report_kind TEXT NOT NULL CHECK (report_kind IN ('bug_report', 'suggestion')),
    title TEXT NOT NULL,
    -- What the person said. It is never changed.
    words TEXT NOT NULL,
    -- Null when the voice was not recognised: a guest.
    filed_by_person_key TEXT,
    -- The name shown in the issue. `a guest` when nobody is known.
    filed_by_name TEXT NOT NULL,
    filed_from_device_key TEXT NOT NULL,
    -- When it was filed, in milliseconds since 1970.
    filed_at INTEGER NOT NULL,
    -- `sending` is held while the issue is being created, so a report is sent once.
    report_status TEXT NOT NULL
        CHECK (report_status IN ('waiting_for_review', 'sending', 'sent')),
    -- Goes up on every removal and undo, so a preview the admin looked at can be
    -- told from a changed report.
    review_revision INTEGER NOT NULL DEFAULT 0,
    sent_by_person_key TEXT,
    sent_at INTEGER,
    issue_number INTEGER,
    issue_url TEXT,
    issue_repository TEXT
);

-- What the server attached to a report. An admin can remove a line before it is
-- sent, and put it back. Nothing is deleted.
CREATE TABLE feedback_attachments (
    report_key TEXT NOT NULL REFERENCES feedback_reports (report_key) ON DELETE CASCADE,
    attachment_position INTEGER NOT NULL,
    attachment_kind TEXT NOT NULL CHECK (attachment_kind IN ('fact', 'log_line')),
    -- The name of a fact, for example `App version`. Null for a log line.
    fact_label TEXT,
    attachment_text TEXT NOT NULL,
    removed_by_person_key TEXT,
    -- When it was removed, in milliseconds since 1970.
    removed_at INTEGER,
    -- 1 when "remove all logs" removed the line, so its undo puts back only those.
    removed_with_all_logs INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (report_key, attachment_position)
);
