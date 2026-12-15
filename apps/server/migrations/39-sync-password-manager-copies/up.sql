-- Whether a device syncs the copies a password manager makes. Not set means off.
ALTER TABLE device_settings ADD COLUMN sync_password_manager_copies INTEGER CHECK (sync_password_manager_copies IN (0, 1));
