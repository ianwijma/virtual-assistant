//! The two requests to Google: a code for a person to type, and whether they did. This is
//! Google's flow for devices with limited input, with only the address of the account.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Client, Url};
use serde_json::Value;

use crate::live_information::outside;

/// Where Google answers. Tests ask a fake one.
pub(super) const GOOGLE_URL: &str = "https://oauth2.googleapis.com";

/// Who the person is, and nothing of what is in their account.
const SCOPE: &str = "openid email";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// How far the clocks of Google and of this server may be apart.
const CLOCK_LEEWAY_MS: i64 = 5 * 60 * 1000;

/// The household's app at Google.
#[derive(Clone)]
pub(super) struct App {
    pub client_id: String,
    pub client_secret: String,
}

/// A code for a person to type.
pub(super) struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_url: String,
    pub valid_for_ms: u64,
    /// How long to wait between two questions.
    pub interval_ms: u64,
}

/// The account a person chose on Google's page.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Account {
    pub google_account_id: String,
    pub email: String,
    /// Google itself hands out this address, so whoever has the account has the address.
    /// Of another address Google only knows that the person had it once.
    pub is_address_certain: bool,
}

/// What Google says about a code.
pub(super) enum Answer {
    Waiting,
    /// Asked too often: wait longer between two questions.
    SlowDown,
    Denied,
    Expired,
    Done(Account),
}

/// Ask for a code. The error says in words for an admin what is wrong.
pub(super) async fn device_code(
    http: &Client,
    base_url: &str,
    client_id: &str,
) -> Result<DeviceCode, PortError> {
    let form = [("client_id", client_id), ("scope", SCOPE)];
    let answer = send_form(http, &format!("{base_url}/device/code"), &form).await?;
    let body = answer.json("Google")?;
    if !answer.status.is_success() {
        return Err(PortError::refused(match body["error"].as_str() {
            Some("invalid_client") => {
                "Google does not know this client ID, or it is not of the type \"TVs and Limited \
                 Input devices\""
                    .to_owned()
            }
            _ => format!("Google answered with status {}", answer.status.as_u16()),
        }));
    }
    let text = |field: &str| {
        body[field]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(unreadable)
    };
    let verification_url = text("verification_url")?;
    // It is opened on the person's device.
    if !verification_url.starts_with("https://") {
        return Err(unreadable());
    }
    Ok(DeviceCode {
        device_code: text("device_code")?,
        user_code: text("user_code")?,
        verification_url,
        valid_for_ms: body["expires_in"].as_u64().ok_or_else(unreadable)? * 1000,
        interval_ms: body["interval"].as_u64().unwrap_or(5) * 1000,
    })
}

/// Ask whether the person typed the code.
pub(super) async fn ask(
    http: &Client,
    base_url: &str,
    app: &App,
    device_code: &str,
    now: Timestamp,
) -> Result<Answer, PortError> {
    let form = [
        ("client_id", app.client_id.as_str()),
        ("client_secret", app.client_secret.as_str()),
        ("device_code", device_code),
        ("grant_type", DEVICE_GRANT),
    ];
    let answer = send_form(http, &format!("{base_url}/token"), &form).await?;
    let body = answer.json("Google")?;
    if answer.status.is_success() {
        // Google gives its answer once, so asking again does not help.
        let token = body["id_token"]
            .as_str()
            .ok_or_else(|| PortError::refused("Google did not say who it is"))?;
        return account_of(token, &app.client_id, now).map(Answer::Done);
    }
    match body["error"].as_str() {
        Some("authorization_pending") => Ok(Answer::Waiting),
        Some("slow_down") => Ok(Answer::SlowDown),
        Some("access_denied") => Ok(Answer::Denied),
        Some("expired_token" | "invalid_grant") => Ok(Answer::Expired),
        Some("invalid_client") => Err(PortError::refused(
            "Google does not accept the client secret",
        )),
        _ => Err(PortError::unavailable(format!(
            "Google answered with status {}",
            answer.status.as_u16()
        ))),
    }
}

async fn send_form(
    http: &Client,
    url: &str,
    form: &[(&str, &str)],
) -> Result<outside::Answer, PortError> {
    // The part of an address after the question mark is written as a form is.
    let written = Url::parse_with_params(url, form).map_err(|_| unreadable())?;
    let request = http
        .post(url)
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(written.query().unwrap_or_default().to_owned());
    outside::send(request, "Google").await
}

fn unreadable() -> PortError {
    PortError::unavailable("the answer of Google cannot be read")
}

/// The account in an ID token. The token came straight from Google over TLS, in the answer
/// to our own request with our own secret, so its signature need not be checked. Who it is
/// from, whom it is for and until when it holds are.
pub(super) fn account_of(
    token: &str,
    client_id: &str,
    now: Timestamp,
) -> Result<Account, PortError> {
    let claims: Value = token
        .split('.')
        .nth(1)
        .and_then(|claims| URL_SAFE_NO_PAD.decode(claims).ok())
        .and_then(|claims| serde_json::from_slice(&claims).ok())
        .ok_or_else(unreadable)?;
    let is_from_google = matches!(
        claims["iss"].as_str(),
        Some("https://accounts.google.com" | "accounts.google.com")
    );
    let expires_ms = claims["exp"].as_i64().unwrap_or(0).saturating_mul(1000);
    if !is_from_google
        || claims["aud"] != client_id
        || expires_ms.saturating_add(CLOCK_LEEWAY_MS) < now.0
    {
        return Err(PortError::refused(
            "the answer of Google is not for this household",
        ));
    }
    let google_account_id = claims["sub"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(unreadable)?;
    let email = claims["email"].as_str().ok_or_else(unreadable)?;
    // Google sends it as a word too.
    let is_verified = claims["email_verified"] == true || claims["email_verified"] == "true";
    let is_googles_own =
        email.to_ascii_lowercase().ends_with("@gmail.com") || claims["hd"].is_string();
    Ok(Account {
        google_account_id: google_account_id.to_owned(),
        email: email.to_owned(),
        is_address_certain: is_verified && is_googles_own,
    })
}
