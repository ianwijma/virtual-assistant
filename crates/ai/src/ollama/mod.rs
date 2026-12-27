//! Ollama, through our own small client for its `/api/chat` with NDJSON
//! streaming. Thinking that arrives is dropped, not shown as text.

mod stream;
#[cfg(test)]
mod tests;
mod wire;

use heem_core::ports::ai::{AiEvent, AiProvider, AiRequest};
use heem_core::ports::{PortError, PortErrorKind, Stream, boxed};
use tokio::time::timeout_at;

use crate::limits::{AnswerClock, ModelLimits, took_too_long};

/// The address of a local Ollama.
pub const DEFAULT_BASE_URL: &str = "http://localhost:11434/";

/// A language model served by Ollama.
#[derive(Clone, Debug)]
pub struct OllamaProvider {
    http: reqwest::Client,
    base_url: String,
    context_window: Option<u32>,
    keep_alive: Option<String>,
    limits: ModelLimits,
}

impl OllamaProvider {
    /// A provider that talks to the Ollama at this address, which may be
    /// another machine in the home network. A trailing slash on the base URL
    /// does not matter.
    /// Ollama's own defaults apply to the window and to keeping the model loaded.
    pub fn new(base_url: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url,
            context_window: None,
            keep_alive: None,
            limits: ModelLimits::OWN_COMPUTER,
        }
    }

    /// Wait this long for the model, for a test.
    pub fn with_limits(mut self, limits: ModelLimits) -> Self {
        self.limits = limits;
        self
    }

    /// Set the context window in tokens, sent as `options.num_ctx`.
    pub fn with_context_window(mut self, tokens: u32) -> Self {
        self.context_window = Some(tokens);
        self
    }

    /// Set how long Ollama keeps the model loaded, as an Ollama duration such
    /// as `30m`.
    pub fn with_keep_alive(mut self, duration: String) -> Self {
        self.keep_alive = Some(duration);
        self
    }
}

fn port_error(status: reqwest::StatusCode, body: &str) -> PortError {
    let kind = match status.as_u16() {
        401..=403 => PortErrorKind::Refused,
        404 => PortErrorKind::NotFound,
        429 | 500..=599 => PortErrorKind::Unavailable,
        _ => PortErrorKind::Other,
    };
    PortError::new(kind, format!("Ollama answered {status}: {body}"))
}

#[async_trait::async_trait]
impl AiProvider for OllamaProvider {
    async fn stream(&self, request: AiRequest) -> Result<Stream<'static, AiEvent>, PortError> {
        let body = wire::chat_body(&request, self.context_window, self.keep_alive.as_deref());
        let clock = AnswerClock::start(self.limits);
        // Ollama answers nothing at all while it loads the model.
        let response = timeout_at(clock.first_sign_by(), async {
            let response = self
                .http
                .post(format!("{}/api/chat", self.base_url.trim_end_matches('/')))
                .json(&body)
                .send()
                .await
                .map_err(|error| {
                    PortError::unavailable(format!("Ollama cannot be reached: {error}"))
                })?;
            let status = response.status();
            if !status.is_success() {
                let text = response.text().await.unwrap_or_default();
                return Err(port_error(status, &text));
            }
            Ok(response)
        })
        .await
        .map_err(|_| took_too_long())??;
        Ok(boxed(stream::events(response, clock)))
    }
}
