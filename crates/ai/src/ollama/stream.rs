//! Ollama's NDJSON answer turned into the events of a model turn.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::stream;
use heem_core::ports::ai::{AiEvent, StopReason, ToolCall};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::timeout_at;

use crate::limits::AnswerClock;

const THINK_OPEN: &str = "<think>";
const THINK_CLOSE: &str = "</think>";

static CALL_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Deserialize)]
struct Line {
    #[serde(default)]
    message: Option<LineMessage>,
    #[serde(default)]
    done: bool,
    #[serde(default)]
    done_reason: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LineMessage {
    #[serde(default)]
    content: String,
    #[serde(default)]
    tool_calls: Vec<LineToolCall>,
}

#[derive(Debug, Deserialize)]
struct LineToolCall {
    #[serde(default)]
    id: Option<String>,
    function: LineFunction,
}

#[derive(Debug, Deserialize)]
struct LineFunction {
    name: String,
    #[serde(default)]
    arguments: Value,
}

/// Drops `<think>...</think>` blocks from text that arrives in pieces.
#[derive(Default)]
struct ThinkFilter {
    inside: bool,
    /// The end of the last piece, which may be the start of a tag.
    carry: String,
}

impl ThinkFilter {
    fn push(&mut self, piece: &str) -> String {
        let mut rest = std::mem::take(&mut self.carry);
        rest.push_str(piece);
        let mut out = String::new();
        loop {
            if self.inside {
                if let Some(at) = rest.find(THINK_CLOSE) {
                    rest = rest[at + THINK_CLOSE.len()..].to_string();
                    self.inside = false;
                    continue;
                }
            } else {
                let open = rest.find(THINK_OPEN);
                let close = rest.find(THINK_CLOSE);
                match (open, close) {
                    // A closing tag with no opening before it: drop what is
                    // still pending up to it. Text sent earlier stays sent.
                    (open, Some(at)) if open.is_none_or(|open| at < open) => {
                        rest = rest[at + THINK_CLOSE.len()..].to_string();
                        continue;
                    }
                    (Some(at), _) => {
                        out.push_str(&rest[..at]);
                        rest = rest[at + THINK_OPEN.len()..].to_string();
                        self.inside = true;
                        continue;
                    }
                    _ => {}
                }
            }
            let held = (1..THINK_CLOSE.len())
                .rev()
                .find(|&n| {
                    rest.ends_with(&THINK_CLOSE[..n])
                        || (!self.inside
                            && n < THINK_OPEN.len()
                            && rest.ends_with(&THINK_OPEN[..n]))
                })
                .unwrap_or(0);
            let keep_from = rest.len() - held;
            if !self.inside {
                out.push_str(&rest[..keep_from]);
            }
            self.carry = rest[keep_from..].to_string();
            return out;
        }
    }

    /// The held-back end of the text, at the end of the answer.
    fn finish(&mut self) -> String {
        let carry = std::mem::take(&mut self.carry);
        if self.inside { String::new() } else { carry }
    }
}

struct State {
    response: reqwest::Response,
    clock: AnswerClock,
    buffer: Vec<u8>,
    pending: VecDeque<AiEvent>,
    filter: ThinkFilter,
    calls: Vec<ToolCall>,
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
        if text.is_empty() {
            return;
        }
        let line: Line = match serde_json::from_str(text) {
            Ok(line) => line,
            Err(error) => return self.fail(format!("the model server sent a bad line: {error}")),
        };
        if let Some(error) = line.error {
            return self.fail(error);
        }
        if let Some(message) = line.message {
            let shown = self.filter.push(&message.content);
            if !shown.is_empty() {
                self.pending.push_back(AiEvent::Text(shown));
            }
            for call in message.tool_calls {
                let index = self.calls.len();
                let id = call.id.filter(|id| !id.is_empty()).unwrap_or_else(|| {
                    let n = CALL_COUNTER.fetch_add(1, Ordering::Relaxed);
                    format!("call_{index}_{n}")
                });
                match arguments(call.function.arguments) {
                    Ok(args) => self.calls.push(ToolCall {
                        id,
                        name: call.function.name,
                        args,
                    }),
                    Err(message) => {
                        self.calls.clear();
                        return self.fail(message);
                    }
                }
            }
        }
        if line.done {
            let rest = self.filter.finish();
            if !rest.is_empty() {
                self.pending.push_back(AiEvent::Text(rest));
            }
            let stop = if !self.calls.is_empty() {
                StopReason::ToolCalls
            } else {
                match line.done_reason.as_deref() {
                    Some("length") => StopReason::Length,
                    Some("stop") | None => StopReason::Finished,
                    Some(other) => StopReason::Error(format!("the model stopped: {other}")),
                }
            };
            self.pending
                .extend(self.calls.drain(..).map(AiEvent::ToolCall));
            self.pending.push_back(AiEvent::Done { stop });
            self.finished = true;
        }
    }
}

fn arguments(value: Value) -> Result<Value, String> {
    match value {
        Value::Null => Ok(json!({})),
        Value::String(text) if text.trim().is_empty() => Ok(json!({})),
        Value::String(text) => serde_json::from_str(&text)
            .map_err(|error| format!("the model sent tool arguments that are not JSON: {error}")),
        other => Ok(other),
    }
}

/// The events of one answer. Dropping the stream drops the request.
pub(super) fn events(
    response: reqwest::Response,
    clock: AnswerClock,
) -> impl futures::Stream<Item = AiEvent> + Send {
    let state = State {
        response,
        clock,
        buffer: Vec::new(),
        pending: VecDeque::new(),
        filter: ThinkFilter::default(),
        calls: Vec::new(),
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
                    state.clock.heard();
                    state.buffer.extend_from_slice(&chunk);
                }
                Ok(None) => {
                    let rest = std::mem::take(&mut state.buffer);
                    state.handle_line(&rest);
                    if !state.finished {
                        state.fail("the stream ended before the model finished".to_string());
                    }
                }
                Err(error) => state.fail(format!("the connection to the model failed: {error}")),
            }
        }
    })
}

#[cfg(test)]
mod filter_tests {
    use super::ThinkFilter;

    #[test]
    fn lone_closing_tag_is_dropped_and_carry_is_flushed() {
        let mut filter = ThinkFilter::default();
        let mut shown = filter.push("reasoning</think>Hel");
        shown.push_str(&filter.push("lo <th"));
        shown.push_str(&filter.finish());
        assert_eq!(shown, "Hello <th");
    }
}
