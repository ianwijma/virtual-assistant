-- Deliveries, changes and removals the server sent and the device has not
-- confirmed yet. Each is sent again when its device connects, in the order it
-- was first sent, until the device confirms it. A delivery that waits for
-- quiet hours or a snooze to end stays here, with its delivery id. A removal
-- outlives its notification, so the table does not refer to `notifications`:
-- the hub drops the rows of a notification itself.

CREATE TABLE notification_unconfirmed_deliveries (
    -- Made by the server when the message was first sent; a resend keeps it.
    -- The device confirms by it, and alerts once per delivery id.
    delivery_id TEXT PRIMARY KEY,
    notification_id TEXT NOT NULL,
    device_id TEXT NOT NULL,
    -- What was sent: a new notification, a change or a removal.
    message_type TEXT NOT NULL CHECK (message_type IN ('delivered', 'changed', 'removed')),
    -- How a new notification was sent: silent, sound or spoken. Empty for a
    -- change or a removal.
    arrival TEXT CHECK (arrival IN ('silent', 'sound', 'spoken')),
    -- How often it was sent again on a live connection without a receipt.
    -- After six tries it no longer takes one of the device's 128 places; it
    -- is still sent again, every hour and on every connection.
    live_tries INTEGER NOT NULL DEFAULT 0 CHECK (live_tries >= 0),
    CHECK ((message_type = 'delivered') = (arrival IS NOT NULL))
);
