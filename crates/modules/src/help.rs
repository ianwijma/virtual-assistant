//! The tool `heem.help`: answers about Heem itself, from the texts in
//! `help_topics.json`. They ship with the server, so they fit its version. The page
//! "Help" of the admin panel reads the same file, and a test there checks that every
//! page and label they name exists.

use std::sync::{Arc, LazyLock};

use heem_core::ports::permission::{Actor, Risk, Role};
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_core::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::ids::AssistantId;
use serde_json::{Value, json};

/// One question about Heem and its answer.
struct HelpTopic {
    topic_key: String,
    question: String,
    answer: String,
    /// The page of the admin panel it is about.
    page_name: Option<String>,
    /// Only an admin can do it.
    is_for_admins: bool,
    /// The answer for somebody who is not an admin, when it is another one.
    member_answer: Option<String>,
    /// The page of that other answer.
    member_page_name: Option<String>,
}

static TOPICS: LazyLock<Vec<HelpTopic>> = LazyLock::new(|| {
    let listed: Vec<Value> =
        serde_json::from_str(include_str!("help_topics.json")).expect("the help topics are valid");
    listed
        .iter()
        .map(|topic| {
            let text = |name: &str| topic[name].as_str().map(str::to_string);
            let needed = |name: &str| text(name).expect("a help topic misses a text");
            HelpTopic {
                topic_key: needed("topic_key"),
                question: needed("question"),
                answer: needed("answer"),
                page_name: text("page_name"),
                is_for_admins: topic["is_for_admins"] == true,
                member_answer: text("member_answer"),
                member_page_name: text("member_page_name"),
            }
        })
        .collect()
});

/// The address of a page of the admin panel: "AI tools" is at `ai-tools`.
pub fn page_address(page_name: &str) -> String {
    page_name.to_lowercase().replace(' ', "-")
}

/// Shows a button to a page of the admin panel.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait PanelPageOfferer: SendOutsideWasm + SyncOutsideWasm {
    /// Show it under the answer, where the device can open the page. `false`: it cannot.
    async fn offer(
        &self,
        actor: &Actor,
        assistant: &AssistantId,
        page_name: &str,
    ) -> Result<bool, PortError>;
}

/// The tool that answers about Heem itself.
pub fn tools(offerer: Arc<dyn PanelPageOfferer>) -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(Help { offerer })]
}

struct Help {
    offerer: Arc<dyn PanelPageOfferer>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for Help {
    fn spec(&self) -> ToolSpec {
        let topic_keys: Vec<&str> = TOPICS.iter().map(|topic| &*topic.topic_key).collect();
        ToolSpec {
            name: "heem.help".to_string(),
            module: "help".to_string(),
            description: "How Heem itself works and where a setting is. Heem is the system \
                you are part of: its apps, its admin panel, its assistants and devices. Use \
                it for every question about that, and answer only with what it gives. Never \
                name a setting, a page or a button that it does not name. When no topic \
                fits, say that you do not know, and that they can suggest it as a feature."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "topic": {
                        "type": "string",
                        "enum": topic_keys,
                        "description": "The topic that fits the question best."
                    }
                },
                "required": ["topic"]
            }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let topic = TOPICS
            .iter()
            .find(|topic| args["topic"] == *topic.topic_key)
            .ok_or_else(|| {
                PortError::other(
                    "there is no such help topic: say that you do not know how this works",
                )
            })?;
        let is_admin = ctx.actor.role == Some(Role::Admin);
        let (answer, page_name) = match &topic.member_answer {
            Some(answer) if !is_admin => (answer, &topic.member_page_name),
            _ if topic.is_for_admins && !is_admin => (&topic.answer, &None),
            _ => (&topic.answer, &topic.page_name),
        };
        let mut result = json!({ "question": topic.question, "answer": answer });
        if topic.is_for_admins && !is_admin {
            result["notice"] = json!("Only an admin of the household can do this. Say so.");
        }
        if let Some(page_name) = page_name {
            result["admin_panel_page"] = json!(page_name);
            if self
                .offerer
                .offer(&ctx.actor, &ctx.assistant, page_name)
                .await?
            {
                result["button"] = json!("A button that opens this page shows under your answer.");
            }
        }
        Ok(result)
    }

    /// Who is not certain gets the answer of a guest, and no button.
    fn runs_as_guest_when_unsure(&self) -> bool {
        true
    }

    fn belongs_to_system(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_protocol::ids::{DeviceId, PersonId};

    use super::*;

    #[derive(Default)]
    struct FakeOfferer(Mutex<Vec<String>>);

    #[async_trait::async_trait]
    impl PanelPageOfferer for FakeOfferer {
        async fn offer(
            &self,
            _actor: &Actor,
            _assistant: &AssistantId,
            page_name: &str,
        ) -> Result<bool, PortError> {
            self.0.lock().unwrap().push(page_address(page_name));
            Ok(true)
        }
    }

    #[test]
    fn an_admin_and_a_member_get_their_own_answer_and_page() {
        let offerer = Arc::new(FakeOfferer::default());
        let help = &tools(offerer.clone())[0];
        let ask = |role: Option<Role>, topic: &str| {
            let ctx = ToolContext {
                actor: Actor {
                    device: DeviceId("phone".to_string()),
                    person: role.map(|_| PersonId("ana".to_string())),
                    role,
                },
                assistant: AssistantId("juno".to_string()),
                capabilities: Default::default(),
            };
            block_on(help.call(&ctx, json!({ "topic": topic })))
        };

        let admins = ask(Some(Role::Admin), "ai_provider_and_model").unwrap();
        assert!(admins["button"].is_string() && admins["notice"].is_null());
        for role in [Some(Role::Member), None] {
            let answer = ask(role, "ai_provider_and_model").unwrap();
            assert!(answer["button"].is_null() && answer["notice"].is_string());
        }
        let members = ask(Some(Role::Member), "my_name").unwrap();
        assert_eq!(members["admin_panel_page"], "Profile");
        assert_eq!(*offerer.0.lock().unwrap(), ["ai-providers", "profile"]);
        assert!(ask(Some(Role::Admin), "how_to_fly").is_err());
    }
}
