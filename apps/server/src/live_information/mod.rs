//! Live information: the web search with the household's SearXNG, the weather of
//! OpenWeather or MET Norway, and the admin's messages that set them up.
//!
//! What leaves the house is the search words or the place of a town, and never who
//! asked. The answers of a weather service are kept in memory for as long as it asks,
//! and are forgotten on restart.

mod admin;
pub(crate) mod outside;
mod searxng;
mod store;
#[cfg(test)]
mod tests;
mod towns;
mod weather;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_core::ports::live_information::{
    LiveInformation, WeatherQuestion, WeatherReport, WebSearch, WebSearchResult,
};
use heem_protocol::MessageIds;
use heem_protocol::live_information::WeatherService;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::connection::Registry;
use crate::db::Database;
use crate::vault::Vault;
use store::LiveInformationStore;
use towns::Town;
use weather::Forecast;

/// The vault name of the household's key for OpenWeather.
const OPENWEATHER_KEY: &str = "live_information.openweather.api_key";

/// How long a service that was asked too often is left alone.
const LEFT_ALONE: SignedDuration = SignedDuration::from_mins(10);

/// The most towns whose weather is kept in memory.
const KEPT_MOST: usize = 50;

/// What is remembered of the weather services until a restart.
#[derive(Default)]
struct WeatherMemory {
    /// The key or the contact each service was last asked with.
    asked_with: HashMap<WeatherService, String>,
    /// By service and town number.
    forecasts: HashMap<(WeatherService, u32), Forecast>,
    /// Until when a service that was asked too often is left alone.
    left_alone_until: HashMap<WeatherService, Timestamp>,
}

impl WeatherMemory {
    /// Forget all of a service when its key or contact is another one than before,
    /// wherever it was changed: the old answers say nothing about the new one.
    fn note_credential(&mut self, service: WeatherService, credential: &str) {
        if self.asked_with.get(&service).map(String::as_str) == Some(credential) {
            return;
        }
        self.asked_with.insert(service, credential.to_owned());
        self.forecasts
            .retain(|(kept_for, _), _| *kept_for != service);
        self.left_alone_until.remove(&service);
    }
}

/// The web search and the weather.
pub struct LiveInformationService {
    store: LiveInformationStore,
    vault: Vault,
    /// Where replies to the admin go.
    registry: Arc<Registry>,
    http: reqwest::Client,
    ids: Mutex<MessageIds>,
    /// The household's time zone: a day of searches is a day there.
    household_zone: Box<dyn Fn() -> String + Send + Sync>,
    openweather_url: String,
    met_norway_url: String,
    /// Held while a service is asked, so that a second question waits for the first
    /// and then finds its answer.
    memory: tokio::sync::Mutex<WeatherMemory>,
    /// Held while the settings and the key are stored, so that two saves do not mix.
    storing: tokio::sync::Mutex<()>,
}

impl LiveInformationService {
    /// A service over the database. `household_zone` gives the IANA name of the
    /// household's time zone.
    pub fn new(
        database: Database,
        vault: Vault,
        registry: Arc<Registry>,
        household_zone: impl Fn() -> String + Send + Sync + 'static,
    ) -> Self {
        Self {
            store: LiveInformationStore::new(database),
            vault,
            registry,
            http: outside::client(),
            ids: Mutex::new(MessageIds::new()),
            household_zone: Box::new(household_zone),
            openweather_url: weather::OPENWEATHER_URL.to_owned(),
            met_norway_url: weather::MET_NORWAY_URL.to_owned(),
            memory: tokio::sync::Mutex::default(),
            storing: tokio::sync::Mutex::default(),
        }
    }

    /// Ask fake weather services at this address.
    #[cfg(test)]
    fn with_weather_at(mut self, base_url: &str) -> Self {
        self.openweather_url = base_url.to_owned();
        self.met_norway_url = base_url.to_owned();
        self
    }

    /// Today in the household's time zone, as YYYY-MM-DD.
    fn today(&self) -> String {
        let zone = TimeZone::get(&(self.household_zone)()).unwrap_or(TimeZone::UTC);
        Timestamp::now().to_zoned(zone).date().to_string()
    }

    /// The weather of a town, from memory while that is new enough. `ask_anew`: never
    /// from memory, to try the service itself.
    async fn weather_of(&self, town: &Town, ask_anew: bool) -> Result<WeatherReport, PortError> {
        let mut memory = self.memory.lock().await;
        // Read after the wait: what is saved now counts.
        let settings = self.store.read()?;
        let service = settings.weather_service.ok_or_else(|| {
            PortError::refused(
                "the weather is not set up: an admin chooses a weather service under Live \
                 information in the admin panel",
            )
        })?;
        let credential = match service {
            WeatherService::OpenWeather => self.vault.get(OPENWEATHER_KEY).ok_or_else(|| {
                PortError::refused("the key for OpenWeather is missing in the admin panel")
            })?,
            WeatherService::MetNorway => settings.met_norway_contact.ok_or_else(|| {
                PortError::refused("the contact for MET Norway is missing in the admin panel")
            })?,
        };
        memory.note_credential(service, &credential);
        let now = Timestamp::now();
        let key = (service, town.summary.town_id);
        if !ask_anew
            && let Some(forecast) = memory.forecasts.get(&key)
            && forecast.kept_until > now
        {
            return Ok(weather::report(forecast, service, town, now));
        }
        if memory
            .left_alone_until
            .get(&service)
            .is_some_and(|until| *until > now)
        {
            return Err(PortError::unavailable(format!(
                "{} was asked too often: try again in some minutes",
                weather::name_of(service)
            )));
        }
        let asked = match service {
            WeatherService::OpenWeather => {
                weather::ask_openweather(&self.http, &self.openweather_url, &credential, town, now)
                    .await
            }
            WeatherService::MetNorway => {
                weather::ask_met_norway(&self.http, &self.met_norway_url, &credential, town, now)
                    .await
            }
        };
        match asked {
            Ok(forecast) => {
                memory.forecasts.retain(|_, kept| kept.kept_until > now);
                if memory.forecasts.len() >= KEPT_MOST {
                    memory.forecasts.clear();
                }
                let report = weather::report(&forecast, service, town, now);
                memory.forecasts.insert(key, forecast);
                Ok(report)
            }
            Err(failure) => {
                if failure.asked_too_often {
                    memory.left_alone_until.insert(service, now + LEFT_ALONE);
                }
                Err(failure.error)
            }
        }
    }
}

#[async_trait::async_trait]
impl LiveInformation for LiveInformationService {
    async fn search_web(&self, search: WebSearch) -> Result<Vec<WebSearchResult>, PortError> {
        let base_url = self.store.read()?.searxng_base_url.ok_or_else(|| {
            PortError::refused(
                "the web search is not set up: an admin enters a search server under Live \
                 information in the admin panel",
            )
        })?;
        if !self.store.count_search(&self.today())? {
            return Err(PortError::refused(
                "the limit on web searches for today is reached: an admin can change it",
            ));
        }
        searxng::search(&self.http, &base_url, &search).await
    }

    async fn weather(&self, question: WeatherQuestion) -> Result<WeatherReport, PortError> {
        let town = match &question.town_name {
            Some(name) => towns::by_name(name, question.country_code.as_deref())
                .await?
                .ok_or_else(|| {
                    PortError::not_found("this town is not known: name a larger town nearby")
                })?,
            None => self.store.read()?.household_town.ok_or_else(|| {
                PortError::refused(
                    "the household's town is not set: ask which town, or let an admin choose it \
                     under Live information in the admin panel",
                )
            })?,
        };
        self.weather_of(&town, false).await
    }
}
