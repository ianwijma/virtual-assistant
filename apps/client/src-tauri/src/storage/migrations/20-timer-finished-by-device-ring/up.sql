-- 1 when the timer is done because a device rang it and nobody stopped it.
-- Only then does a done timer take "+1 minute" or "Restart".
ALTER TABLE timers ADD COLUMN finished_by_device_ring INTEGER NOT NULL DEFAULT 0
    CHECK (finished_by_device_ring IN (0, 1));
