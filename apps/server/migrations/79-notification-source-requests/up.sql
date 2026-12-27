-- Requests sent to the device a notification came from, such as a reply for its chat
-- program, that the device has not confirmed yet, the first sent first. One row per
-- request. It is sent again until the device confirms it, so a reply is not lost when the
-- connection breaks as it is sent. A row does not refer to `notifications`: a reply goes
-- out also when the notification is deleted.

CREATE TABLE notification_source_requests (
    -- Made by the server with the request; sent again, it keeps it. The device confirms
    -- by it, and never does the same request twice.
    delivery_id TEXT PRIMARY KEY,
    notification_id TEXT NOT NULL,
    -- The device that is asked.
    device_id TEXT NOT NULL,
    -- The application on it that showed the notification.
    application_name TEXT NOT NULL,
    -- The device's own key for the notification.
    source_key TEXT NOT NULL,
    -- Open the notification there, or reply to it.
    request_type TEXT NOT NULL CHECK (request_type IN ('open', 'reply')),
    -- The words of a reply. Empty for a request to open.
    reply_text TEXT,
    CHECK ((request_type = 'reply') = (reply_text IS NOT NULL))
);

-- A request that waits for a device that is away has its delivery id from now on.
UPDATE notification_queued_messages
SET message_body = json_set(message_body, '$.delivery_id', lower(hex(randomblob(16))))
WHERE message_type = 'notifications.source_action';
