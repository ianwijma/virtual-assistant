-- Which device pushed a timer event. A device's offline chain (a timer it set,
-- then edits of it) is based on a version older than the record's own, only
-- because of the device's own earlier changes: this tells them apart from the
-- changes of other devices.
CREATE TABLE timer_change_devices (
    -- The log the event is in: `household` or `person:<id>`.
    log TEXT NOT NULL,
    -- The event's place in its log.
    seq INTEGER NOT NULL,
    -- The device that pushed it.
    device_id TEXT NOT NULL,
    PRIMARY KEY (log, seq)
);
