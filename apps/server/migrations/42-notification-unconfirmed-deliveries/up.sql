-- Deliveries the server sent and the device has not confirmed yet. Each is
-- sent again when its device connects, in the order it was first sent, until
-- the device confirms it.

CREATE TABLE notification_unconfirmed_deliveries (
    notification_id TEXT NOT NULL REFERENCES notifications (notification_id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    -- How it was sent: silent, sound or spoken.
    arrival TEXT NOT NULL CHECK (arrival IN ('silent', 'sound', 'spoken')),
    -- Made by the server when the delivery was first sent; a resend keeps it.
    -- The device confirms by it, and alerts once per delivery id.
    delivery_id TEXT NOT NULL,
    PRIMARY KEY (notification_id, device_id)
);

-- A held delivery that was sent before (a resend that waits for quiet hours to
-- end) keeps its delivery id. Empty for one never sent.
ALTER TABLE notification_deliveries ADD COLUMN delivery_id TEXT;
