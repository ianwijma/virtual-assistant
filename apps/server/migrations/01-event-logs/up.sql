-- The event logs: one log for the household and one per person.
-- `log` is `household` or `person:<id>`.
CREATE TABLE events (
    log TEXT NOT NULL,
    seq INTEGER NOT NULL,
    kind TEXT NOT NULL,
    thing TEXT,
    by_person TEXT,
    at INTEGER NOT NULL,
    data TEXT NOT NULL,
    change_id TEXT,
    PRIMARY KEY (log, seq)
);

CREATE UNIQUE INDEX events_change ON events (log, change_id) WHERE change_id IS NOT NULL;
CREATE INDEX events_thing ON events (log, thing);

-- The version of each thing: the seq of the event that last changed it.
CREATE TABLE things (
    log TEXT NOT NULL,
    thing TEXT NOT NULL,
    version INTEGER NOT NULL,
    PRIMARY KEY (log, thing)
);

-- How far each device has stored each log.
CREATE TABLE positions (
    device TEXT NOT NULL,
    log TEXT NOT NULL,
    seq INTEGER NOT NULL,
    PRIMARY KEY (device, log)
);

-- Who else may read a thing of a person's log.
CREATE TABLE shares (
    owner TEXT NOT NULL,
    thing TEXT NOT NULL,
    shared_with TEXT NOT NULL,
    PRIMARY KEY (owner, thing, shared_with)
);
