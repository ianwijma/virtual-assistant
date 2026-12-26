-- Whether a household tablet or phone is held in the app. Not set means on.
ALTER TABLE device_settings ADD COLUMN kiosk_mode INTEGER CHECK (kiosk_mode IN (0, 1));
