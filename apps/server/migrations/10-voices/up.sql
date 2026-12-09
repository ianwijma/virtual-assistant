-- One row per enrolment attempt. The number is never reused (AUTOINCREMENT), so a
-- delete and a new enrolment cannot look like an old attempt. A person's current
-- attempt is their highest number.
CREATE TABLE voice_enrolment_attempts (
    attempt_number INTEGER PRIMARY KEY AUTOINCREMENT,
    person_key TEXT NOT NULL
);
CREATE INDEX voice_enrolment_attempts_person ON voice_enrolment_attempts (person_key);

-- The recordings a person made when enrolling, kept to make the voiceprint again.
CREATE TABLE voice_recordings (
    person_key TEXT NOT NULL,
    recording_position INTEGER NOT NULL,
    -- The attempt that kept these recordings.
    attempt_number INTEGER NOT NULL,
    -- The wake word said, as typed. Null for a sentence.
    wake_word TEXT,
    -- The id of the enrolment sentence read. Null for a wake word.
    sentence_id INTEGER,
    -- The audio frames, encoded by the enrolment module.
    audio_frames BLOB NOT NULL,
    PRIMARY KEY (person_key, recording_position),
    CHECK ((wake_word IS NULL) <> (sentence_id IS NULL))
);

-- One voiceprint per person, made by the speaker matcher.
CREATE TABLE voiceprints (
    person_key TEXT PRIMARY KEY,
    -- The matcher's own bytes.
    voiceprint_bytes BLOB NOT NULL
);

-- A report that a voice was taken for the wrong person. Logged with the summoning decisions.
CREATE TABLE wrong_match_reports (
    report_key INTEGER PRIMARY KEY AUTOINCREMENT,
    reported_at INTEGER NOT NULL,
    device_key TEXT NOT NULL,
    assistant_key TEXT NOT NULL,
    matched_person_key TEXT NOT NULL,
    report_method TEXT NOT NULL CHECK (report_method IN ('touch', 'spoken')),
    -- 1 when a snippet went with the notice. Stays 1 after the snippet is removed.
    snippet_sent INTEGER NOT NULL
);

-- The wake word snippet kept with a report's notice. Removed with the notice, or
-- after 30 days at the latest.
CREATE TABLE wrong_match_snippets (
    report_key INTEGER PRIMARY KEY REFERENCES wrong_match_reports (report_key) ON DELETE CASCADE,
    snippet_frames BLOB NOT NULL,
    kept_until INTEGER NOT NULL
);
CREATE INDEX wrong_match_snippets_kept_until ON wrong_match_snippets (kept_until);
