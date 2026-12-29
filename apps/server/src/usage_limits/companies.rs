//! What the companies with a key tell of their limits: OpenRouter, ElevenLabs, Cartesia
//! and Deepgram. Each is asked with a request that reads the account and costs nothing.

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use heem_protocol::usage_limits::{UsageAmount, UsageLimit, UsageUnit};
use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use reqwest::{Client, RequestBuilder, StatusCode};
use serde_json::Value;

use crate::live_information::outside;

/// The version of Cartesia's API that tells the balance.
const CARTESIA_VERSION: &str = "2026-08-14";

/// Where the companies are. Tests ask a fake one.
#[derive(Clone)]
pub(super) struct Addresses {
    pub openrouter: String,
    pub elevenlabs: String,
    pub cartesia: String,
    pub deepgram: String,
}

impl Default for Addresses {
    fn default() -> Self {
        Self {
            openrouter: "https://openrouter.ai".to_owned(),
            elevenlabs: "https://api.elevenlabs.io".to_owned(),
            cartesia: "https://api.cartesia.ai".to_owned(),
            deepgram: "https://api.deepgram.com".to_owned(),
        }
    }
}

/// The answer as JSON. `refused` is what is said when the company does not let the key
/// see this.
async fn ask(request: RequestBuilder, company: &str, refused: &str) -> Result<Value, PortError> {
    let answer = outside::send(request, company).await?;
    match answer.status {
        status if status.is_success() => answer.json(company),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(PortError::refused(refused)),
        status => Err(PortError::unavailable(format!(
            "{company} answered with status {}",
            status.as_u16()
        ))),
    }
}

fn unreadable(company: &str) -> PortError {
    PortError::unavailable(format!("the answer of {company} cannot be read"))
}

/// The limit of the key itself. OpenRouter tells the balance of the account only to
/// another kind of key.
pub(super) async fn openrouter(
    http: &Client,
    base_url: &str,
    key: &str,
    now: Timestamp,
) -> Result<Vec<UsageLimit>, PortError> {
    let request = http.get(format!("{base_url}/api/v1/key")).bearer_auth(key);
    let answer = ask(request, "OpenRouter", "OpenRouter refused the key.").await?;
    let about_key = answer.get("data").ok_or_else(|| unreadable("OpenRouter"))?;
    let (Some(limit_amount), Some(left_amount)) = (
        about_key["limit"].as_f64(),
        about_key["limit_remaining"].as_f64(),
    ) else {
        return Err(PortError::refused(
            "The key has no limit at OpenRouter, so there is nothing to show.",
        ));
    };
    let cadence = about_key["limit_reset"].as_str();
    let limit_name = match cadence {
        Some("daily") => "Limit of the key, per day",
        Some("weekly") => "Limit of the key, per week",
        Some("monthly") => "Limit of the key, per month",
        _ => "Limit of the key",
    };
    Ok(vec![UsageLimit {
        limit_key: "key".to_owned(),
        limit_name: limit_name.to_owned(),
        amount: UsageAmount::OutOf {
            used_amount: limit_amount - left_amount,
            limit_amount,
            unit: UsageUnit::Dollars,
        },
        starts_again_at: cadence.and_then(|cadence| openrouter_start(cadence, now)),
    }])
}

/// When the limit of a key starts again. OpenRouter tells only how often; its
/// documentation says when: at midnight UTC, a week from Monday, a month from its first
/// day. None for a cadence that is not known here.
pub(super) fn openrouter_start(cadence: &str, now: Timestamp) -> Option<Timestamp> {
    let today = jiff::Timestamp::from_millisecond(now.0)
        .ok()?
        .to_zoned(TimeZone::UTC)
        .date();
    let start = match cadence {
        "daily" => today.tomorrow(),
        "weekly" => today.nth_weekday(1, Weekday::Monday),
        "monthly" => today.last_of_month().tomorrow(),
        _ => return None,
    };
    let start = start.ok()?.to_zoned(TimeZone::UTC).ok()?;
    Some(Timestamp(start.timestamp().as_millisecond()))
}

