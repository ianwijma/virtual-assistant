//! The two weather services, and the report made from what they give. Only numbers
//! and codes are read from an answer: none of its text goes on.

use heem_core::ports::PortError;
use heem_core::ports::live_information::{WeatherDay, WeatherMoment, WeatherReport};
use heem_protocol::live_information::WeatherService;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, Zoned};
use reqwest::header::{EXPIRES, USER_AGENT};
use reqwest::{StatusCode, Url};
use serde_json::Value;

use super::outside::{self, Answer};
use super::towns::Town;

/// The addresses of the services.
pub const OPENWEATHER_URL: &str = "https://api.openweathermap.org";
pub const MET_NORWAY_URL: &str = "https://api.met.no";

/// The most days of a report.
const DAYS_MOST: usize = 5;

/// How long OpenWeather's answer is kept: it makes a new one every 10 minutes.
const OPENWEATHER_KEPT: SignedDuration = SignedDuration::from_mins(10);

/// How long MET Norway asks to wait before the same question: 30 minutes in the
/// Nordic countries and 3 hours elsewhere.
const MET_NORWAY_KEPT_NORDIC: SignedDuration = SignedDuration::from_mins(30);
const MET_NORWAY_KEPT: SignedDuration = SignedDuration::from_hours(3);
const NORDIC: [&str; 5] = ["DK", "FI", "IS", "NO", "SE"];

/// The weather a service gives for one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    at: Timestamp,
    condition: &'static str,
    temperature_c: f64,
    lowest_c: f64,
    highest_c: f64,
    wind_ms: f64,
    precipitation_mm: f64,
    /// Over how many hours from `at` that falls.
    precipitation_hours: i64,
}

/// What a service gave, in the order of time and never empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Forecast {
    samples: Vec<Sample>,
    /// Until when the service is not asked again.
    pub kept_until: Timestamp,
}

/// Why a service gave nothing.
pub struct Failure {
    pub error: PortError,
    /// It was asked too often: it is left alone for a while.
    pub asked_too_often: bool,
}

impl From<PortError> for Failure {
    fn from(error: PortError) -> Self {
        Self {
            error,
            asked_too_often: false,
        }
    }
}

/// The name of a service, as an error gives it.
pub fn name_of(service: WeatherService) -> &'static str {
    match service {
        WeatherService::OpenWeather => "OpenWeather",
        WeatherService::MetNorway => "MET Norway",
    }
}

/// What a card says about where the weather comes from, as each service asks.
fn source_of(service: WeatherService) -> &'static str {
    match service {
        WeatherService::OpenWeather => "Weather data provided by OpenWeather",
        WeatherService::MetNorway => "Based on data from MET Norway",
    }
}

/// An answer that can be used, or why not. `refused`: what a refusal means here.
fn accepted(answer: &Answer, service: WeatherService, refused: &str) -> Result<(), Failure> {
    let name = name_of(service);
    let status = answer.status;
    if status.is_success() {
        return Ok(());
    }
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return Err(PortError::refused(refused).into());
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(Failure {
            error: PortError::unavailable(format!("{name} was asked too often")),
            asked_too_often: true,
        });
    }
    Err(PortError::unavailable(format!("{name} answered {}", status.as_u16())).into())
}

/// An address with its query.
fn address(base: &str, query: &[(&str, &str)]) -> Result<Url, PortError> {
    Url::parse_with_params(base, query)
        .map_err(|_| PortError::other("the address of the weather service is not valid"))
}

fn unreadable(service: WeatherService) -> Failure {
    PortError::unavailable(format!("the answer of {} cannot be read", name_of(service))).into()
}

