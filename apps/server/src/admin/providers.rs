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
use heem_protocol::vendor_tools::{SignInStage, VendorToolName};

use super::Admin;
use super::permit::admin_only;
use crate::conversation::providers::{LISTED_PROVIDERS, vendor_tool, vendor_tool_title};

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
                    let mut providers = Vec::new();
                    for (name, needs_key) in LISTED_PROVIDERS {
                        providers.push(ListedProvider {
                            provider_name: name.to_string(),
                            needs_key,
                            state: self.provider_state(name, needs_key).await,
                        });
                    }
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
                    // For Claude Code and Codex the test is the tool's own check, and
                    // the state follows the same check, so nothing is kept as failing.
                    if let Some(tool) = vendor_tool(&message.provider_name) {
                        let reply = match self.vendor_check(tool).await {
                            Ok(()) => ProviderTested {
                                works: true,
                                detail: None,
                            },
                            Err(detail) => ProviderTested {
                                works: false,
                                detail: Some(detail),
                            },
                        };
                        self.reply(actor, re, &reply);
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

    /// The tool's own check for Claude Code or Codex: installed, and signed in.
    /// The error is the reason in words for the admin.
    pub(super) async fn vendor_check(&self, tool: VendorToolName) -> Result<(), String> {
        let title = vendor_tool_title(tool);
        let Some(tools) = self.vendor_tools.get() else {
            return Err(format!("{title} is not available on this server"));
        };
        let state = tools
            .check(tool)
            .await
            .map_err(|error| format!("{title} could not be checked: {error:?}"))?;
        if state.installed_version.is_none() {
            Err(format!("{title} is not installed"))
        } else if state.sign_in != SignInStage::SignedIn {
            Err(format!("{title} is not signed in"))
        } else {
            Ok(())
        }
    }

    async fn provider_state(&self, name: &str, needs_key: bool) -> ProviderState {
        if let Some(tool) = vendor_tool(name) {
            return match self.vendor_check(tool).await {
                Ok(()) => ProviderState::Ready,
                Err(_) => ProviderState::NotSetUp,
            };
        }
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
                    AiEvent::Done {
                        stop: StopReason::TimedOut,
                    } => return Err("the model took too long to answer".to_string()),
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
    use heem_protocol::admin::{ListModels, ListProviders, SetSecret, TestProvider};
    use serde_json::json;

    use super::super::testing::Harness;
    use crate::vendor_tools::VendorTools;
    use crate::vendor_tools::install::HttpReleaseSource;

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
        assert_eq!(
            states(&harness.next()),
            json!(["not_set_up", "not_set_up", "not_set_up", "ready"])
        );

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
        assert_eq!(
            states(&harness.next()),
            json!(["not_set_up", "not_set_up", "ready", "ready"])
        );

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
        assert_eq!(
            states(&harness.next()),
            json!(["not_set_up", "not_set_up", "failing", "ready"])
        );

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
        assert_eq!(
            states(&harness.next()),
            json!(["not_set_up", "not_set_up", "ready", "ready"])
        );
    }

    #[tokio::test]
    async fn the_list_holds_claude_code_and_codex_with_their_fixed_models() {
        let harness = Harness::new();
        harness.send(&harness.as_admin, ListProviders {}).await;
        let listed = harness.next();
        let names: Vec<_> = listed.body["providers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|provider| provider["provider_name"].clone())
            .collect();
        assert_eq!(
            json!(names),
            json!(["claude_code", "codex", "openrouter", "ollama"])
        );

        for (provider_name, expected) in [
            ("claude_code", json!(["sonnet", "opus", "haiku"])),
            (
                "codex",
                json!([
                    "gpt-6.2-sol",
                    "gpt-6.2-astra",
                    "gpt-6.1-terra",
                    "gpt-6-luna"
                ]),
            ),
        ] {
            harness
                .send(
                    &harness.as_admin,
                    ListModels {
                        provider_name: provider_name.into(),
                    },
                )
                .await;
            let models = harness.next();
            assert_eq!(models.kind, "ai_providers.models_listed");
            let model_names: Vec<_> = models.body["models"]
                .as_array()
                .unwrap()
                .iter()
                .map(|model| model["model_name"].clone())
                .collect();
            assert_eq!(json!(model_names), expected);
        }
    }

    #[tokio::test]
    async fn the_test_of_a_tool_that_is_not_installed_says_so() {
        let harness = Harness::new();
        harness.admin.set_vendor_tools(Arc::new(VendorTools::new(
            harness.admin.database.clone(),
            harness.admin.registry.clone(),
            harness.admin.clock.clone(),
            Arc::new(HttpReleaseSource::new()),
            harness.admin.data_dir.clone(),
        )));
        harness
            .send(
                &harness.as_admin,
                TestProvider {
                    provider_name: "claude_code".into(),
                    model_name: "sonnet".into(),
                },
            )
            .await;
        let tested = harness.next();
        assert_eq!(tested.body["works"], false);
        assert_eq!(tested.body["detail"], "Claude Code is not installed");

        // The state follows the same check, and no failed test is kept for it.
        harness.send(&harness.as_admin, ListProviders {}).await;
        assert_eq!(
            states(&harness.next()),
            json!(["not_set_up", "not_set_up", "not_set_up", "ready"])
        );
    }
}
