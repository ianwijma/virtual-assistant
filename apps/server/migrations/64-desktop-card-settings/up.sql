-- Whether the card of a clipboard item sent to a desktop has a sound. Not set means on.
ALTER TABLE device_settings ADD COLUMN clipboard_arrival_sound INTEGER CHECK (clipboard_arrival_sound IN (0, 1));

-- What a click on a desktop's card of a ringing timer does. Not set means stop.
ALTER TABLE device_settings ADD COLUMN timer_card_click TEXT CHECK (timer_card_click IN ('stop', 'open_timers'));