/// Ask OpenWeather for the weather now and for the 5 days after.
pub async fn ask_openweather(
    http: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    town: &Town,
    now: Timestamp,
) -> Result<Forecast, Failure> {
    let service = WeatherService::OpenWeather;
    let (latitude, longitude) = place_of(town);
    let ask = |path: &str| {
        let url = address(
            &format!("{base_url}/data/2.5/{path}"),
            &[
                ("lat", &latitude),
                ("lon", &longitude),
                ("units", "metric"),
                ("appid", api_key),
            ],
        )?;
        Ok::<_, PortError>(http.get(url))
    };
    let (current, later) = tokio::try_join!(
        outside::send(ask("weather")?, name_of(service)),
        outside::send(ask("forecast")?, name_of(service)),
    )?;
    let refused = "OpenWeather did not accept the key. A new key can take some hours to work";
    accepted(&current, service, refused)?;
    accepted(&later, service, refused)?;
    let (current, later) = (
        current.json(name_of(service))?,
        later.json(name_of(service))?,
    );
    let mut samples = Vec::new();
    // What falls now is counted by the forecast.
    samples.extend(openweather_sample(&current).map(|sample| Sample {
        precipitation_mm: 0.0,
        ..sample
    }));
    samples.extend(
        later["list"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(openweather_sample),
    );
    forecast_of(samples, now + OPENWEATHER_KEPT).ok_or_else(|| unreadable(service))
}

fn openweather_sample(entry: &Value) -> Option<Sample> {
    let main = &entry["main"];
    let temperature_c = main["temp"].as_f64()?;
    let fallen = |kind: &str| entry[kind]["3h"].as_f64().unwrap_or(0.0);
    Some(Sample {
        at: Timestamp::from_second(entry["dt"].as_i64()?).ok()?,
        condition: openweather_condition(entry["weather"][0]["id"].as_u64()?),
        temperature_c,
        lowest_c: main["temp_min"].as_f64().unwrap_or(temperature_c),
        highest_c: main["temp_max"].as_f64().unwrap_or(temperature_c),
        wind_ms: entry["wind"]["speed"].as_f64().unwrap_or(0.0),
        precipitation_mm: fallen("rain") + fallen("snow"),
        // All of it counts for the day of `at`.
        precipitation_hours: 1,
    })
}

/// The words for OpenWeather's condition codes
/// (<https://openweathermap.org/weather-conditions>).
fn openweather_condition(code: u64) -> &'static str {
    match code {
        200..=299 => "thunderstorm",
        300..=399 => "drizzle",
        500 => "light rain",
        511 => "freezing rain",
        520..=531 => "showers",
        501..=599 => "rain",
        611..=616 => "sleet",
        600..=699 => "snow",
        700..=799 => "fog or haze",
        800 => "clear",
        801 | 802 => "partly cloudy",
        _ => "cloudy",
    }
}

/// Ask MET Norway. `contact` is what the admin typed, and all it is told about who asks.
pub async fn ask_met_norway(
    http: &reqwest::Client,
    base_url: &str,
    contact: &str,
    town: &Town,
    now: Timestamp,
) -> Result<Forecast, Failure> {
    let service = WeatherService::MetNorway;
    let (latitude, longitude) = place_of(town);
    let url = address(
        &format!("{base_url}/weatherapi/locationforecast/2.0/compact"),
        &[("lat", &latitude), ("lon", &longitude)],
    )?;
    let request = http.get(url).header(USER_AGENT, contact);
    let answer = outside::send(request, name_of(service)).await?;
    accepted(
        &answer,
        service,
        "MET Norway did not accept the name and contact",
    )?;
    let least = if NORDIC.contains(&town.summary.country_code.as_str()) {
        MET_NORWAY_KEPT_NORDIC
    } else {
        MET_NORWAY_KEPT
    };
    let expires = answer
        .headers
        .get(EXPIRES)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| jiff::fmt::rfc2822::parse(value).ok())
        .map(|expires| expires.timestamp());
    // A clock that is wrong somewhere must not keep an answer for days.
    let kept_until = expires
        .unwrap_or(now)
        .clamp(now + least, now + SignedDuration::from_hours(12));
    let body = answer.json(name_of(service))?;
    let samples = body["properties"]["timeseries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(met_norway_sample)
        .collect();
    forecast_of(samples, kept_until).ok_or_else(|| unreadable(service))
}

fn met_norway_sample(entry: &Value) -> Option<Sample> {
    let details = &entry["data"]["instant"]["details"];
    let temperature_c = details["air_temperature"].as_f64()?;
    // Hour by hour at first, later in steps of 6 hours. The last one has no period.
    let (precipitation_hours, period) = [(1, "next_1_hours"), (6, "next_6_hours")]
        .iter()
        .map(|(hours, name)| (*hours, &entry["data"][*name]))
        .find(|(_, period)| period.is_object())?;
    Some(Sample {
        at: entry["time"].as_str()?.parse().ok()?,
        condition: met_norway_condition(period["summary"]["symbol_code"].as_str()?),
        temperature_c,
        lowest_c: temperature_c,
        highest_c: temperature_c,
        wind_ms: details["wind_speed"].as_f64().unwrap_or(0.0),
        precipitation_mm: period["details"]["precipitation_amount"]
            .as_f64()
            .unwrap_or(0.0),
        precipitation_hours,
    })
}

/// The words for MET Norway's symbol codes, such as `lightrainshowers_day`.
fn met_norway_condition(symbol: &str) -> &'static str {
    let code = symbol.split('_').next().unwrap_or_default();
    // The most serious part of a code comes first.
    [
        ("thunder", "thunderstorm"),
        ("sleet", "sleet"),
        ("snow", "snow"),
        ("rainshowers", "showers"),
        ("lightrain", "light rain"),
        ("rain", "rain"),
        ("fog", "fog"),
        ("partlycloudy", "partly cloudy"),
        ("fair", "mostly clear"),
        ("clearsky", "clear"),
    ]
    .iter()
    .find(|(part, _)| code.contains(part))
    .map_or("cloudy", |(_, words)| words)
}

/// The place of a town with two decimals, about a kilometre.
fn place_of(town: &Town) -> (String, String) {
    (
        format!("{:.2}", town.latitude),
        format!("{:.2}", town.longitude),
    )
}

