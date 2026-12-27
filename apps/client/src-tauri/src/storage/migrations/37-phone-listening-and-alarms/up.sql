-- When a personal phone or tablet hears the wake word. One row; no row means
-- how a phone starts: only while the app is open.
CREATE TABLE phone_listening_setting (
    -- Always 1: there is one row.
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- 1 when it hears the wake word while the app is on the screen.
    while_app_open INTEGER NOT NULL CHECK (while_app_open IN (0, 1)),
    -- 1 when it hears it while the app is not on the screen, or swiped away.
    while_app_closed INTEGER NOT NULL CHECK (while_app_closed IN (0, 1)),
    -- 1 when it hears it while the device is locked.
    while_locked INTEGER NOT NULL CHECK (while_locked IN (0, 1)),
    -- When the person last changed it, in milliseconds since 1970.
    changed_at INTEGER NOT NULL
);

-- How an alarm or a timer rings on this phone. One row; no row means how a
-- phone starts: as Android's own alarm clock does.
CREATE TABLE phone_alarm_setting (
    -- Always 1: there is one row.
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- 1 when it also rings while Do Not Disturb blocks alarms.
    rings_through_do_not_disturb INTEGER NOT NULL
        CHECK (rings_through_do_not_disturb IN (0, 1)),
    -- When the person last changed it, in milliseconds since 1970.
    changed_at INTEGER NOT NULL
);

-- Whether the voice of the person signed in on this device is recorded, as the
-- server last said. One row; no row means that it is not known, which counts
-- as not recorded. It goes with the sign-in.
CREATE TABLE own_voice_recorded (
    -- Always 1: there is one row.
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- 1 when the voice is recorded.
    voice_recorded INTEGER NOT NULL CHECK (voice_recorded IN (0, 1)),
    -- When the server said so, in milliseconds since 1970.
    told_at INTEGER NOT NULL
);

-- The server's refusal of the sign-in this phone keeps: it was removed there,
-- and nothing of it rings any more, also after a restart without a connection.
-- One row; no row means that it is not refused. It goes when the server signs
-- the phone in again.
CREATE TABLE sign_in_refusals (
    -- Always 1: there is one row.
    id INTEGER PRIMARY KEY CHECK (id = 1),
    -- When the server refused it, in milliseconds since 1970.
    refused_at INTEGER NOT NULL
);

-- When the person snoozed the ring that came back, in milliseconds since 1970.
-- Null for one that was not snoozed. A stop from before that moment, that
-- arrives late, leaves it.
ALTER TABLE timer_device_rings ADD COLUMN snoozed_at INTEGER;
