-- Which of its assistants a device shows and talks to. An id that is no longer on the
-- device is passed over when it is read.

-- The assistant last picked from the menu on the name.
ALTER TABLE device_settings ADD COLUMN last_picked_assistant_id TEXT;
-- The assistant the app starts with. Not set: the last picked one.
ALTER TABLE device_settings ADD COLUMN starting_assistant_id TEXT;
-- The assistant the push-to-talk key talks to. Not set: the last picked one.
ALTER TABLE device_settings ADD COLUMN push_to_talk_assistant_id TEXT;
