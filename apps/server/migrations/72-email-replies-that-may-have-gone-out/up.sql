-- The notification of an email a reply to which may have gone out: the mail server, or this
-- server, stopped while it was handed over. A row each. It goes once a reply went out for sure.

CREATE TABLE notification_maybe_sent_reply_marks (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE
);
