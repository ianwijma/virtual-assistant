-- The digest email: what a person missed, by email once an hour or once a day.

-- Each person's own choice. Empty: no digest.
ALTER TABLE person_settings ADD COLUMN digest_frequency TEXT
    CHECK (digest_frequency IN ('off', 'hourly', 'daily'));
-- When the daily one comes, as a minute of the day at home. Empty: 08:00.
ALTER TABLE person_settings ADD COLUMN digest_daily_minute INTEGER
    CHECK (digest_daily_minute BETWEEN 0 AND 1439);

-- The night, for everyone: no hourly digest between these minutes of the day at home.
-- Empty: 22:00 to 07:00. Both the same: no night.
ALTER TABLE household_settings ADD COLUMN digest_night_starts_minute INTEGER
    CHECK (digest_night_starts_minute BETWEEN 0 AND 1439);
ALTER TABLE household_settings ADD COLUMN digest_night_ends_minute INTEGER
    CHECK (digest_night_ends_minute BETWEEN 0 AND 1439);

-- Up to when a person's digests went. The next one starts there. A row for each person
-- with a digest: it is made when they switch it on, and goes when they switch it off.
CREATE TABLE digest_progress (
    person_id TEXT PRIMARY KEY NOT NULL REFERENCES people (person_id) ON DELETE CASCADE,
    -- In milliseconds since 1970.
    covered_until INTEGER NOT NULL
);

-- The digest of a person that is on its way: made before the mail server gets it, and
-- removed once it took it, so that a restart or an outage loses none. It holds the time
-- it is about, never its words: those are made again for each try.
CREATE TABLE digest_sends (
    -- Also the name of the email (its Message-ID), the same for each try: a mail provider
    -- that gets it twice can tell.
    digest_id TEXT PRIMARY KEY NOT NULL,
    -- One at a time for each person.
    person_id TEXT NOT NULL UNIQUE REFERENCES people (person_id) ON DELETE CASCADE,
    -- What happened after this, up to and including `covered_until`.
    covered_from INTEGER NOT NULL,
    covered_until INTEGER NOT NULL,
    failed_tries INTEGER NOT NULL DEFAULT 0,
    -- 1: the mail server refused the last try, so the digest certainly did not go out. The
    -- next one then takes its time over. 0 after an answer that got lost.
    is_refused INTEGER NOT NULL DEFAULT 0 CHECK (is_refused IN (0, 1)),
    -- Not tried before this time. Empty: not tried again, as it was refused for good.
    next_try_at INTEGER,
    CHECK (is_refused = 1 OR next_try_at IS NOT NULL)
);
