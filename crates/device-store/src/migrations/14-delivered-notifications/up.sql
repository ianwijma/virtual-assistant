-- The notifications the server delivered to this device, one row per
-- notification, as the server last told them (delivered, then changed). The
-- launcher's notification centre reads them after a restart. Nothing is pruned:
-- no retention is recorded. A row goes when the server removes the
-- notification. Emptied with the other synced state at sign-out or another server.

CREATE TABLE delivered_notifications (
    -- The id of the notification.
    notification_id TEXT PRIMARY KEY NOT NULL,
    -- When it arrived, in milliseconds. The rows are read in this order.
    arrived_at_ms INTEGER NOT NULL,
    -- The whole notification as the server sent it, as JSON.
    notification_json TEXT NOT NULL
) WITHOUT ROWID;

CREATE INDEX delivered_notifications_by_arrival ON delivered_notifications (arrived_at_ms);
