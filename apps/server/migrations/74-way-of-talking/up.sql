-- How the assistants talk: a text in the instructions of the model.

-- The household's words, for every assistant without its own. Null means the
-- words that come with Heem, so a better text in a later version reaches the
-- household.
ALTER TABLE household_settings ADD COLUMN assistant_way_of_talking TEXT;

-- 1 while the household's time zone was taken from a device and no admin has saved
-- it. Null or 0 once somebody chose it, or while there is none.
ALTER TABLE household_settings ADD COLUMN household_time_zone_from_device INTEGER
    CHECK (household_time_zone_from_device IN (0, 1));

-- One assistant's own words. Null means the household's.
ALTER TABLE assistants ADD COLUMN way_of_talking_text TEXT;
