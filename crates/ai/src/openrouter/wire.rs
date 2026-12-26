//! The request body OpenRouter's `chat/completions` takes, and our request
//! mapped to it.

use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};

use heem_core::ports::PortError;
use heem_core::ports::ai::{AiRequest, ChatMessage, ChatRole};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::later_notes::fold_later_notes;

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

/// Which company serves the model. Every field is optional and left out of
/// the request when it is not set.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct ProviderRouting {
    /// Companies to try, in this order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Vec<String>>,
    /// Whether OpenRouter may fall back to another company.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_fallbacks: Option<bool>,
    /// Whether the company must support every parameter of the request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub require_parameters: Option<bool>,
    /// How to sort the companies, for example `price` or `latency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    /// Whether a company may keep the prompts: `allow` or `deny`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_collection: Option<String>,
}

/// The store forgets its oldest entries past this many.
const REASONING_LIMIT: usize = 256;

/// The thinking of earlier replies, by the id of each tool call in them.
/// Past [`REASONING_LIMIT`] entries the oldest are forgotten first, so a
/// running tool loop keeps its newest thinking.
#[derive(Debug, Default)]
pub(super) struct ReasoningStore {
    by_call: HashMap<String, Vec<Value>>,
    oldest_first: VecDeque<String>,
}

impl ReasoningStore {
    pub(super) fn get(&self, call_id: &str) -> Option<&Vec<Value>> {
        self.by_call.get(call_id)
    }

    pub(super) fn insert(&mut self, call_id: String, details: Vec<Value>) {
        if self.by_call.insert(call_id.clone(), details).is_none() {
            self.oldest_first.push_back(call_id);
        }
        while self.oldest_first.len() > REASONING_LIMIT {
            if let Some(oldest) = self.oldest_first.pop_front() {
                self.by_call.remove(&oldest);
            }
        }
    }
}

/// The body of one chat request.
#[derive(Debug, Serialize)]
pub(super) struct ChatBody {
    model: String,
    stream: bool,
    usage: Usage,
    stream_options: StreamOptions,
    messages: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<WireTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider: Option<ProviderRouting>,
}

#[derive(Debug, Serialize)]
struct Usage {
    include: bool,
}

#[derive(Debug, Serialize)]
struct StreamOptions {
    include_usage: bool,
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

/// Only these models take the prompt-keeping markers.
fn takes_cache_markers(model: &str) -> bool {
    model.starts_with("anthropic/") || model.starts_with("google/gemini")
}

fn text_content(text: &str, marked: bool) -> Value {
    if marked {
        json!([{ "type": "text", "text": text, "cache_control": { "type": "ephemeral" } }])
    } else {
        Value::String(text.to_owned())
    }
}

fn wire_message(
    message: &ChatMessage,
    marked: bool,
    reasoning: &ReasoningStore,
) -> Result<Value, PortError> {
    Ok(match message.role {
        ChatRole::System => {
            json!({ "role": "system", "content": text_content(&message.text, marked) })
        }
        ChatRole::User => json!({ "role": "user", "content": text_content(&message.text, marked) }),
        ChatRole::Assistant => {
            let mut wire = json!({ "role": "assistant" });
            wire["content"] = if message.text.is_empty() && !message.tool_calls.is_empty() {
                Value::Null
            } else {
                text_content(&message.text, marked)
            };
            if !message.tool_calls.is_empty() {
                wire["tool_calls"] = message
                    .tool_calls
                    .iter()
                    .map(|call| {
                        json!({
                            "id": call.id,
                            "type": "function",
                            "function": {
                                "name": encode_tool_name(&call.name),
                                "arguments": call.args.to_string(),
                            },
                        })
                    })
                    .collect();
                if let Some(details) = reasoning.get(&message.tool_calls[0].id) {
                    wire["reasoning_details"] = Value::Array(details.clone());
                }
            }
            wire
        }
        ChatRole::Tool => {
            let id = message
                .tool_call_id
                .as_ref()
                .ok_or_else(|| PortError::other("a tool result message has no tool_call_id"))?;
            json!({ "role": "tool", "tool_call_id": id, "content": text_content(&message.text, marked) })
        }
    })
}

/// Map our request to the body.
pub(super) fn chat_body(
    request: &AiRequest,
    routing: Option<&ProviderRouting>,
    reasoning: &ReasoningStore,
) -> Result<ChatBody, PortError> {
    let markers = takes_cache_markers(&request.model);
    // Many open models take system messages only at the start. The ones with
    // markers take a later one.
    let sent = if markers {
        Cow::Borrowed(request.messages.as_slice())
    } else {
        Cow::Owned(fold_later_notes(&request.messages))
    };
    // The fixed start: the first message, when it is the system's. A later one, such as
    // the note with the time, is different in every turn, also when it comes right
    // after the first in a conversation that begins.
    let start = usize::from(
        sent.first()
            .is_some_and(|message| message.role == ChatRole::System),
    );
    let fixed_start = start.checked_sub(1);
    // The end of the conversation so far, before the first later note: the next
    // turn starts with the same up to there, but without the note.
    let before_notes = sent[start..]
        .iter()
        .position(|message| message.role == ChatRole::System)
        .and_then(|offset| (start + offset).checked_sub(1));
    let last = sent
        .len()
        .checked_sub(1)
        .filter(|index| matches!(sent[*index].role, ChatRole::User | ChatRole::Tool));
    let mut messages = Vec::with_capacity(sent.len());
    for (index, message) in sent.iter().enumerate() {
        let marked = markers && [fixed_start, before_notes, last].contains(&Some(index));
        messages.push(wire_message(message, marked, reasoning)?);
    }
    let tools = request
        .tools
        .iter()
        .map(|spec| WireTool {
            r#type: "function",
            function: WireFunction {
                name: encode_tool_name(&spec.name),
                description: spec.description.clone(),
                parameters: spec.parameters.clone(),
            },
        })
        .collect();
    Ok(ChatBody {
        model: request.model.clone(),
        stream: true,
        usage: Usage { include: true },
        stream_options: StreamOptions {
            include_usage: true,
        },
        messages,
        tools,
        provider: routing.cloned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_round_trip() {
        assert_eq!(encode_tool_name("lists.add_item"), "lists__add_item");
        assert_eq!(decode_tool_name("lists__add_item"), "lists.add_item");
        assert_eq!(decode_tool_name(&encode_tool_name("a.b_c")), "a.b_c");
    }
}
