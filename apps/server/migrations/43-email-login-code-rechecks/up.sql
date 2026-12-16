-- A new email whose notification went out while the AI's check for a login
-- code did not finish (a time limit or an error): a row each. A later look
-- checks again, a few times at most, so Copy code can still appear.

CREATE TABLE email_login_code_rechecks (
    email_id TEXT PRIMARY KEY REFERENCES emails (email_id) ON DELETE CASCADE,
    failed_checks INTEGER NOT NULL
);