pub(super) async fn elevenlabs(
    http: &Client,
    base_url: &str,
    key: &str,
) -> Result<Vec<UsageLimit>, PortError> {
    let request = http
        .get(format!("{base_url}/v1/user/subscription"))
        .header("xi-api-key", key);
    let answer = ask(
        request,
        "ElevenLabs",
        "ElevenLabs does not let this key see the usage. Give the key permission to read the \
         user.",
    )
    .await?;
    let (Some(used_amount), Some(limit_amount)) = (
        answer["character_count"].as_f64(),
        answer["character_limit"].as_f64(),
    ) else {
        return Err(unreadable("ElevenLabs"));
    };
    Ok(vec![UsageLimit {
        limit_key: "characters".to_owned(),
        limit_name: "Characters".to_owned(),
        amount: UsageAmount::OutOf {
            used_amount,
            limit_amount,
            unit: UsageUnit::Characters,
        },
        starts_again_at: answer["next_character_count_reset_unix"]
            .as_i64()
            .map(|seconds| Timestamp(seconds.saturating_mul(1000))),
    }])
}

/// `admin_key` is Cartesia's separate admin key: the key for the voice does not see this.
pub(super) async fn cartesia(
    http: &Client,
    base_url: &str,
    admin_key: &str,
) -> Result<Vec<UsageLimit>, PortError> {
    let request = http
        .get(format!("{base_url}/balance"))
        .bearer_auth(admin_key)
        .header("Cartesia-Version", CARTESIA_VERSION);
    let answer = ask(request, "Cartesia", "Cartesia refused the admin key.").await?;
    let left_amount = answer["remaining_credits"]
        .as_f64()
        .ok_or_else(|| unreadable("Cartesia"))?;
    Ok(vec![UsageLimit {
        limit_key: "credits".to_owned(),
        limit_name: "Credits left".to_owned(),
        amount: UsageAmount::Left {
            left_amount,
            unit: UsageUnit::Credits,
        },
        starts_again_at: None,
    }])
}

pub(super) async fn deepgram(
    http: &Client,
    base_url: &str,
    key: &str,
) -> Result<Vec<UsageLimit>, PortError> {
    const REFUSED: &str = "Deepgram does not let this key see the balance. A key with the role \
                           Admin or Owner can.";
    let get = |path: String| {
        http.get(format!("{base_url}{path}"))
            .header("Authorization", format!("Token {key}"))
    };
    let answer = ask(get("/v1/projects".to_owned()), "Deepgram", REFUSED).await?;
    let projects = answer["projects"]
        .as_array()
        .ok_or_else(|| unreadable("Deepgram"))?;
    let mut limits = Vec::new();
    for project in projects {
        let project_id = project["project_id"]
            .as_str()
            // It goes into an address.
            .filter(|id| {
                id.chars()
                    .all(|one| one.is_ascii_alphanumeric() || one == '-')
            })
            .ok_or_else(|| unreadable("Deepgram"))?;
        let path = format!("/v1/projects/{project_id}/balances");
        let answer = ask(get(path), "Deepgram", REFUSED).await?;
        // A project can have several, such as a gift and a payment. Any other unit than
        // dollars is left out: it cannot be added up.
        let dollars: Vec<f64> = answer["balances"]
            .as_array()
            .ok_or_else(|| unreadable("Deepgram"))?
            .iter()
            .filter(|balance| {
                balance["units"]
                    .as_str()
                    .is_some_and(|unit| unit.eq_ignore_ascii_case("usd"))
            })
            .filter_map(|balance| balance["amount"].as_f64())
            .collect();
        if dollars.is_empty() {
            continue;
        }
        limits.push(UsageLimit {
            limit_key: format!("balance:{project_id}"),
            limit_name: match project["name"].as_str() {
                Some(name) if projects.len() > 1 => format!("Money left, {name}"),
                _ => "Money left".to_owned(),
            },
            amount: UsageAmount::Left {
                left_amount: dollars.iter().sum(),
                unit: UsageUnit::Dollars,
            },
            starts_again_at: None,
        });
    }
    if limits.is_empty() {
        return Err(PortError::refused("Deepgram tells no balance in dollars."));
    }
    Ok(limits)
}
