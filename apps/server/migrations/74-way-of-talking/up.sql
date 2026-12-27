-- How the assistants talk: a text in the instructions of the model.

-- The household's words, for every assistant without its own. Null means the
-- words that come with Heem, so a better text in a later version reaches the
-- household.
ALTER TABLE household_settings ADD COLUMN assistant_way_of_talking TEXT;

-- 1 while the household's time zone was taken from a device and no admin has saved
-- it. Null or 0 once somebody chose it, or while there is none.
ALTER TABLE household_settings ADD COLUMN household_time_zone_from_device INTEGER
    CHECK (household_time_zone_from_device IN (0, 1));

-- The local day of the last occurrence of an alarm or reminder that rang with the
-- time and days it has now, such as 2027-01-15. A new time zone does not ring that day
-- again. Null before the first ring and after an edit.
ALTER TABLE timers ADD COLUMN last_rang_date TEXT NULL
    CHECK (last_rang_date GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]');

-- One assistant's own words. Null means the household's.
ALTER TABLE assistants ADD COLUMN way_of_talking_text TEXT;
