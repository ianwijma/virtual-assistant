//! One request to a service outside: a time limit, a limit on the size of the
//! answer, and errors that never hold the address or a key.

use std::time::Duration;

use heem_core::ports::PortError;
use reqwest::header::HeaderMap;
use reqwest::{RequestBuilder, StatusCode};
use serde_json::Value;

/// How long a request may take, all of it.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The most bytes of an answer that are read.
const LARGEST_ANSWER: usize = 4 * 1024 * 1024;

/// What a service answered.
pub struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    bytes: Vec<u8>,
}

impl Answer {
    /// The answer as JSON.
    pub fn json(&self, service: &str) -> Result<Value, PortError> {
        serde_json::from_slice(&self.bytes)
            .map_err(|_| PortError::unavailable(format!("the answer of {service} cannot be read")))
    }
}

/// The client every request uses. It follows no redirect, since that could take a
/// key or the search words to another address, and it sends no `Referer`.
pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .referer(false)
        .build()
        .expect("the HTTP client of live information cannot be built")
}

/// Send a request. `service` is the name an error gives it.
pub async fn send(request: RequestBuilder, service: &str) -> Result<Answer, PortError> {
    let failed = |error: reqwest::Error| {
        PortError::unavailable(if error.is_timeout() {
            format!("{service} did not answer in time")
        } else if error.is_connect() {
            format!("{service} cannot be reached")
        } else {
            format!("the request to {service} failed")
        })
    };
    let mut response = request.timeout(TIMEOUT).send().await.map_err(failed)?;
    let (status, headers) = (response.status(), response.headers().clone());
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        if bytes.len() + chunk.len() > LARGEST_ANSWER {
            return Err(PortError::unavailable(format!(
                "the answer of {service} is too large"
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Answer {
        status,
        headers,
        bytes,
    })
}
