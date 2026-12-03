//! The OpenRouter provider, called through the `genai` crate.
//!
//! `genai` has an OpenRouter adapter. A service target resolver points it at
//! the base URL and gives it the API key, so the key is never read from the
//! environment and the URL can be changed for a test.

mod mapping;
mod stream;

use std::sync::Arc;

use genai::adapter::AdapterKind;
use genai::chat::ChatOptions;
use genai::resolver::{AuthData, Endpoint, ServiceTargetResolver};
use genai::{Client, ModelIden, ServiceTarget};
use heem_core::ports::ai::{AiEvent, AiProvider, AiRequest};
use heem_core::ports::{PortError, Stream, boxed};

pub use mapping::{decode_tool_name, encode_tool_name};

/// The address of OpenRouter's API.
const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1/";

/// A language model served through OpenRouter.
#[derive(Clone)]
pub struct OpenRouterProvider {
    client: Arc<Client>,
}

impl std::fmt::Debug for OpenRouterProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The client holds the API key, so it is not printed.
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
        let resolver = ServiceTargetResolver::from_resolver_fn(
            move |target: ServiceTarget| -> Result<ServiceTarget, genai::resolver::Error> {
                Ok(ServiceTarget {
                    endpoint: Endpoint::from_owned(base_url.clone()),
                    auth: AuthData::from_single(api_key.clone()),
                    model: ModelIden::new(AdapterKind::OpenRouter, target.model.model_name),
                })
            },
        );
        let client = Client::builder()
            .with_service_target_resolver(resolver)
            .build()
            .expect("the genai client has no fallible settings here");
        Self {
            client: Arc::new(client),
        }
    }
}

#[async_trait::async_trait]
impl AiProvider for OpenRouterProvider {
    async fn stream(&self, request: AiRequest) -> Result<Stream<'static, AiEvent>, PortError> {
        let chat_request = mapping::build_chat_request(&request)?;
        let options = ChatOptions::default().with_capture_tool_calls(true);
        let chat_stream = self
            .client
            .exec_chat_stream(&request.model, chat_request, Some(&options))
            .await
            .map_err(mapping::port_error)?;
        Ok(boxed(stream::events(Box::pin(chat_stream.stream))))
    }
}
