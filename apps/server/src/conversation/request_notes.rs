//! What a turn leaves for the request list of the admin panel: where its words are
//! saved, and which tools it used and for how long. Never what a tool was given or gave
//! back.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use heem_core::ports::clock::Clock;
use heem_modules::ToolOutcome;
use heem_protocol::ids::PersonId;

use super::Conversations;
use crate::voice::{RequestDetails, RequestDetailsSource, RequestToolCall, WordsPlace};

/// How many spoken requests wait for their timeline, the oldest going first. A request
/// that never gets a timeline leaves its notes to this.
const WAITING_LIMIT: usize = 64;

/// How long a timeline waits for its turn to end. A request that is over has its turn
/// stopped, but a tool that sends or changes something may still end.
const SETTLE_WAIT: Duration = Duration::from_secs(10);

/// The notes of one turn, made while it runs.
pub(crate) struct TurnNotes {
    clock: Arc<dyn Clock>,
    /// Who the turn was for. No person is a guest.
    person: Option<PersonId>,
    noted: Mutex<Noted>,
    settled: Condvar,
}

#[derive(Default)]
struct Noted {
    words: Option<WordsPlace>,
    first_text_ms: Option<u64>,
    tool_calls: Vec<NotedCall>,
    is_settled: bool,
}

struct NotedCall {
    tool_name: String,
    started_ms: u64,
    /// When it ended, and how. None while it runs.
    ended: Option<(u64, &'static str)>,
}

impl TurnNotes {
    pub(super) fn new(clock: Arc<dyn Clock>, person: Option<PersonId>) -> Arc<Self> {
        Arc::new(Self {
            clock,
            person,
            noted: Mutex::default(),
            settled: Condvar::new(),
        })
    }

    fn noted(&self) -> MutexGuard<'_, Noted> {
        self.noted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The person's words are saved as this entry.
    pub(super) fn words_saved(&self, conversation: &str, entry_number: i64) {
        self.noted().words = Some(WordsPlace {
            conversation_id: conversation.to_string(),
            entry_number,
        });
    }

    /// Words of the answer came. Only the first time counts.
    pub(super) fn text_came(&self) {
        let now = self.clock.monotonic_ms();
        self.noted().first_text_ms.get_or_insert(now);
    }

    /// When the first words of the answer came.
    pub(super) fn first_text_ms(&self) -> Option<u64> {
        self.noted().first_text_ms
    }

    /// A tool starts. Gives its place, for [`Self::call_ended`].
    pub(super) fn call_started(&self, tool_name: &str) -> usize {
        let started_ms = self.clock.monotonic_ms();
        let calls = &mut self.noted().tool_calls;
        calls.push(NotedCall {
            tool_name: tool_name.to_string(),
            started_ms,
            ended: None,
        });
        calls.len() - 1
    }

    pub(super) fn call_ended(&self, place: usize, outcome: &ToolOutcome) {
        let now = self.clock.monotonic_ms();
        if let Some(call) = self.noted().tool_calls.get_mut(place) {
            call.ended = Some((now, outcome_name(outcome)));
        }
    }

    /// The turn is over: nothing is noted any more.
    fn settle(&self) {
        self.noted().is_settled = true;
        self.settled.notify_all();
    }

    /// What the turn left. A call that has not ended was cut off with the turn.
    pub(super) fn details(&self) -> RequestDetails {
        let now = self.clock.monotonic_ms();
        let noted = self.noted();
        RequestDetails {
            person: self.person.clone(),
            words: noted.words.clone(),
            tool_calls: noted
                .tool_calls
                .iter()
                .map(|call| {
                    let (ended_monotonic_ms, outcome) = call.ended.unwrap_or((now, "cut_off"));
                    RequestToolCall {
                        tool_name: call.tool_name.clone(),
                        started_monotonic_ms: call.started_ms,
                        ended_monotonic_ms,
                        outcome,
                    }
                })
                .collect(),
        }
    }
}

/// How a call ended, as `request_timeline_tool_calls` names it.
fn outcome_name(outcome: &ToolOutcome) -> &'static str {
    match outcome {
        ToolOutcome::Done(_) => "done",
        ToolOutcome::Failed { .. } => "failed",
        ToolOutcome::Refused { .. } => "refused",
        ToolOutcome::TimedOut { .. } => "timed_out",
        ToolOutcome::NeedsApproval { .. } => "approval_needed",
    }
}

/// Settles the notes of a turn when it is dropped, however the turn ends.
pub(super) struct SettleAtEnd(pub(super) Arc<TurnNotes>);

impl Drop for SettleAtEnd {
    fn drop(&mut self) {
        self.0.settle();
    }
}

/// The notes of the spoken requests whose timeline is not kept yet, by request id. In
/// memory, forgotten on restart, like the timeline itself until it is kept.
#[derive(Default)]
pub(super) struct WaitingNotes(Mutex<VecDeque<(String, Arc<TurnNotes>)>>);

impl WaitingNotes {
    pub(super) fn add(&self, request_id: &str, notes: Arc<TurnNotes>) {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if waiting.len() >= WAITING_LIMIT {
            waiting.pop_front();
        }
        waiting.push_back((request_id.to_string(), notes));
    }

    fn take(&self, request_id: &str) -> Option<Arc<TurnNotes>> {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let place = waiting.iter().position(|(id, _)| id == request_id)?;
        waiting.remove(place).map(|(_, notes)| notes)
    }
}

impl RequestDetailsSource for Conversations {
    fn take(&self, request_id: &str) -> Option<RequestDetails> {
        let notes = self.waiting_notes.take(request_id)?;
        drop(
            notes
                .settled
                .wait_timeout_while(notes.noted(), SETTLE_WAIT, |noted| !noted.is_settled)
                .unwrap_or_else(PoisonError::into_inner),
        );
        Some(notes.details())
    }
}
