-- The event logs: one log for the household and one per person.
-- `log` is `household` or `person:<id>`.
CREATE TABLE events (
    -- Which log the event is in: `household` or `person:<id>`.
    log TEXT NOT NULL,
    -- The event's place in its log: 1 for the first event, then counting up.
    seq INTEGER NOT NULL,
    -- What kind of event it is, for example `settings.changed`.
    kind TEXT NOT NULL,
    -- The key of the one record the event is about, if any (one setting, one list).
    record_key TEXT,
    -- The person who made the event, if a person did.
    by_person TEXT,
    -- When the event was stored, in milliseconds since 1970.
    at INTEGER NOT NULL,
    -- The event's own content, as JSON text.
    event_json TEXT NOT NULL,
    -- The id the device gave the change. A resend with the same id stores nothing new.
    change_id TEXT,
    PRIMARY KEY (log, seq)
);

CREATE UNIQUE INDEX events_change ON events (log, change_id) WHERE change_id IS NOT NULL;
CREATE INDEX events_record_key ON events (log, record_key);

-- The version each record is at now: the seq of the event that last changed it.
-- A change based on an older version is refused.
CREATE TABLE record_versions (
    -- The log the record lives in.
    log TEXT NOT NULL,
    -- The key of the record.
    record_key TEXT NOT NULL,
    -- The seq of the event that last changed the record.
    version INTEGER NOT NULL,
    PRIMARY KEY (log, record_key)
);

-- How far each device has stored each log.
CREATE TABLE positions (
    -- The device that stored the log.
    device TEXT NOT NULL,
    -- The log the device follows.
    log TEXT NOT NULL,
    -- The seq of the last event of that log the device has stored.
    seq INTEGER NOT NULL,
    PRIMARY KEY (device, log)
);

-- Who else may read a record of a person's log.
CREATE TABLE shares (
    -- The person whose log holds the record.
    owner TEXT NOT NULL,
    -- The key of the shared record.
    record_key TEXT NOT NULL,
    -- The person who may read the record.
    shared_with TEXT NOT NULL,
    PRIMARY KEY (owner, record_key, shared_with)
);
