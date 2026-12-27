//! Live information: what an admin sets up so that an assistant can search the web
//! and tell the weather.
//!
//! Admins only. The key of a weather service is only ever sent to the server: no
//! reply carries it. A failed request is answered with the refusal the protocol
//! already has, `admin.refused` ([`crate::admin::AdminRefused`]).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// Where the weather comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WeatherService {
    /// OpenWeather, with a key of the household.
    #[serde(rename = "openweather")]
    #[ts(rename = "openweather")]
    OpenWeather,
    /// MET Norway, with a name and a contact in every request.
    MetNorway,
}

/// A town of the list that comes with the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TownSummary {
    /// The town's number in GeoNames.
    pub town_id: u32,
    /// The town's name.
    pub town_name: String,
    /// The country, as two letters.
    pub country_code: String,
    /// The region in letters, such as a state. None where a region has only a number.
    pub region_code: Option<String>,
}

/// Admin to server: read the settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct LiveInformationSettingsRead {}

impl Message for LiveInformationSettingsRead {
    const TYPE: &'static str = "live_information.settings_read";
}

/// Admin to server: store the settings, all of them but the key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveInformationSettingsWrite {
    /// The address of the household's SearXNG. None: no web search.
    pub searxng_base_url: Option<String>,
    /// The most searches in one day, for everyone together. None: no limit.
    pub searches_per_day_limit: Option<u32>,
    /// Where the weather comes from. None: no weather.
    pub weather_service: Option<WeatherService>,
    /// A new key for OpenWeather. Absent: the stored one stays. Empty: it is removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub openweather_key: Option<String>,
    /// The name and contact MET Norway gets with every request, as it is typed.
    pub met_norway_contact: Option<String>,
    /// The town the weather is for when nobody names one.
    pub household_town_id: Option<u32>,
}

impl Message for LiveInformationSettingsWrite {
    const TYPE: &'static str = "live_information.settings_write";
}

/// Server to admin: the settings. Answers `live_information.settings_read` and
/// `live_information.settings_write`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveInformationSettings {
    /// The address of the household's SearXNG. None: no web search.
    pub searxng_base_url: Option<String>,
    /// The most searches in one day, for everyone together. None: no limit.
    pub searches_per_day_limit: Option<u32>,
    /// How many searches were made today.
    pub searches_today_count: u32,
    /// Where the weather comes from. None: no weather.
    pub weather_service: Option<WeatherService>,
    /// Whether a key for OpenWeather is stored. The key itself is never sent.
    pub has_openweather_key: bool,
    /// The name and contact MET Norway gets with every request.
    pub met_norway_contact: Option<String>,
    /// The town the weather is for when nobody names one.
    pub household_town: Option<TownSummary>,
}

impl Message for LiveInformationSettings {
    const TYPE: &'static str = "live_information.settings";
}

/// Which of the two is tested.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LiveInformationKind {
    /// The web search.
    WebSearch,
    /// The weather.
    Weather,
}

/// Admin to server: try the stored settings with one small request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveInformationTest {
    /// What to try.
    pub tested_kind: LiveInformationKind,
}

impl Message for LiveInformationTest {
    const TYPE: &'static str = "live_information.test";
}

/// Server to admin: how the test went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveInformationTested {
    /// What was tried.
    pub tested_kind: LiveInformationKind,
    /// Whether it works.
    pub works: bool,
    /// What came back, or what failed, in one sentence.
    pub detail: String,
}

impl Message for LiveInformationTested {
    const TYPE: &'static str = "live_information.tested";
}

/// Admin to server: find a town by the start of its name, in any language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TownsFind {
    /// The start of the name. The letters of a country or a region can follow after a
    /// comma, such as `Springfield, AU`.
    pub name_start: String,
}

impl Message for TownsFind {
    const TYPE: &'static str = "live_information.towns_find";
}

/// Server to admin: the towns found, the largest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TownsFound {
    /// The towns, 8 at most.
    pub towns: Vec<TownSummary>,
}

impl Message for TownsFound {
    const TYPE: &'static str = "live_information.towns_found";
}
