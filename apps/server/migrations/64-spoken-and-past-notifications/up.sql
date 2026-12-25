-- Notifications that are spoken, and what happens to them once they are settled.

-- The assistant that sent a notification: its voice speaks it. No row when no assistant did.
CREATE TABLE notification_sending_assistants (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE,
    -- Kept when the assistant is removed: another voice speaks then.
    assistant_id TEXT NOT NULL
);

-- A new email's notification whose text may hold a login code, also when none was found for
-- certain: a row each. A household device never gets the text.
CREATE TABLE notification_possible_code_marks (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE
);

-- When a notification was settled. No row while it is not.
CREATE TABLE notification_settlements (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE,
    -- In milliseconds since 1970.
    settled_at INTEGER NOT NULL
);

-- Those settled before this was kept count from their arrival.
INSERT INTO notification_settlements (notification_id, settled_at)
    SELECT notification_id, arrived_at FROM notifications WHERE section = 'settled';

-- The history: the notifications that left Notifications some time after they were settled.
CREATE TABLE past_notifications (
    notification_id TEXT PRIMARY KEY,
    -- The person it was for. Null for a notification of the household.
    owner_person_id TEXT,
    notification_kind TEXT NOT NULL REFERENCES notification_kinds (notification_kind),
    source_name TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    -- The times are in milliseconds since 1970.
    arrived_at INTEGER NOT NULL,
    settled_at INTEGER NOT NULL,
    -- The answer, when one was given, and who gave it.
    answer_text TEXT,
    answered_by_person_id TEXT
);

CREATE INDEX past_notifications_by_owner ON past_notifications (owner_person_id, settled_at);

-- The household devices a person allows to show and say what their notifications hold. No
-- row: the device only says who a notification is for.
CREATE TABLE person_devices_that_say_more (
    person_id TEXT NOT NULL REFERENCES people (person_id) ON DELETE CASCADE,
    device_id TEXT NOT NULL REFERENCES devices (device_id) ON DELETE CASCADE,
    PRIMARY KEY (person_id, device_id)
);
