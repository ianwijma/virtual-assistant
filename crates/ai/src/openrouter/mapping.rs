//! The pure parts: our types to genai's, and back.

use genai::chat::{
    ChatMessage, ChatRequest, ContentPart, MessageContent, StopReason as GenaiStopReason, Tool,
    ToolCall as GenaiToolCall, ToolResponse,
};
use heem_core::ports::ai::{AiRequest, ChatRole, StopReason, ToolCall};
use heem_core::ports::{PortError, PortErrorKind};

/// What stands for a dot in a tool name. OpenAI-style APIs allow only
/// letters, digits, `_` and `-` in a function name.
const DOT: &str = "__";

/// The name sent to the model: `lists.add_item` becomes `lists__add_item`.
pub fn encode_tool_name(name: &str) -> String {
    name.replace('.', DOT)
}

/// The name of a tool as the rest of the system knows it.
pub fn decode_tool_name(name: &str) -> String {
    name.replace(DOT, ".")
}

/// Our request as a genai chat request.
pub(super) fn build_chat_request(request: &AiRequest) -> Result<ChatRequest, PortError> {
    let mut messages = Vec::with_capacity(request.messages.len());
    for message in &request.messages {
        messages.push(match message.role {
            ChatRole::System => ChatMessage::system(message.text.clone()),
            ChatRole::User => ChatMessage::user(message.text.clone()),
            ChatRole::Assistant => assistant_message(message),
            ChatRole::Tool => {
                let id = message
                    .tool_call_id
                    .clone()
                    .ok_or_else(|| PortError::other("a tool result message has no tool_call_id"))?;
                ChatMessage::from(ToolResponse::new(id, message.text.clone()))
            }
        });
    }
    let mut chat_request = ChatRequest::new(messages);
    if !request.tools.is_empty() {
        let tools = request.tools.iter().map(|spec| {
            Tool::new(encode_tool_name(&spec.name))
                .with_description(spec.description.clone())
                .with_schema(spec.parameters.clone())
        });
        chat_request = chat_request.with_tools(tools);
    }
    Ok(chat_request)
}

fn assistant_message(message: &heem_core::ports::ai::ChatMessage) -> ChatMessage {
    if message.tool_calls.is_empty() {
        return ChatMessage::assistant(message.text.clone());
    }
    let mut parts = Vec::new();
    if !message.text.is_empty() {
        parts.push(ContentPart::Text(message.text.clone()));
    }
    for call in &message.tool_calls {
        parts.push(ContentPart::ToolCall(GenaiToolCall {
            call_id: call.id.clone(),
            fn_name: encode_tool_name(&call.name),
            fn_arguments: call.args.clone(),
            thought_signatures: None,
        }));
    }
    ChatMessage::assistant(MessageContent::from_parts(parts))
}

/// A tool call of the model as ours. `Err` when the arguments are not valid
/// JSON. A call without an id gets a generated one.
pub(super) fn tool_call_from_genai(call: GenaiToolCall, index: usize) -> Result<ToolCall, String> {
    let args = match call.fn_arguments {
        serde_json::Value::String(text) if text.trim().is_empty() => serde_json::json!({}),
        serde_json::Value::String(text) => serde_json::from_str(&text).map_err(|_| {
            format!(
                "the arguments of tool call {} are not valid JSON",
                call.fn_name
            )
        })?,
        serde_json::Value::Null => serde_json::json!({}),
        other => other,
    };
    let id = if call.call_id.trim().is_empty() {
        format!("call_{index}_{:016x}", fastrand_id())
    } else {
        call.call_id
    };
    Ok(ToolCall {
        id,
        name: decode_tool_name(&call.fn_name),
        args,
    })
}

/// A number that differs between calls, for ids. It need not be random.
fn fastrand_id() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

/// Why the turn ended. A turn with tool calls always ends as `ToolCalls`,
/// because some models report "stop" with them.
pub(super) fn stop_reason(reason: Option<GenaiStopReason>, has_tool_calls: bool) -> StopReason {
    if has_tool_calls {
        return StopReason::ToolCalls;
    }
    match reason {
        None | Some(GenaiStopReason::Completed(_) | GenaiStopReason::StopSequence(_)) => {
            StopReason::Finished
        }
        Some(GenaiStopReason::MaxTokens(_)) => StopReason::Length,
        Some(GenaiStopReason::ToolCall(_)) => {
            StopReason::Error("the model reported tool calls but sent none".to_owned())
        }
        Some(GenaiStopReason::ContentFilter(reason)) => {
            StopReason::Error(format!("the answer was filtered: {reason}"))
        }
        Some(GenaiStopReason::Other(reason)) => {
            StopReason::Error(format!("the model stopped: {reason}"))
        }
    }
}

