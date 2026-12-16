-- The login code of a kept email, found once when it arrived: a row each.
-- Copy code only looks it up. It goes when the email goes, and is never logged.

CREATE TABLE email_login_codes (
    email_id TEXT PRIMARY KEY REFERENCES emails (email_id) ON DELETE CASCADE,
    login_code TEXT NOT NULL
);
