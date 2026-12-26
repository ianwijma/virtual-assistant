-- How the assistants talk: a text in the instructions of the model.

-- The household's words, for every assistant without its own. Null means the
-- words that come with Heem, so a better text in a later version reaches the
-- household.
ALTER TABLE household_settings ADD COLUMN assistant_way_of_talking TEXT;

-- One assistant's own words. Null means the household's.
ALTER TABLE assistants ADD COLUMN way_of_talking_text TEXT;
