-- An admin's edit of the title and the words of a feedback report, one row for each
-- report that was edited. `feedback_reports` keeps what the person wrote. The issue is
-- made from the edit when there is one.

CREATE TABLE feedback_report_text_edits (
    report_key TEXT PRIMARY KEY NOT NULL
        REFERENCES feedback_reports (report_key) ON DELETE CASCADE,
    edited_title TEXT NOT NULL,
    edited_words TEXT NOT NULL,
    -- The admin who edited it last.
    edited_by_person_key TEXT NOT NULL,
    -- When that was, in milliseconds since 1970.
    edited_at INTEGER NOT NULL
);
