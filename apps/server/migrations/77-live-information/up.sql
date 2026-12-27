-- The household's web search. One row at most: a household has one search server.
CREATE TABLE web_search_settings (
    settings_row INTEGER PRIMARY KEY NOT NULL CHECK (settings_row = 1),
    -- The address of the household's SearXNG. NULL: no web search.
    searxng_base_url TEXT,
    -- The most searches in one day, for everyone together. NULL: no limit.
    searches_per_day_limit INTEGER CHECK (searches_per_day_limit > 0)
);

-- How many searches were made on a day, to hold them to the limit. Never what was
-- searched for, or by whom. The rows of earlier days are removed.
CREATE TABLE web_search_days (
    -- The day in the household's time zone, as YYYY-MM-DD.
    search_day TEXT PRIMARY KEY NOT NULL,
    search_count INTEGER NOT NULL CHECK (search_count >= 0)
);

-- Where the weather comes from. One row at most. The key of OpenWeather is not here:
-- it is in the vault.
CREATE TABLE weather_settings (
    settings_row INTEGER PRIMARY KEY NOT NULL CHECK (settings_row = 1),
    -- `openweather` or `met_norway`. NULL: no weather.
    weather_service TEXT CHECK (weather_service IN ('openweather', 'met_norway')),
    -- The name and contact MET Norway gets with every request, as the admin typed it.
    met_norway_contact TEXT
);

-- The town the household is in, never its address. One row at most. The whole town is
-- kept, so that a later list of towns without it changes nothing.
CREATE TABLE household_town (
    settings_row INTEGER PRIMARY KEY NOT NULL CHECK (settings_row = 1),
    -- The town's number in GeoNames.
    town_id INTEGER NOT NULL,
    town_name TEXT NOT NULL,
    -- Two letters.
    country_code TEXT NOT NULL,
    -- The region in letters, such as a state.
    region_code TEXT,
    -- In degrees, with two decimals.
    latitude REAL NOT NULL,
    longitude REAL NOT NULL,
    -- An IANA name, such as `Europe/Amsterdam`.
    time_zone TEXT NOT NULL
);
