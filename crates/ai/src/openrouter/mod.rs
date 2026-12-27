//! OpenRouter, through our own small client for its `chat/completions` with
//! server-sent events.

mod stream;
#[cfg(test)]
mod tests;
mod wire;

use std::sync::{Arc, LazyLock, Mutex};

use heem_core::ports::ai::{AiEvent, AiProvider, AiRequest};
use heem_core::ports::{PortError, PortErrorKind, Stream, boxed};
use tokio::time::timeout_at;

use crate::limits::{AnswerClock, ModelLimits, took_too_long};

pub use wire::{ProviderRouting, decode_tool_name, encode_tool_name};

/// The address of OpenRouter's API.
const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1/";

/// The thinking of replies that had tool calls, sent back with them. One
/// store for the whole process, so a later turn finds the thinking of an
/// earlier provider. It is lost on a restart.
static REASONING: LazyLock<Arc<Mutex<wire::ReasoningStore>>> = LazyLock::new(Arc::default);

/// A language model served through OpenRouter.
#[derive(Clone)]
pub struct OpenRouterProvider {
    http: reqwest::Client,
    api_key: String,
    base_url: String,
    routing: Option<ProviderRouting>,
    /// The process-wide [`REASONING`] store.
    reasoning: Arc<Mutex<wire::ReasoningStore>>,
    limits: ModelLimits,
}

impl std::fmt::Debug for OpenRouterProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The API key is not printed.
        f.debug_struct("OpenRouterProvider").finish_non_exhaustive()
    }
}

impl OpenRouterProvider {
    /// A provider that talks to OpenRouter with this API key.
    pub fn new(api_key: String) -> Self {
        Self::with_base_url(api_key, DEFAULT_BASE_URL.to_owned())
    }

    /// A provider that talks to another OpenAI-style address, for a test.
    /// The base URL ends with a slash.
    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            api_key,
            base_url,
            routing: None,
            reasoning: Arc::clone(&REASONING),
            limits: ModelLimits::ONLINE,
        }
    }

    /// Wait this long for the model, for a test.
    pub fn with_limits(mut self, limits: ModelLimits) -> Self {
        self.limits = limits;
        self
    }

    /// Send the requests with this client, for a test.
    pub fn with_http_client(mut self, client: reqwest::Client) -> Self {
        self.http = client;
        self
    }

    /// Steer which company serves the model.
    pub fn with_routing(mut self, routing: ProviderRouting) -> Self {
        self.routing = Some(routing);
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
    PortError::new(kind, format!("OpenRouter answered {status}: {body}"))
}

#[async_trait::async_trait]
impl AiProvider for OpenRouterProvider {
    async fn stream(&self, request: AiRequest) -> Result<Stream<'static, AiEvent>, PortError> {
        let body = {
            let reasoning = self
                .reasoning
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            wire::chat_body(&request, self.routing.as_ref(), &reasoning)?
        };
        let clock = AnswerClock::start(self.limits);
        let response = timeout_at(clock.first_sign_by(), async {
            let response = self
                .http
                .post(format!(
                    "{}/chat/completions",
                    self.base_url.trim_end_matches('/')
                ))
                .bearer_auth(&self.api_key)
                .json(&body)
                .send()
                .await
                .map_err(|error| {
                    PortError::unavailable(format!("OpenRouter cannot be reached: {error}"))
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
        Ok(boxed(stream::events(
            response,
            Arc::clone(&self.reasoning),
            clock,
        )))
    }
}