/// The samples in the order of time. `None` when there is none.
fn forecast_of(mut samples: Vec<Sample>, kept_until: Timestamp) -> Option<Forecast> {
    samples.sort_by_key(|sample| sample.at);
    (!samples.is_empty()).then_some(Forecast {
        samples,
        kept_until,
    })
}

/// The report of a town at this moment, in the town's own time.
pub fn report(
    forecast: &Forecast,
    service: WeatherService,
    town: &Town,
    now: Timestamp,
) -> WeatherReport {
    let zone = TimeZone::get(&town.time_zone).unwrap_or(TimeZone::UTC);
    let local = |at: Timestamp| at.to_zoned(zone.clone());
    let moment = |sample: &Sample, at: Zoned| WeatherMoment {
        local_time: at.strftime("%H:%M").to_string(),
        condition: sample.condition,
        temperature_c: whole(sample.temperature_c),
        wind_kmh: whole(sample.wind_ms * 3.6),
    };

    // The last sample that has begun, and what comes after it.
    let begun = forecast
        .samples
        .iter()
        .rposition(|sample| sample.at <= now)
        .unwrap_or(0);
    let from_now = &forecast.samples[begun..];
    let current = &from_now[0];

    let mut next_hours: Vec<WeatherMoment> = Vec::new();
    let mut next_at = now + SignedDuration::from_hours(1);
    for sample in &from_now[1..] {
        if sample.at > now + SignedDuration::from_hours(13) {
            break;
        }
        if sample.at >= next_at {
            next_hours.push(moment(sample, local(sample.at)));
            next_at = sample.at + SignedDuration::from_hours(3);
        }
    }

    // What falls on a day, hour by hour: a period can go on after midnight.
    let falls_on = |date: Date| -> f64 {
        from_now
            .iter()
            .map(|sample| {
                let on_day = (0..sample.precipitation_hours)
                    .filter(|hour| {
                        local(sample.at + SignedDuration::from_hours(*hour)).date() == date
                    })
                    .count();
                sample.precipitation_mm * on_day as f64 / sample.precipitation_hours as f64
            })
            .sum()
    };

    let mut days: Vec<WeatherDay> = Vec::new();
    let mut rest = from_now;
    while let Some(first) = rest.first()
        && days.len() < DAYS_MOST
    {
        // The current sample may have begun yesterday.
        let date = local(first.at.max(now)).date();
        let length = rest
            .iter()
            .position(|sample| local(sample.at.max(now)).date() != date)
            .unwrap_or(rest.len());
        let (of_day, after) = rest.split_at(length);
        rest = after;
        let hour_of = |sample: &Sample| i32::from(local(sample.at.max(now)).hour());
        let midday = of_day
            .iter()
            .min_by_key(|sample| (hour_of(sample) - 13).abs())
            .unwrap_or(first);
        days.push(WeatherDay {
            day: date.to_string(),
            weekday: date.strftime("%A").to_string(),
            is_partial: date == local(now).date()
                || of_day.last().is_none_or(|last| hour_of(last) < 18),
            condition: midday.condition,
            lowest_c: whole(
                of_day
                    .iter()
                    .map(|one| one.lowest_c)
                    .fold(f64::MAX, f64::min),
            ),
            highest_c: whole(
                of_day
                    .iter()
                    .map(|one| one.highest_c)
                    .fold(f64::MIN, f64::max),
            ),
            precipitation_mm: (falls_on(date) * 10.0).round() / 10.0,
        });
    }

    WeatherReport {
        town: town.full_name(),
        source: source_of(service),
        now: moment(current, local(now)),
        next_hours,
        days,
    }
}

fn whole(value: f64) -> i32 {
    value.round() as i32
}

#[cfg(test)]
mod tests {
    use heem_protocol::live_information::TownSummary;
    use serde_json::json;

    use super::*;

    #[test]
    fn rain_over_midnight_is_divided_over_the_two_days() {
        let town = Town {
            summary: TownSummary {
                town_id: 1,
                town_name: "Utrecht".into(),
                country_code: "NL".into(),
                region_code: None,
            },
            latitude: 52.09,
            longitude: 5.12,
            time_zone: "Europe/Amsterdam".into(),
        };
        let six_hours = |time: &str, millimetres: f64| {
            met_norway_sample(&json!({
                "time": time,
                "data": {
                    "instant": { "details": { "air_temperature": 5.0 } },
                    "next_6_hours": {
                        "summary": { "symbol_code": "rain" },
                        "details": { "precipitation_amount": millimetres }
                    }
                }
            }))
            .unwrap()
        };
        // From 21:00 at home, so half of it falls after midnight.
        let start = "2026-12-27T20:00:00Z";
        let now: Timestamp = start.parse().unwrap();
        let samples = vec![
            six_hours(start, 6.0),
            six_hours("2026-12-28T02:00:00Z", 1.0),
        ];
        let forecast = forecast_of(samples, now).unwrap();
        let days = report(&forecast, WeatherService::MetNorway, &town, now).days;
        assert_eq!(days[0].precipitation_mm, 3.0);
        assert_eq!(days[1].precipitation_mm, 4.0);
    }
}
