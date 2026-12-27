//! OpenRouter's server-sent events turned into the events of a model turn.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use futures::stream;
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::timeout_at;

use super::wire::{ReasoningStore, decode_tool_name};
use crate::limits::AnswerClock;

static CALL_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Deserialize)]
struct Chunk {
    #[serde(default)]
    choices: Vec<Choice>,
    #[serde(default)]
    error: Option<ChunkError>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
struct ChunkError {
    #[serde(default)]
    message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    #[serde(default)]
    delta: Delta,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Delta {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<DeltaToolCall>>,
    #[serde(default)]
    reasoning_details: Option<Vec<Value>>,
}

#[derive(Debug, Deserialize)]
struct DeltaToolCall {
    #[serde(default)]
    index: u32,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    function: Option<DeltaFunction>,
}

#[derive(Debug, Deserialize)]
struct DeltaFunction {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Usage {
    #[serde(default)]
    prompt_tokens: Option<u64>,
    #[serde(default)]
    completion_tokens: Option<u64>,
    #[serde(default)]
    total_tokens: Option<u64>,
    #[serde(default)]
    prompt_tokens_details: Option<PromptTokensDetails>,
    #[serde(default)]
    cost: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct PromptTokensDetails {
    #[serde(default)]
    cached_tokens: Option<u64>,
}

/// Join a streamed piece of thinking into the block of the same `index` and
/// `type`, so the blocks go back as the model produced them: the text pieces
/// are joined, and the fields that come once (such as `signature`) are kept.
/// A piece without an index is a block of its own.
fn join_reasoning(blocks: &mut Vec<Value>, piece: Value) {
    let index = piece.get("index").and_then(Value::as_u64);
    let kind = piece.get("type").cloned();
    let block = index.and_then(|index| {
        blocks.iter_mut().find(|block| {
            block.get("index").and_then(Value::as_u64) == Some(index)
                && block.get("type").cloned() == kind
        })
    });
    let (Some(Value::Object(block)), Value::Object(piece)) = (block, &piece) else {
        blocks.push(piece);
        return;
    };
    for (key, value) in piece {
        match (block.get_mut(key), value) {
            (Some(Value::String(joined)), Value::String(more))
                if matches!(key.as_str(), "text" | "summary" | "data") =>
            {
                joined.push_str(more);
            }
            (_, Value::Null) => {}
            _ => {
                block.insert(key.clone(), value.clone());
            }
        }
    }
}

/// A tool call that arrives in pieces.
#[derive(Default)]
struct PartialCall {
    id: String,
    name: String,
    arguments: String,
    /// How many bytes of `arguments` were cut into pieces.
    passed_on: usize,
    /// Pieces that wait for the name, which can also come in parts.
    held: Vec<String>,
    name_settled: bool,
}

impl PartialCall {
    /// Take what arrived since the last piece, without leading whitespace.
    fn cut_piece(&mut self) {
        let leading = self.arguments.len() - self.arguments.trim_start().len();
        let start = self.passed_on.max(leading);
        // Arguments that came before the name wait in `arguments` itself.
        if !self.name.is_empty() && start < self.arguments.len() {
            self.held.push(self.arguments[start..].to_owned());
            self.passed_on = self.arguments.len();
        }
    }

    /// The held pieces as events, under the name as it is now.
    fn release(&mut self, call_index: u32) -> impl Iterator<Item = AiEvent> {
        let tool_name = decode_tool_name(&self.name);
        self.held
            .drain(..)
            .map(move |arguments_piece| AiEvent::ToolCallPiece {
                call_index,
                tool_name: tool_name.clone(),
                arguments_piece,
            })
    }
}

struct State {
    response: reqwest::Response,
    clock: AnswerClock,
    store: Arc<Mutex<ReasoningStore>>,
    buffer: Vec<u8>,
    pending: VecDeque<AiEvent>,
    partial_calls: BTreeMap<u32, PartialCall>,
    reasoning_details: Vec<Value>,
    finish_reason: Option<String>,
    finished: bool,
}

impl State {
    fn take_too_long(&mut self) {
        self.pending.push_back(AiEvent::Done {
            stop: StopReason::TimedOut,
        });
        self.finished = true;
    }

    fn fail(&mut self, message: String) {
        self.pending.push_back(AiEvent::Done {
            stop: StopReason::Error(message),
        });
        self.finished = true;
    }

