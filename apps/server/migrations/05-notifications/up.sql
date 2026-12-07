-- The notifications the hub keeps, so they survive a restart. Routing rules and
-- quiet hours are not stored here: they come from settings.

CREATE TABLE notifications (
    -- The notification's opaque id, made by the server.
    notification_id TEXT PRIMARY KEY,
    -- The person it is for. Null for a notification of the household.
    owner_person_id TEXT,
    notification_kind TEXT NOT NULL CHECK (notification_kind IN (
        'notification', 'reminder', 'approval', 'question', 'timer', 'refused_change',
        'voice_match_report'
    )),
    -- Where it comes from, for example `assistant` or the forwarding application.
    source_name TEXT NOT NULL,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    -- When it arrived, in milliseconds since 1970.
    arrived_at INTEGER NOT NULL,
    section TEXT NOT NULL CHECK (section IN ('needs_attention', 'being_worked_on', 'settled')),
    -- 1 when it must be answered before it can be acknowledged.
    needs_answer INTEGER NOT NULL CHECK (needs_answer IN (0, 1)),
    -- Hidden until then, in milliseconds since 1970. Null when not snoozed.
    snoozed_until INTEGER,
    -- The answer, once given.
    answer_text TEXT,
    -- Where it was forwarded from. All three are null when it was not forwarded.
    origin_device_id TEXT,
    origin_application TEXT,
    origin_source_key TEXT,
    -- 1 while an action for the source device waits until that device is back.
    waiting_for_source INTEGER NOT NULL CHECK (waiting_for_source IN (0, 1))
);

-- A person who has seen a notification.
CREATE TABLE notification_seen_marks (
    notification_id TEXT NOT NULL REFERENCES notifications (notification_id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    PRIMARY KEY (notification_id, person_id)
);

-- A person a routing rule handed a notification to.
CREATE TABLE notification_reached_people (
    notification_id TEXT NOT NULL REFERENCES notifications (notification_id) ON DELETE CASCADE,
    person_id TEXT NOT NULL,
    PRIMARY KEY (notification_id, person_id)
);

-- A device a notification was sent to (`sent`), or is waiting to be sent to
-- because of quiet hours or a snooze (`held`). A sent delivery has no arrival.
CREATE TABLE notification_deliveries (
    notification_id TEXT NOT NULL REFERENCES notifications (notification_id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    delivery_state TEXT NOT NULL CHECK (delivery_state IN ('sent', 'held')),
    arrival TEXT CHECK (arrival IN ('silent', 'sound', 'spoken')),
    PRIMARY KEY (notification_id, device_id, delivery_state)
);

-- What waits for a device that is offline, in the order it was queued.
CREATE TABLE notification_queued_messages (
    queued_message_id INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id TEXT NOT NULL,
    -- The protocol type of the message, for example `notifications.changed`.
    message_type TEXT NOT NULL CHECK (message_type IN (
        'notifications.delivered', 'notifications.changed', 'notifications.removed',
        'notifications.source_action'
    )),
    -- The message as JSON text.
    message_body TEXT NOT NULL
);
