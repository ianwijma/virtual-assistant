//! Ollama, called through the `genai` crate's own Ollama adapter, which
//! talks to Ollama's own `/api/chat`.
//!
//! Note: genai 0.7.6 cannot send `num_ctx` or `keep_alive` on that adapter (it
//! ignores `extra_body`), so the window size and keeping the model loaded are
//! not set here yet. This is an open question for the owner.

/// These are the genai mappings shared with OpenRouter, included until the
/// crate root moves them to a shared module.
#[allow(clippy::duplicate_mod)]
#[path = "../openrouter/mapping.rs"]
mod mapping;
#[allow(clippy::duplicate_mod)]
#[path = "../openrouter/stream.rs"]
mod stream;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use genai::adapter::AdapterKind;
use genai::chat::ChatOptions;
use genai::resolver::{AuthData, Endpoint, ServiceTargetResolver};
use genai::{Client, ModelIden, ServiceTarget};
use heem_core::ports::ai::{AiEvent, AiProvider, AiRequest};
use heem_core::ports::{PortError, Stream, boxed};

/// The address of a local Ollama.
pub const DEFAULT_BASE_URL: &str = "http://localhost:11434/";

/// A language model served by Ollama.
#[derive(Clone, Debug)]
pub struct OllamaProvider {
    client: Arc<Client>,
}

impl OllamaProvider {
    /// A provider that talks to the Ollama at this address, which may be
    /// another machine in the home network. The base URL ends with a slash.
    pub fn new(base_url: String) -> Self {
        let resolver = ServiceTargetResolver::from_resolver_fn(
            move |target: ServiceTarget| -> Result<ServiceTarget, genai::resolver::Error> {
                Ok(ServiceTarget {
                    endpoint: Endpoint::from_owned(base_url.clone()),
                    // Ollama ignores the key.
                    auth: AuthData::from_single("ollama"),
                    model: ModelIden::new(AdapterKind::Ollama, target.model.model_name),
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
impl AiProvider for OllamaProvider {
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
