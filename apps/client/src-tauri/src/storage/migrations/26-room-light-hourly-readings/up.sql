-- The lowest and highest room light the tablet read in each hour. The idle
-- screen takes its brightness step from them, so they must survive a restart.
-- Kept on the device and NOT emptied with the synced state at sign-out: it is
-- the device's own, like the launcher uses. Rows older than seven days are
-- deleted on each save.

CREATE TABLE room_light_hourly_readings (
    -- The start of the hour, in milliseconds since the epoch.
    reading_hour_start_ms INTEGER PRIMARY KEY,
    -- The lowest reading of the hour, in lux.
    lowest_lux REAL NOT NULL,
    -- The highest reading of the hour, in lux.
    highest_lux REAL NOT NULL
);
