-- Deliveries the server sent and the device has not confirmed yet. Each is
-- sent again when its device connects, until the device confirms it.

CREATE TABLE notification_unconfirmed_deliveries (
    notification_id TEXT NOT NULL REFERENCES notifications (notification_id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    -- How it was sent: silent, sound or spoken.
    arrival TEXT NOT NULL CHECK (arrival IN ('silent', 'sound', 'spoken')),
    PRIMARY KEY (notification_id, device_id)
);
