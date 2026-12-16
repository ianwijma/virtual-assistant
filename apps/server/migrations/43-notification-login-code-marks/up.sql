-- A new email's notification whose email holds a login code: a row each. The
-- code itself is not here; a device asks for it with `email.login_code.get`.

CREATE TABLE notification_login_code_marks (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE
);
