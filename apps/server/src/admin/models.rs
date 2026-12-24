//! The models of an AI provider, for the admin panel's selector.

use std::collections::HashSet;
use std::time::Duration;

use heem_ai::ollama::DEFAULT_BASE_URL as OLLAMA_BASE_URL;
use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::MessageId;
use heem_protocol::admin::{AdminRefusedReason, ListedModel, ModelsListed};
use heem_protocol::favourites::Favourite;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::Admin;
use crate::conversation::providers::{
    LISTED_PROVIDERS, OPENROUTER, OPENROUTER_VAULT_SECRET_NAME, vendor_models, vendor_tool,
};

/// The address of OpenRouter's API.
const OPENROUTER_BASE_URL: &str = "https://openrouter.ai/api/v1/";

/// How long a provider may take to list its models.
const LIST_TIMEOUT: Duration = Duration::from_secs(15);

/// OpenRouter's answer, the part that is used.
#[derive(Deserialize)]
struct OpenRouterModels {
    #[serde(rename = "data")]
    models: Vec<OpenRouterModel>,
}

#[derive(Deserialize)]
struct OpenRouterModel {
    id: String,
    name: Option<String>,
}

/// Ollama's answer, the part that is used.
#[derive(Deserialize)]
struct OllamaModels {
    models: Vec<OllamaModel>,
}

#[derive(Deserialize)]
struct OllamaModel {
    name: String,
}

impl Admin {
    /// Answer with the models of one provider, or refuse.
    pub(super) async fn list_models(
        &self,
        actor: &Actor,
        re: MessageId,
        provider_name: String,
    ) -> Result<(), PortError> {
        let Some((_, needs_key)) = LISTED_PROVIDERS
            .iter()
            .find(|(name, _)| *name == provider_name)
        else {
            self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
            return Ok(());
        };
        let outcome = if vendor_tool(&provider_name).is_some() {
            // A fixed list, whether or not the tool is set up yet.
            Ok(vendor_models(&provider_name)
                .iter()
                .map(|model_name| ListedModel {
                    model_name: (*model_name).to_string(),
                    display_name: (*model_name).to_string(),
                    favourite: false,
                })
                .collect())
        } else if !(self.providers.is_supported(&provider_name)
            && (!needs_key || self.providers.has_key(&provider_name)))
        {
            Err(format!("{provider_name} is not set up"))
        } else if provider_name == OPENROUTER {
            let api_key = self
                .vault
                .get(OPENROUTER_VAULT_SECRET_NAME)
                .unwrap_or_default();
            openrouter_models(OPENROUTER_BASE_URL, &api_key).await
        } else {
            ollama_models(OLLAMA_BASE_URL).await
        };
        match outcome {
            Ok(mut models) => {
                self.mark_favourite_models(actor, &provider_name, &mut models)?;
                self.reply(
                    actor,
                    re,
                    &ModelsListed {
                        provider_name,
                        models,
                    },
                );
            }
            Err(detail) => self.refuse(actor, re, AdminRefusedReason::ServiceFailed, Some(detail)),
        }
        Ok(())
    }

    /// Set the star on the models the actor's person starred.
    pub(super) fn mark_favourite_models(
        &self,
        actor: &Actor,
        provider_name: &str,
        models: &mut [ListedModel],
    ) -> Result<(), PortError> {
        let starred: HashSet<String> = self
            .favourites_of_actor(actor)?
            .into_iter()
            .filter_map(|favourite| match favourite {
                Favourite::Model {
                    provider_name: starred_at,
                    model_name,
                } if starred_at == provider_name => Some(model_name),
                _ => None,
            })
            .collect();
        for model in models {
            model.favourite = starred.contains(&model.model_name);
        }
        Ok(())
    }
}

async fn openrouter_models(base_url: &str, api_key: &str) -> Result<Vec<ListedModel>, String> {
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let listed: OpenRouterModels = fetch(&url, Some(api_key)).await?;
    Ok(listed
        .models
        .into_iter()
        .map(|model| ListedModel {
            display_name: model.name.unwrap_or_else(|| model.id.clone()),
            model_name: model.id,
            favourite: false,
        })
        .collect())
}

async fn ollama_models(base_url: &str) -> Result<Vec<ListedModel>, String> {
    let url = format!("{}/api/tags", base_url.trim_end_matches('/'));
    let listed: OllamaModels = fetch(&url, None).await?;
    Ok(listed
        .models
        .into_iter()
        .map(|model| ListedModel {
            display_name: model.name.clone(),
            model_name: model.name,
            favourite: false,
        })
        .collect())
}

/// Read a list from a provider. The error says what went wrong.
async fn fetch<T: DeserializeOwned>(url: &str, api_key: Option<&str>) -> Result<T, String> {
    let mut request = reqwest::Client::new().get(url).timeout(LIST_TIMEOUT);
    if let Some(api_key) = api_key {
        request = request.bearer_auth(api_key);
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("the provider cannot be reached: {error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("the provider answered {status}"));
    }
    response
        .json()
        .await
        .map_err(|error| format!("the provider's list cannot be read: {error}"))
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::http::HeaderMap;
    use axum::routing::get;
    use heem_protocol::admin::{ListModels, ListedModel};

    use super::super::testing::Harness;
    use super::{ollama_models, openrouter_models};

    fn model(model_name: &str, display_name: &str) -> ListedModel {
        ListedModel {
            model_name: model_name.into(),
            display_name: display_name.into(),
            favourite: false,
        }
    }

    /// A provider on this machine. Gives its address.
    async fn provider(routes: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        address
    }

    #[tokio::test]
    async fn the_models_come_from_the_provider() {
        let routes = Router::new()
            .route(
                "/models",
                get(|headers: HeaderMap| async move {
                    assert_eq!(headers["authorization"], "Bearer sk-test");
                    r#"{"data":[{"id":"openai/gpt","name":"OpenAI: GPT"},{"id":"a/b"}]}"#
                }),
            )
            .route(
                "/api/tags",
                get(|| async { r#"{"models":[{"name":"qwen3:1.7b","size":1}]}"# }),
            );
        let address = provider(routes).await;
        assert_eq!(
            openrouter_models(&address, "sk-test").await.unwrap(),
            [model("openai/gpt", "OpenAI: GPT"), model("a/b", "a/b")]
        );
        assert_eq!(
            ollama_models(&address).await.unwrap(),
            [model("qwen3:1.7b", "qwen3:1.7b")]
        );
        // Nothing answers there.
        assert!(ollama_models(&format!("{address}nowhere")).await.is_err());
    }

    #[tokio::test]
    async fn a_provider_that_is_not_set_up_is_refused() {
        let harness = Harness::new();
        let list = |name: &str| ListModels {
            provider_name: name.into(),
        };
        harness.send(&harness.as_member, list("openrouter")).await;
        assert_eq!(harness.next().kind, "permission.denied");

        harness.send(&harness.as_admin, list("openrouter")).await;
        let refused = harness.next();
        assert_eq!(refused.kind, "admin.refused");
        assert_eq!(refused.body["reason"], "service_failed");
        assert_eq!(refused.body["detail"], "openrouter is not set up");

        harness.send(&harness.as_admin, list("nobody")).await;
        assert_eq!(harness.next().body["reason"], "invalid_value");
    }
}
