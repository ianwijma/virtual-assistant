//! The tool `clipboard_search`: the assistant looks through the person's copy history.

use std::sync::Arc;

use heem_core::approvals::ApprovalKind;
use heem_core::clipboard::search::ClipboardSearchPort;
use heem_core::ports::PortError;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_protocol::clipboard::ClipboardSearch;
use serde_json::json;

/// The most items one call returns when the model gives no limit.
const DEFAULT_LIMIT: u32 = 10;
/// The most items one call may return.
const MAX_LIMIT: u32 = 50;

/// The tool `clipboard_search`, built on the [`ClipboardSearchPort`].
///
/// It reads only the acting person's own history, and only after that person
/// approved the call.
pub struct ClipboardSearchTool {
    clipboard: Arc<dyn ClipboardSearchPort>,
}

impl ClipboardSearchTool {
    /// A tool that searches through this port.
    pub fn new(clipboard: Arc<dyn ClipboardSearchPort>) -> Self {
        Self { clipboard }
    }
}

/// The tools of the clipboard module.
pub fn tools(clipboard: Arc<dyn ClipboardSearchPort>) -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(ClipboardSearchTool::new(clipboard))]
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for ClipboardSearchTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "clipboard_search".to_string(),
            module: "clipboard".to_string(),
            description: "Search the copy history of the person you are talking to. \
                The person is asked to approve each search first."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The words to find. Empty lists the newest items."
                    },
                    "limit": {
                        "type": "integer",
                        "description": "The most items to return. Default 10, at most 50.",
                        "default": DEFAULT_LIMIT,
                        "minimum": 1,
                        "maximum": MAX_LIMIT
                    }
                },
                "required": ["query"]
            }),
            risk: Risk::Read,
            approval: Some(ApprovalKind::Personal),
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        let person = ctx
            .actor
            .person
            .as_ref()
            .ok_or_else(|| PortError::other("the clipboard belongs to a person"))?;
        let query = args["query"]
            .as_str()
            .ok_or_else(|| PortError::other("the argument `query` is missing"))?;
        let limit = args["limit"].as_u64().map_or(DEFAULT_LIMIT, |limit| {
            limit.min(u64::from(MAX_LIMIT)) as u32
        });
        let found = self
            .clipboard
            .search(
                person,
                ClipboardSearch {
                    query: query.to_string(),
                    limit,
                },
            )
            .await?;
        let items: Vec<serde_json::Value> = found
            .clipboard_items
            .into_iter()
            .map(|item| {
                json!({
                    "kind": item.content_kind,
                    "text": item.plain_text,
                    "copied_at": item.copied_at,
                    "pinned": item.pinned,
                })
            })
            .collect();
        Ok(json!({ "clipboard_items": items }))
    }

    /// Copied text often comes from a web page or a message, so it counts as
    /// content from outside the house, as an email does (decision 2056).
    fn result_comes_from_outside(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_core::fakes::FakePermissionCheck;
    use heem_core::ports::permission::{Actor, Role};
    use heem_protocol::clipboard::{ClipboardItemId, ClipboardItemSummary, ClipboardSearchResult};
    use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

    use super::*;
    use heem_core::ports::ai::ToolCall;

    use crate::gateway::{AssistantModules, Caller, Gateway, ToolOutcome};

    #[derive(Default)]
    struct FakeClipboardSearch {
        calls: Mutex<Vec<(PersonId, ClipboardSearch)>>,
    }

    #[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
    #[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
    impl ClipboardSearchPort for FakeClipboardSearch {
        async fn search(
            &self,
            person: &PersonId,
            search: ClipboardSearch,
        ) -> Result<ClipboardSearchResult, PortError> {
            self.calls.lock().unwrap().push((person.clone(), search));
            Ok(ClipboardSearchResult {
                clipboard_items: vec![ClipboardItemSummary {
                    clipboard_item_id: ClipboardItemId("item-1".to_string()),
                    content_kind: "text".to_string(),
                    plain_text: "the wifi password".to_string(),
                    content: None,
                    content_on_device: false,
                    arrived_at: None,
                    cleaned_html: None,
                    source_app_name: None,
                    source_device_id: DeviceId("device-1".to_string()),
                    copied_at: Timestamp(5),
                    pinned: false,
                    from_password_manager: false,
                    local_only: false,
                }],
            })
        }
    }

    #[test]
    fn a_clipboard_search_result_comes_from_outside() {
        let tool = ClipboardSearchTool::new(Arc::new(FakeClipboardSearch::default()));
        assert!(tool.result_comes_from_outside());
    }

    #[test]
    fn a_clipboard_search_waits_for_approval_then_searches_the_actors_history() {
        let port = Arc::new(FakeClipboardSearch::default());
        let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
        gateway.register(Arc::new(ClipboardSearchTool::new(port.clone())));
        let caller = Caller {
            actor: Actor {
                device: DeviceId("device-1".to_string()),
                person: Some(PersonId("person-1".to_string())),
                role: Some(Role::Member),
            },
            assistant: AssistantId("assistant-1".to_string()),
            assistant_modules: AssistantModules::Named(BTreeSet::from(["clipboard".to_string()])),
            guest_assistant: false,
            capabilities: Default::default(),
            speaker_is_known: true,
            turn_read_outside: false,
        };
        let call = ToolCall {
            id: "call-1".to_string(),
            name: "clipboard_search".to_string(),
            args: json!({ "query": "wifi", "limit": 3 }),
        };

        let outcome = block_on(gateway.call(&caller, &call));
        assert_eq!(
            outcome,
            ToolOutcome::NeedsApproval {
                kind: ApprovalKind::Personal,
                touches_admin_matters: false,
                arguments: json!({ "query": "wifi", "limit": 3 }),
            }
        );
        // What is approved is what runs: a limit as text, out of range or an
        // unknown argument is refused before it asks, and a missing limit is
        // written in, so the approval shows it.
        for args in [
            json!({ "query": "wifi", "limit": "1" }),
            json!({ "query": "wifi", "limit": 51 }),
            json!({ "query": "wifi", "Limit": 1 }),
        ] {
            let refused = block_on(gateway.call(
                &caller,
                &ToolCall {
                    args,
                    ..call.clone()
                },
            ));
            assert!(matches!(refused, ToolOutcome::Failed { .. }), "{refused:?}");
        }
        let defaulted = ToolCall {
            args: json!({ "query": "wifi" }),
            ..call.clone()
        };
        let ToolOutcome::NeedsApproval { arguments, .. } =
            block_on(gateway.call(&caller, &defaulted))
        else {
            panic!("asks");
        };
        assert_eq!(arguments, json!({ "query": "wifi", "limit": 10 }));
        assert!(port.calls.lock().unwrap().is_empty());

        let outcome = block_on(gateway.call_approved(&caller, &call));
        let ToolOutcome::Done(result) = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(result["clipboard_items"][0]["text"], "the wifi password");
        let calls = port.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, PersonId("person-1".to_string()));
        assert_eq!(calls[0].1.query, "wifi");
        assert_eq!(calls[0].1.limit, 3);
    }
}
