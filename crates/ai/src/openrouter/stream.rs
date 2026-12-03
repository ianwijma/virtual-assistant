//! The genai stream as a stream of [`AiEvent`].

use std::collections::VecDeque;
use std::pin::Pin;

use futures::{Stream, StreamExt};
use genai::chat::{ChatStreamEvent, StreamEnd};
use heem_core::ports::ai::{AiEvent, StopReason};

use super::mapping::{stop_reason, tool_call_from_genai};

type GenaiStream = Pin<Box<dyn Stream<Item = genai::Result<ChatStreamEvent>> + Send>>;

struct State {
    inner: GenaiStream,
    queue: VecDeque<AiEvent>,
    finished: bool,
}

/// Text arrives as it comes. Tool calls come whole, at the end, with one
/// `Done` last. Dropping the stream drops the request.
pub(super) fn events(inner: GenaiStream) -> impl Stream<Item = AiEvent> + Send + 'static {
    let state = State {
        inner,
        queue: VecDeque::new(),
        finished: false,
    };
    futures::stream::unfold(state, |mut state| async move {
        loop {
            if let Some(event) = state.queue.pop_front() {
                return Some((event, state));
            }
            if state.finished {
                return None;
            }
            match state.inner.next().await {
                Some(Ok(ChatStreamEvent::Chunk(chunk))) => {
                    if !chunk.content.is_empty() {
                        state.queue.push_back(AiEvent::Text(chunk.content));
                    }
                }
                Some(Ok(ChatStreamEvent::End(end))) => {
                    state.finished = true;
                    state.queue.extend(end_events(end));
                }
                Some(Ok(_)) => {}
                Some(Err(error)) => {
                    state.finished = true;
                    state
                        .queue
                        .push_back(done(StopReason::Error(error.to_string())));
                }
                None => {
                    state.finished = true;
                    state.queue.push_back(done(StopReason::Error(
                        "the stream ended before the model finished".to_owned(),
                    )));
                }
            }
        }
    })
}

fn done(stop: StopReason) -> AiEvent {
    AiEvent::Done { stop }
}

/// The tool calls the turn ended with, then `Done`.
fn end_events(end: StreamEnd) -> Vec<AiEvent> {
    let mut events = Vec::new();
    let calls = end
        .captured_content
        .map(|content| content.into_tool_calls())
        .unwrap_or_default();
    let has_calls = !calls.is_empty();
    for (index, call) in calls.into_iter().enumerate() {
        match tool_call_from_genai(call, index) {
            Ok(call) => events.push(AiEvent::ToolCall(call)),
            Err(message) => {
                // A broken call ends the turn, and no call of it is run.
                return vec![done(StopReason::Error(message))];
            }
        }
    }
    events.push(done(stop_reason(end.captured_stop_reason, has_calls)));
    events
}