    fn handle_line(&mut self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim();
        let Some(payload) = text.strip_prefix("data:") else {
            // Blank lines, `: OPENROUTER PROCESSING` comments and other fields.
            return;
        };
        let payload = payload.trim();
        if payload == "[DONE]" {
            return self.finish();
        }
        let chunk: Chunk = match serde_json::from_str(payload) {
            Ok(chunk) => chunk,
            Err(error) => return self.fail(format!("the model server sent a bad chunk: {error}")),
        };
        if let Some(error) = chunk.error {
            let message = error
                .message
                .unwrap_or_else(|| "the model server reported an error".to_owned());
            return self.fail(message);
        }
        if let Some(usage) = chunk.usage {
            tracing::debug!(
                prompt_tokens = usage.prompt_tokens,
                completion_tokens = usage.completion_tokens,
                total_tokens = usage.total_tokens,
                cached_tokens = usage
                    .prompt_tokens_details
                    .and_then(|details| details.cached_tokens),
                cost = usage.cost,
                "OpenRouter usage"
            );
        }
        let Some(choice) = chunk.choices.into_iter().next() else {
            return;
        };
        if let Some(content) = choice.delta.content.filter(|content| !content.is_empty()) {
            self.pending.push_back(AiEvent::Text(content));
        }
        for piece in choice.delta.tool_calls.unwrap_or_default() {
            let call = self.partial_calls.entry(piece.index).or_default();
            if let Some(id) = piece.id.filter(|id| !id.is_empty()) {
                call.id = id;
            }
            let mut has_name_part = false;
            let mut has_arguments = false;
            if let Some(function) = piece.function {
                if let Some(name) = function.name {
                    has_name_part = !name.is_empty();
                    call.name.push_str(&name);
                }
                if let Some(arguments) = function.arguments {
                    has_arguments = !arguments.is_empty();
                    call.arguments.push_str(&arguments);
                }
            }
            call.cut_piece();
            // Arguments without a part of the name mean the name is complete.
            call.name_settled |= has_arguments && !has_name_part && !call.name.is_empty();
            if call.name_settled {
                // A name part after an arguments-only delta is not expected.
                // The final `ToolCall` corrects it.
                self.pending.extend(call.release(piece.index));
            }
        }
        for piece in choice.delta.reasoning_details.unwrap_or_default() {
            join_reasoning(&mut self.reasoning_details, piece);
        }
        if let Some(reason) = choice.finish_reason {
            self.finish_reason = Some(reason);
        }
    }

    /// The end of the answer: the tool calls, then `Done`.
    fn finish(&mut self) {
        let mut calls = Vec::new();
        let mut held_pieces = Vec::new();
        for (index, mut partial) in std::mem::take(&mut self.partial_calls) {
            let args = if partial.arguments.trim().is_empty() {
                json!({})
            } else {
                match serde_json::from_str(&partial.arguments) {
                    Ok(args) => args,
                    Err(error) => {
                        return self.fail(format!("broken tool call arguments: {error}"));
                    }
                }
            };
            held_pieces.extend(partial.release(index));
            let id = if partial.id.is_empty() {
                let n = CALL_COUNTER.fetch_add(1, Ordering::Relaxed);
                format!("call_{index}_{n}")
            } else {
                partial.id
            };
            calls.push(ToolCall {
                id,
                name: decode_tool_name(&partial.name),
                args,
            });
        }
        let stop = if !calls.is_empty() {
            StopReason::ToolCalls
        } else {
            match self.finish_reason.as_deref() {
                Some("stop") | None => StopReason::Finished,
                Some("tool_calls") => {
                    StopReason::Error("the model stopped for tool calls but sent none".to_owned())
                }
                Some("length") => StopReason::Length,
                Some("error") => StopReason::Error("the model stopped with an error".to_owned()),
                Some(other) => StopReason::Error(format!("the model stopped: {other}")),
            }
        };
        if !calls.is_empty() && !self.reasoning_details.is_empty() {
            let mut store = self
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for call in &calls {
                store.insert(call.id.clone(), self.reasoning_details.clone());
            }
        }
        self.pending.extend(held_pieces);
        self.pending
            .extend(calls.into_iter().map(AiEvent::ToolCall));
        self.pending.push_back(AiEvent::Done { stop });
        self.finished = true;
    }
}

/// The events of one answer. Dropping the stream drops the request.
pub(super) fn events(
    response: reqwest::Response,
    store: Arc<Mutex<ReasoningStore>>,
    clock: AnswerClock,
) -> impl futures::Stream<Item = AiEvent> + Send {
    let state = State {
        response,
        clock,
        store,
        buffer: Vec::new(),
        pending: VecDeque::new(),
        partial_calls: BTreeMap::new(),
        reasoning_details: Vec::new(),
        finish_reason: None,
        finished: false,
    };
    stream::unfold(state, |mut state| async move {
        loop {
            if let Some(event) = state.pending.pop_front() {
                state.clock.passed_on(&event);
                return Some((event, state));
            }
            if state.finished {
                return None;
            }
            if let Some(end) = state.buffer.iter().position(|&byte| byte == b'\n') {
                let line: Vec<u8> = state.buffer.drain(..=end).collect();
                state.handle_line(&line);
                continue;
            }
            let wait_until = state.clock.wait_until();
            let Ok(chunk) = timeout_at(wait_until, state.response.chunk()).await else {
                state.take_too_long();
                continue;
            };
            match chunk {
                Ok(Some(chunk)) => {
                    // Also a `: OPENROUTER PROCESSING` comment is a sign of life.
                    state.clock.heard();
                    state.buffer.extend_from_slice(&chunk);
                }
                Ok(None) => {
                    let rest = std::mem::take(&mut state.buffer);
                    state.handle_line(&rest);
                    if !state.finished {
                        if state.finish_reason.is_some() {
                            state.finish();
                        } else {
                            state.fail("the stream ended before the model finished".to_owned());
                        }
                    }
                }
                Err(error) => state.fail(format!("the connection to the model failed: {error}")),
            }
        }
    })
}
