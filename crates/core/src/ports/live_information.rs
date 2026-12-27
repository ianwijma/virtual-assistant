//! What is looked up outside the house: the web and the weather. The server fills
//! it in.

use serde::Serialize;

use super::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// How recent the results of a search must be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchRecency {
    /// From the last day.
    Day,
    /// From the last month.
    Month,
    /// From the last year.
    Year,
}

/// How much a search leaves out of what is not for everyone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafeSearch {
    /// For a member of the household.
    Moderate,
    /// For a guest or a voice that is not recognised.
    Strict,
}

/// A search of the web. It holds nothing about who asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSearch {
    /// The search words.
    pub query: String,
    /// How recent the results must be. None: from any time.
    pub recency: Option<SearchRecency>,
    /// The language of the results, such as `nl`. None: any.
    pub language: Option<String>,
    /// What is left out.
    pub safe_search: SafeSearch,
}

/// One result of a search. Its texts come from outside the house.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WebSearchResult {
    /// The title of the page.
    pub title: String,
    /// The site it is on, such as `example.org`.
    pub site: String,
    /// A short text of the page.
    pub excerpt: String,
    /// The day it was published, as YYYY-MM-DD, when it is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published_on: Option<String>,
}

/// The weather that is asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeatherQuestion {
    /// The town. None: the household's.
    pub town_name: Option<String>,
    /// The country the town is in, as two letters.
    pub country_code: Option<String>,
}

/// The weather at one moment.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WeatherMoment {
    /// The time in the town, as HH:MM.
    pub local_time: String,
    /// The sky and what falls from it, in a few fixed words.
    pub condition: &'static str,
    /// The temperature in °C.
    pub temperature_c: i32,
    /// The wind in km/h.
    pub wind_kmh: i32,
}

/// The weather of one day.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WeatherDay {
    /// The day, as YYYY-MM-DD.
    pub day: String,
    /// The day of the week, in English.
    pub weekday: String,
    /// The forecast covers only a part of this day, such as what is left of today.
    pub is_partial: bool,
    /// The sky around the middle of the day.
    pub condition: &'static str,
    /// The lowest temperature in °C.
    pub lowest_c: i32,
    /// The highest temperature in °C.
    pub highest_c: i32,
    /// The rain, or the melted snow, in mm.
    pub precipitation_mm: f64,
}

/// The weather of a town. Only numbers and fixed words: no text of the service.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WeatherReport {
    /// The town it is for, with its country.
    pub town: String,
    /// What the card says about where it comes from.
    pub source: &'static str,
    /// The weather now.
    pub now: WeatherMoment,
    /// The next hours, three hours apart.
    pub next_hours: Vec<WeatherMoment>,
    /// Today and the days after it.
    pub days: Vec<WeatherDay>,
}

/// Looks things up outside the house.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait LiveInformation: SendOutsideWasm + SyncOutsideWasm {
    /// Search the web. An error is a sentence the assistant may say.
    async fn search_web(&self, search: WebSearch) -> Result<Vec<WebSearchResult>, PortError>;
    /// The weather. An error is a sentence the assistant may say.
    async fn weather(&self, question: WeatherQuestion) -> Result<WeatherReport, PortError>;
}
