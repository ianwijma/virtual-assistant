-- Signing in with Google. The household registers its own app at Google. The app's secret
-- is in the vault.

-- One row at most.
CREATE TABLE google_sign_in_settings (
    settings_row INTEGER PRIMARY KEY NOT NULL CHECK (settings_row = 1),
    -- The id Google gave the household's app.
    client_id TEXT NOT NULL
);

-- The Google accounts a person linked, each with another address than the one they sign in
-- with. An account signs in one person.
CREATE TABLE person_google_accounts (
    -- Google's own id of the account. It never changes and is never used again.
    google_account_id TEXT PRIMARY KEY NOT NULL,
    person_id TEXT NOT NULL REFERENCES people (person_id) ON DELETE CASCADE,
    -- Its address when it was linked, to show. Google says it can change.
    account_email TEXT NOT NULL,
    -- In milliseconds since 1970.
    linked_at INTEGER NOT NULL
);

CREATE INDEX person_google_accounts_person ON person_google_accounts (person_id);
