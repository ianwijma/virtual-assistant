-- A forwarded notification whose application takes a reply to it: a row each. The reply is
-- offered, not required (`notifications.needs_answer` says that).

CREATE TABLE notification_reply_marks (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE
);
