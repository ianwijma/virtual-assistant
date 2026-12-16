-- The list a notification opens, when a list was sent to a device.

CREATE TABLE notification_list_refs (
    notification_id TEXT PRIMARY KEY REFERENCES notifications (notification_id) ON DELETE CASCADE,
    -- The list the notification opens.
    list_id TEXT NOT NULL
);
