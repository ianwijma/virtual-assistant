-- 1 when home answered this device without knowing it, such as after an admin
-- removed it. The person stays, to compare with who pairs the device next.
ALTER TABLE signed_in_person ADD COLUMN home_removed_device INTEGER NOT NULL
    DEFAULT 0 CHECK (home_removed_device IN (0, 1));
