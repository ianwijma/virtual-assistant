//! The AI provider messages of the admin panel. Admins only.

use std::time::Duration;

use futures::StreamExt;
use heem_core::ports::PortError;
use heem_core::ports::ai::{AiEvent, AiRequest, ChatMessage, ChatRole, StopReason};
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::{
    AdminRefusedReason, ListModels, ListProviders, ListedProvider, ProviderState, ProviderTested,
    ProvidersListed, TestProvider,
};

use super::Admin;
use super::permit::admin_only;
use crate::conversation::providers::LISTED_PROVIDERS;

/// How long a test call may take before it counts as failed.
const TEST_TIMEOUT: Duration = Duration::from_secs(30);

impl Admin {
    pub(super) async fn handle_providers(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(actor, envelope.id, "only an admin may use the AI providers");
            return Ok(true);
        }
        let re = envelope.id;
        match envelope.kind.as_str() {
            "ai_providers.list" => {
                if self.decode::<ListProviders>(envelope).is_some() {
                    let providers = LISTED_PROVIDERS
                        .iter()
                        .map(|(name, needs_key)| ListedProvider {
                            provider_name: (*name).to_string(),
                            needs_key: *needs_key,
                            state: self.provider_state(name, *needs_key),
                        })
                        .collect();
                    self.reply(actor, re, &ProvidersListed { providers });
                }
            }
            "ai_providers.test" => {
                if let Some(message) = self.decode::<TestProvider>(envelope) {
                    if !LISTED_PROVIDERS
                        .iter()
                        .any(|(name, _)| *name == message.provider_name)
                    {
                        self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
                        return Ok(true);
                    }
                    let outcome = self
                        .try_model(&message.provider_name, &message.model_name)
                        .await;
                    let mut failed = self.failing_providers.lock().unwrap();
                    let reply = match outcome {
                        Ok(()) => {
                            failed.remove(&message.provider_name);
                            ProviderTested {
                                works: true,
                                detail: None,
                            }
                        }
                        Err(detail) => {
                            failed.insert(message.provider_name.clone());
                            ProviderTested {
                                works: false,
                                detail: Some(detail),
                            }
                        }
                    };
                    drop(failed);
                    self.reply(actor, re, &reply);
                }
            }
            "ai_providers.list_models" => {
                if let Some(message) = self.decode::<ListModels>(envelope) {
                    self.list_models(actor, re, message.provider_name).await?;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn provider_state(&self, name: &str, needs_key: bool) -> ProviderState {
        if self.failing_providers.lock().unwrap().contains(name) {
            ProviderState::Failing
        } else if !self.providers.is_supported(name) || (needs_key && !self.providers.has_key(name))
        {
            ProviderState::NotSetUp
        } else {
            ProviderState::Ready
        }
    }

    /// A one-token chat call: the model works when it starts to answer.
    async fn try_model(&self, provider_name: &str, model_name: &str) -> Result<(), String> {
        let provider = self
            .providers
            .get(provider_name)
            .ok_or_else(|| format!("{provider_name} is not available: no key or no server"))?;
        let request = AiRequest {
            model: model_name.to_string(),
            messages: vec![ChatMessage {
                role: ChatRole::User,
                text: "Say hi.".to_string(),
                tool_calls: Vec::new(),
                tool_call_id: None,
            }],
            tools: Vec::new(),
        };
        let call = async {
            let mut events = provider
                .stream(request)
                .await
                .map_err(|error| error.message)?;
            while let Some(event) = events.next().await {
                match event {
                    // The first piece of text is proof enough. Dropping the stream stops the model.
                    AiEvent::Text(_) => return Ok(()),
                    AiEvent::Done {
                        stop: StopReason::Error(message),
                    } => return Err(message),
                    AiEvent::Done { .. } => return Ok(()),
                    AiEvent::ToolCall(_) | AiEvent::ToolCallPiece { .. } => {}
                }
            }
            Err("the model sent no answer".to_string())
        };
        tokio::time::timeout(TEST_TIMEOUT, call)
            .await
            .unwrap_or_else(|_| Err("the model took too long to answer".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_core::fakes::ScriptedAiProvider;
    use heem_core::ports::ai::{AiEvent, StopReason};
    use heem_protocol::admin::{ListProviders, SetSecret, TestProvider};
    use serde_json::json;

    use super::super::testing::Harness;

    fn states(reply: &heem_protocol::Envelope) -> serde_json::Value {
        json!(
            reply.body["providers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|provider| provider["state"].clone())
                .collect::<Vec<_>>()
        )
    }

    #[tokio::test]
    async fn the_list_follows_the_vault_and_a_failed_test_marks_the_provider_failing() {
        let harness = Harness::new();
        harness.send(&harness.as_member, ListProviders {}).await;
        assert_eq!(harness.next().kind, "permission.denied");

        harness.send(&harness.as_admin, ListProviders {}).await;
        // Ollama needs no key: it is set up from the start, at its default address.
        assert_eq!(states(&harness.next()), json!(["not_set_up", "ready"]));

        harness
            .send(
                &harness.as_admin,
                SetSecret {
                    secret_name: "openrouter_api_key".into(),
                    secret_value: "sk-test".into(),
                },
            )
            .await;
        harness.next();
        harness.send(&harness.as_admin, ListProviders {}).await;
        assert_eq!(states(&harness.next()), json!(["ready", "ready"]));

        harness.admin.providers.insert(
            "openrouter",
            Arc::new(ScriptedAiProvider::new(vec![vec![AiEvent::Done {
                stop: StopReason::Error("bad model".into()),
            }]])),
        );
        let test = || TestProvider {
            provider_name: "openrouter".into(),
            model_name: "some/model".into(),
        };
        harness.send(&harness.as_admin, test()).await;
        let tested = harness.next();
        assert_eq!(tested.body["works"], false);
        assert_eq!(tested.body["detail"], "bad model");
        harness.send(&harness.as_admin, ListProviders {}).await;
        assert_eq!(states(&harness.next()), json!(["failing", "ready"]));

        harness.admin.providers.insert(
            "openrouter",
            Arc::new(ScriptedAiProvider::new(vec![vec![
                AiEvent::Text("hi".into()),
                AiEvent::Done {
                    stop: StopReason::Finished,
                },
            ]])),
        );
        harness.send(&harness.as_admin, test()).await;
        assert_eq!(harness.next().body["works"], true);
        harness.send(&harness.as_admin, ListProviders {}).await;
        assert_eq!(states(&harness.next()), json!(["ready", "ready"]));
    }
}