/// A genai error as a port error.
pub(super) fn port_error(error: genai::Error) -> PortError {
    let kind = match error.status().map(|status| status.as_u16()) {
        Some(401..=403) => PortErrorKind::Refused,
        Some(404) => PortErrorKind::NotFound,
        Some(429 | 500..=599) => PortErrorKind::Unavailable,
        Some(_) => PortErrorKind::Other,
        None => PortErrorKind::Unavailable,
    };
    PortError::new(kind, error.to_string())
}

#[cfg(test)]
mod tests {
    use heem_core::ports::ai::ChatMessage as OurMessage;
    use heem_core::ports::permission::Risk;
    use heem_core::ports::tool::ToolSpec;

    use super::*;

    fn message(role: ChatRole, text: &str) -> OurMessage {
        OurMessage {
            role,
            text: text.to_owned(),
            tool_calls: Vec::new(),
            tool_call_id: None,
        }
    }

    #[test]
    fn tool_names_round_trip() {
        assert_eq!(encode_tool_name("lists.add_item"), "lists__add_item");
        assert_eq!(decode_tool_name("lists__add_item"), "lists.add_item");
        assert_eq!(decode_tool_name(&encode_tool_name("a.b_c")), "a.b_c");
        assert!(
            encode_tool_name("lists.add_item")
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        );
    }

    #[test]
    fn stop_reasons() {
        let done = |reason, calls| stop_reason(reason, calls);
        assert_eq!(done(None, false), StopReason::Finished);
        assert_eq!(
            done(Some(GenaiStopReason::Completed("stop".into())), false),
            StopReason::Finished
        );
        assert_eq!(
            done(Some(GenaiStopReason::MaxTokens("length".into())), false),
            StopReason::Length
        );
        assert_eq!(
            done(Some(GenaiStopReason::Completed("stop".into())), true),
            StopReason::ToolCalls
        );
        assert!(matches!(
            done(Some(GenaiStopReason::Other("error".into())), false),
            StopReason::Error(_)
        ));
    }

    #[test]
    fn request_maps_messages_and_tools() {
        let request = AiRequest {
            model: "openai/gpt-4o-mini".to_owned(),
            messages: vec![
                message(ChatRole::System, "be short"),
                message(ChatRole::User, "add milk"),
                OurMessage {
                    role: ChatRole::Assistant,
                    text: String::new(),
                    tool_calls: vec![ToolCall {
                        id: "c1".to_owned(),
                        name: "lists.add_item".to_owned(),
                        args: serde_json::json!({"list": "shop", "text": "milk"}),
                    }],
                    tool_call_id: None,
                },
                OurMessage {
                    role: ChatRole::Tool,
                    text: "{\"ok\":true}".to_owned(),
                    tool_calls: Vec::new(),
                    tool_call_id: Some("c1".to_owned()),
                },
            ],
            tools: vec![ToolSpec {
                name: "lists.add_item".to_owned(),
                module: "lists".to_owned(),
                description: "Add an item".to_owned(),
                parameters: serde_json::json!({"type": "object"}),
                risk: Risk::Read,
                approval: None,
                touches_admin_matters: false,
            }],
        };
        let built = build_chat_request(&request).unwrap();
        assert_eq!(built.messages.len(), 4);
        let calls = built.messages[2].content.tool_calls();
        assert_eq!(calls[0].fn_name, "lists__add_item");
        assert_eq!(calls[0].call_id, "c1");
        let responses = built.messages[3].content.tool_responses();
        assert_eq!(responses[0].call_id, "c1");
        let tools = built.tools.unwrap();
        assert_eq!(tools[0].name.as_ref(), "lists__add_item");
    }

    #[test]
    fn tool_result_needs_an_id() {
        let request = AiRequest {
            model: "m".to_owned(),
            messages: vec![message(ChatRole::Tool, "x")],
            tools: Vec::new(),
        };
        assert!(build_chat_request(&request).is_err());
    }

    #[test]
    fn model_tool_calls_are_parsed() {
        let call = |id: &str, args: serde_json::Value| GenaiToolCall {
            call_id: id.to_owned(),
            fn_name: "lists__add_item".to_owned(),
            fn_arguments: args,
            thought_signatures: None,
        };
        let parsed = tool_call_from_genai(call("c1", serde_json::json!({"a": 1})), 0).unwrap();
        assert_eq!(parsed.name, "lists.add_item");
        assert_eq!(parsed.id, "c1");
        let from_text =
            tool_call_from_genai(call("c2", serde_json::Value::String("{\"a\":2}".into())), 0)
                .unwrap();
        assert_eq!(from_text.args, serde_json::json!({"a": 2}));
        let no_id = tool_call_from_genai(call("", serde_json::json!({})), 3).unwrap();
        assert!(no_id.id.starts_with("call_3_"));
        assert!(
            tool_call_from_genai(call("c3", serde_json::Value::String("{oops".into())), 0).is_err()
        );
    }
}
