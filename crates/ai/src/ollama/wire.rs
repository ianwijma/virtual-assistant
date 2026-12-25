//! The request body Ollama's `/api/chat` takes, and our request mapped to it.

use heem_core::ports::ai::{AiRequest, ChatRole};
use serde::Serialize;
use serde_json::Value;

use crate::later_notes::fold_later_notes;

/// The body of one chat request.
#[derive(Debug, Serialize)]
pub(super) struct ChatBody {
    model: String,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep_alive: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<Options>,
    messages: Vec<WireMessage>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<WireTool>,
}

#[derive(Debug, Serialize)]
struct Options {
    num_ctx: u32,
}

#[derive(Debug, Serialize)]
struct WireMessage {
    role: &'static str,
    content: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tool_calls: Vec<WireToolCall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_name: Option<String>,
}

#[derive(Debug, Serialize)]
struct WireToolCall {
    function: WireCall,
}

#[derive(Debug, Serialize)]
struct WireCall {
    name: String,
    arguments: Value,
}

#[derive(Debug, Serialize)]
struct WireTool {
    r#type: &'static str,
    function: WireFunction,
}

#[derive(Debug, Serialize)]
struct WireFunction {
    name: String,
    description: String,
    parameters: Value,
}

/// Map our request to the body. Tool names are sent as they are. System messages
/// go only at the start: a later one is put into the person's words.
pub(super) fn chat_body(
    request: &AiRequest,
    context_window: Option<u32>,
    keep_alive: Option<&str>,
) -> ChatBody {
    let sent = fold_later_notes(&request.messages);
    let messages = sent
        .iter()
        .enumerate()
        .map(|(index, message)| {
            let role = match message.role {
                ChatRole::System => "system",
                ChatRole::User => "user",
                ChatRole::Assistant => "assistant",
                ChatRole::Tool => "tool",
            };
            // Ollama matches a result to its call by name, not by id.
            let tool_name = message.tool_call_id.as_ref().and_then(|id| {
                sent[..index]
                    .iter()
                    .flat_map(|earlier| &earlier.tool_calls)
                    .rev()
                    .find(|call| &call.id == id)
                    .map(|call| call.name.clone())
            });
            WireMessage {
                role,
                content: message.text.clone(),
                tool_calls: message
                    .tool_calls
                    .iter()
                    .map(|call| WireToolCall {
                        function: WireCall {
                            name: call.name.clone(),
                            arguments: call.args.clone(),
                        },
                    })
                    .collect(),
                tool_name,
            }
        })
        .collect();
    let tools = request
        .tools
        .iter()
        .map(|spec| WireTool {
            r#type: "function",
            function: WireFunction {
                name: spec.name.clone(),
                description: spec.description.clone(),
                parameters: spec.parameters.clone(),
            },
        })
        .collect();
    ChatBody {
        model: request.model.clone(),
        stream: true,
        keep_alive: keep_alive.map(str::to_string),
        options: context_window.map(|num_ctx| Options { num_ctx }),
        messages,
        tools,
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::ai::{ChatMessage, ToolCall};
    use serde_json::json;

    use super::*;

    /// Ollama copies every system message to the top, and templates such as those
    /// of `llama3.1` and `mistral` give the tools only when the person's words
    /// are the last message.
    #[test]
    fn a_later_system_message_goes_into_the_words_of_the_person() {
        let message = |role, text: &str| ChatMessage {
            role,
            text: text.to_string(),
            tool_calls: Vec::new(),
            tool_call_id: None,
        };
        let request = AiRequest {
            model: "llama3.1".to_string(),
            messages: vec![
                message(ChatRole::System, "Be short."),
                message(ChatRole::User, "Hi"),
                message(ChatRole::System, "The person approved it."),
                message(ChatRole::Assistant, "Done."),
                message(ChatRole::System, "It is Friday, 22:05."),
                message(ChatRole::User, "Set an alarm for 7"),
            ],
            tools: Vec::new(),
        };
        let body = serde_json::to_value(chat_body(&request, None, None)).unwrap();
        let sent: Vec<_> = body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| (m["role"].as_str().unwrap(), m["content"].as_str().unwrap()))
            .collect();
        assert_eq!(
            sent,
            [
                ("system", "Be short."),
                ("user", "Hi"),
                ("user", "(Note: The person approved it.)"),
                ("assistant", "Done."),
                ("user", "(Note: It is Friday, 22:05.) Set an alarm for 7"),
            ]
        );
    }

    #[test]
    fn tool_result_gets_the_name_of_its_call() {
        let call = ToolCall {
            id: "call_1".to_string(),
            name: "lists.add_item".to_string(),
            args: json!({"text": "eggs"}),
        };
        let request = AiRequest {
            model: "m".to_string(),
            messages: vec![
                ChatMessage {
                    role: ChatRole::Assistant,
                    text: String::new(),
                    tool_calls: vec![call],
                    tool_call_id: None,
                },
                ChatMessage {
                    role: ChatRole::Tool,
                    text: "done".to_string(),
                    tool_calls: Vec::new(),
                    tool_call_id: Some("call_1".to_string()),
                },
            ],
            tools: Vec::new(),
        };
        let body = serde_json::to_value(chat_body(&request, None, None)).unwrap();
        assert_eq!(body["messages"][1]["tool_name"], "lists.add_item");
        assert_eq!(
            body["messages"][0]["tool_calls"][0]["function"]["name"],
            "lists.add_item"
        );
        assert!(body.get("options").is_none());
        assert!(body.get("tools").is_none());
    }
}
