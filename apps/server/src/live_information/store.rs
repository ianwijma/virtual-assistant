//! Where the settings of live information are kept. The key of a weather service is
//! not: it is in the vault.

use heem_core::ports::PortError;
use heem_protocol::live_information::{TownSummary, WeatherService};
use rusqlite::{Connection, OptionalExtension, params};

use super::towns::Town;
use crate::db::Database;

/// The settings as stored.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoredSettings {
    /// The address of the household's SearXNG.
    pub searxng_base_url: Option<String>,
    /// The most searches in one day.
    pub searches_per_day_limit: Option<u32>,
    /// Where the weather comes from.
    pub weather_service: Option<WeatherService>,
    /// What MET Norway gets with every request.
    pub met_norway_contact: Option<String>,
    /// The town of the household.
    pub household_town: Option<Town>,
}

/// The text a weather service is stored as.
fn service_name(service: WeatherService) -> &'static str {
    match service {
        WeatherService::OpenWeather => "openweather",
        WeatherService::MetNorway => "met_norway",
    }
}

/// The weather service a stored text stands for.
fn parse_service(name: &str) -> Option<WeatherService> {
    match name {
        "openweather" => Some(WeatherService::OpenWeather),
        "met_norway" => Some(WeatherService::MetNorway),
        _ => None,
    }
}

/// The tables of live information.
pub struct LiveInformationStore {
    db: Database,
}

impl LiveInformationStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// The settings. Nothing is set up at first.
    pub fn read(&self) -> Result<StoredSettings, PortError> {
        self.db.with(|connection| {
            let search = connection
                .query_row(
                    "SELECT searxng_base_url, searches_per_day_limit FROM web_search_settings",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let weather: Option<(Option<String>, Option<String>)> = connection
                .query_row(
                    "SELECT weather_service, met_norway_contact FROM weather_settings",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let household_town = connection
                .query_row(
                    "SELECT town_id, town_name, country_code, region_code, latitude, longitude, \
                     time_zone FROM household_town",
                    [],
                    |row| {
                        Ok(Town {
                            summary: TownSummary {
                                town_id: row.get(0)?,
                                town_name: row.get(1)?,
                                country_code: row.get(2)?,
                                region_code: row.get(3)?,
                            },
                            latitude: row.get(4)?,
                            longitude: row.get(5)?,
                            time_zone: row.get(6)?,
                        })
                    },
                )
                .optional()?;
            let (searxng_base_url, searches_per_day_limit) = search.unwrap_or_default();
            let (service, met_norway_contact) = weather.unwrap_or_default();
            Ok(StoredSettings {
                searxng_base_url,
                searches_per_day_limit,
                weather_service: service.as_deref().and_then(parse_service),
                met_norway_contact,
                household_town,
            })
        })
    }

    /// Store the settings, all in one.
    pub fn write(&self, settings: &StoredSettings) -> Result<(), PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT OR REPLACE INTO web_search_settings \
                 (settings_row, searxng_base_url, searches_per_day_limit) VALUES (1, ?1, ?2)",
                params![settings.searxng_base_url, settings.searches_per_day_limit],
            )?;
            transaction.execute(
                "INSERT OR REPLACE INTO weather_settings \
                 (settings_row, weather_service, met_norway_contact) VALUES (1, ?1, ?2)",
                params![
                    settings.weather_service.map(service_name),
                    settings.met_norway_contact
                ],
            )?;
            transaction.execute("DELETE FROM household_town", [])?;
            if let Some(town) = &settings.household_town {
                transaction.execute(
                    "INSERT INTO household_town (settings_row, town_id, town_name, country_code, \
                     region_code, latitude, longitude, time_zone) \
                     VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        town.summary.town_id,
                        town.summary.town_name,
                        town.summary.country_code,
                        town.summary.region_code,
                        town.latitude,
                        town.longitude,
                        town.time_zone,
                    ],
                )?;
            }
            transaction.commit()
        })
    }

    /// Count one search on this day (YYYY-MM-DD). `false`, and nothing is counted, when
    /// the limit of the day is reached.
    pub fn count_search(&self, day: &str) -> Result<bool, PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let limit: Option<u32> = transaction
                .query_row(
                    "SELECT searches_per_day_limit FROM web_search_settings",
                    [],
                    |row| row.get(0),
                )
                .optional()?
                .flatten();
            if limit.is_some_and(|limit| searches_on(&transaction, day).unwrap_or(0) >= limit) {
                return Ok(false);
            }
            transaction.execute("DELETE FROM web_search_days WHERE search_day <> ?1", [day])?;
            transaction.execute(
                "INSERT INTO web_search_days (search_day, search_count) VALUES (?1, 1) \
                 ON CONFLICT (search_day) DO UPDATE SET search_count = search_count + 1",
                [day],
            )?;
            transaction.commit()?;
            Ok(true)
        })
    }

    /// How many searches were made on this day.
    pub fn searches_on(&self, day: &str) -> Result<u32, PortError> {
        self.db.with(|connection| searches_on(connection, day))
    }
}

fn searches_on(connection: &Connection, day: &str) -> rusqlite::Result<u32> {
    let count = connection
        .query_row(
            "SELECT search_count FROM web_search_days WHERE search_day = ?1",
            [day],
            |row| row.get(0),
        )
        .optional()?;
    Ok(count.unwrap_or(0))
}
