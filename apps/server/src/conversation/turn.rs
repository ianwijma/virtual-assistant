//! One turn: the model loop, the tool calls and the saving. A turn starts from
//! a typed message, or from an approval that was settled.

use std::sync::Arc;

use std::panic::AssertUnwindSafe;

use futures::{FutureExt, StreamExt};
use heem_core::approvals::{
    ApprovalForm, ApprovalKind, ApprovalOrigin, ApprovalRequest, SettledApproval, Settlement,
    WaitingToolCall, approval_rows, plain_lines,
};
use heem_core::character::without_tag_brackets;
use heem_core::ports::ai::{AiEvent, AiRequest, ChatMessage, ChatRole, StopReason, ToolCall};
use heem_core::ports::permission::Actor;
use heem_core::ports::{PortError, PortErrorKind};
use heem_modules::{Caller, Gateway, ToolOutcome};
use heem_protocol::ids::{AssistantId, DeviceId};
use heem_protocol::voice::DeviceState;
use heem_voice::stream::{RequestTimeline, TimelineStep};
use serde_json::json;
use tokio::task::JoinHandle;

use super::on_device::TypedTurnGuard;
use super::output::{Output, RunningEffects};
use super::request_notes::TurnNotes;
use super::store::NewEntry;
use super::used_tools::{TimedOutTools, UsedTools};
use super::{
    Conversations, FAILED_SENTENCE, GUESTS_REFUSED_SENTENCE, NOT_SHARED_SENTENCE, PersonsWords,
    ReplySink, STEP_LIMIT, SavedAnswer, TOOK_TOO_LONG_SENTENCE, ToolInputWatcher, TurnOrigin,
    WatchedTurn,
};
use crate::assistants::Assistant;
use crate::harness::instructions::{instructions, turn_note};
use crate::identity::secrets::new_id;

fn chat(role: ChatRole, text: &str) -> ChatMessage {
    ChatMessage {
        role,
        text: text.to_string(),
        tool_calls: Vec::new(),
        tool_call_id: None,
    }
}

/// An entry to save for this turn.
pub(super) fn entry(from: &TurnOrigin, role: ChatRole, text: String) -> NewEntry {
    NewEntry {
        role,
        text,
        shown_text: None,
        tool_calls: Vec::new(),
        tool_call_id: None,
        device: from.actor.device.clone(),
        was_typed: true,
    }
}

/// What the model is told when an approval ended, as a system message.
fn settlement_note(settled: &SettledApproval) -> String {
    let what = match &settled.request.waiting_tool_call {
        Some(waiting) => format!("the request to use {}", waiting.tool_name),
        None => format!("the question \"{}\"", settled.request.prompt_text),
    };
    match &settled.settlement {
        Settlement::Approved => format!("The person approved {what}."),
        Settlement::Refused => format!("The person refused {what}."),
        Settlement::Dismissed => format!("The person dismissed {what}."),
        Settlement::Expired => {
            format!("The person did not answer {what} in time (it expired).")
        }
        Settlement::CountedAsNo => format!(
            "The person did not answer {what} before the conversation stopped, which counts as no."
        ),
        Settlement::Answered(text) => format!("The person answered {what}: {text}"),
    }
}

/// A tool call that runs while the model is still talking.
struct RunningCall {
    call: ToolCall,
    state: CallState,
}

/// Where a tool call is. A call that could cause a harm outside the house is
/// held until the reads of its batch are known, because one of them may mark
/// the turn.
enum CallState {
    Held,
    Started(AbortOnDrop),
    Finished(ToolOutcome),
}

/// A started call's task. Dropping it, as when the turn is cancelled, stops the task.
struct AbortOnDrop(JoinHandle<ToolOutcome>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Start a tool call on its own task. A call with an effect is noted in `effects` until it
/// is saved, and is not started any more once the turn is cut. A tool that ran out of time
/// in this turn is not started again.
fn start_call(
    gateway: &Arc<Gateway>,
    caller: &Caller,
    call: &ToolCall,
    effects: &Arc<RunningEffects>,
    timed_out: &Arc<TimedOutTools>,
    used_tools: &Arc<UsedTools>,
) -> CallState {
    if let Some(refusal) = timed_out.refusal(&call.name) {
        return CallState::Finished(refusal);
    }
    let effect = if gateway.has_effect(&call.name) {
        if effects.is_cut() {
            return CallState::Finished(not_started_after_cut());
        }
        Some(effects.begin(call))
    } else {
        None
    };
    let gateway = gateway.clone();
    let caller = caller.clone();
    let call = call.clone();
    let timed_out = timed_out.clone();
    let used_tools = used_tools.clone();
    CallState::Started(AbortOnDrop(tokio::spawn(async move {
        let Some(effect) = effect else {
            let outcome = used_tools
                .time(&call.name, gateway.call(&caller, &call))
                .await;
            timed_out.note(&call.name, &outcome);
            return outcome;
        };
        let outcome = used_tools
            .time(
                &call.name,
                gateway.call_noting_start(&caller, &call, || effect.started()),
            )
            .await;
        timed_out.note(&call.name, &outcome);
        effect.ended(&outcome);
        outcome
    })))
}

/// A typed request that runs. Dropping it keeps it for the request list, once, however the
/// turn ends: also when the connection is lost and the turn is dropped in the middle, as
/// its words are saved then and a tool may have run.
struct TypedRequest<'a> {
    conversations: &'a Conversations,
    device: &'a DeviceId,
    notes: Arc<TurnNotes>,
    asked_ms: u64,
    /// `Interrupted` until the turn has ended by itself.
    last_step: TimelineStep,
}

impl Drop for TypedRequest<'_> {
    /// It has fewer steps than a spoken one: no speech, and no voice.
    fn drop(&mut self) {
        let mut timeline = RequestTimeline::new();
        timeline.push(TimelineStep::AssistantAsked, self.asked_ms);
        if let Some(first_text_ms) = self.notes.first_text_ms() {
            timeline.push(TimelineStep::AssistantFirstText, first_text_ms);
        }
        let now = self.conversations.clock.monotonic_ms();
        timeline.push(self.last_step, now);
        let kept = self.conversations.timelines.record_typed(
            self.device,
            &timeline,
            &self.notes.details(),
        );
        if let Err(error) = kept {
            tracing::warn!(%error, "a typed request was not kept for the request list");
        }
    }
}

/// What the model is told of a call with an effect that had not started when the person
/// spoke over the answer.
pub(super) fn not_started_after_cut() -> ToolOutcome {
    ToolOutcome::Failed {
        reason: "not done: the person spoke before it started".to_string(),
    }
}

/// The outcome of a call that has been started.
async fn finished(state: CallState) -> ToolOutcome {
    match state {
        CallState::Started(mut task) => {
            (&mut task.0)
                .await
                .unwrap_or_else(|error| ToolOutcome::Failed {
                    reason: format!("the tool did not finish: {error}"),
                })
        }
        CallState::Finished(outcome) => outcome,
        CallState::Held => ToolOutcome::Failed {
            reason: "the tool was not started".to_string(),
        },
    }
}

impl Conversations {
    /// Run the turn. A failure is logged and the device is told with a fixed sentence.
    pub(super) async fn run_turn(
        &self,
        from: &TurnOrigin,
        assistant_id: &AssistantId,
        words: &PersonsWords,
        sink: Arc<dyn ReplySink>,
    ) {
        let _typed = self.typed_turn(&from.actor.device);
        let mut out = Output::new(sink).with_assistant(assistant_id);
        // Words the server made, such as for the summary of an email, are no request
        // of a person.
        let mut typed = words.shown_text.is_some().then(|| {
            let notes = TurnNotes::new(self.clock.clone(), from.actor.person.clone());
            out.note_for_request_list(notes.clone());
            TypedRequest {
                conversations: self,
                device: &from.actor.device,
                notes,
                asked_ms: self.clock.monotonic_ms(),
                last_step: TimelineStep::Interrupted,
            }
        });
        let tag_section = self.offer_tags(from, assistant_id, &mut out);
        // Set once the typed entry is saved, so a failed turn can be saved whole.
        let mut conversation = None;
        // A panic must not leave the device thinking or speaking: it ends in idle.
        let outcome = AssertUnwindSafe(self.converse(
            from,
            assistant_id,
            words,
            &tag_section,
            &mut out,
            &mut conversation,
        ))
        .catch_unwind()
        .await;
        self.end_turn(from, out, conversation, outcome, "a typed turn");
        if let Some(typed) = &mut typed {
            typed.last_step = TimelineStep::Finished;
        }
    }

    /// The assistant's figure decides the tags on offer. The tags are cut out of
    /// the text and sent as `character.tag` when the message is complete.
    /// Returns what the instructions say of them.
    fn offer_tags(
        &self,
        from: &TurnOrigin,
        assistant_id: &AssistantId,
        out: &mut Output,
    ) -> String {
        let Ok(Some(assistant)) = self.assistants.get(assistant_id) else {
            return String::new();
        };
        let mut offer = crate::bootstrap::voice_session::tag_offer_for(
            assistant.figure.as_ref(),
            &from.capabilities,
            from.capabilities.speaker,
        );
        if !from.capabilities.microphone {
            offer = offer.without_listen();
        }
        let section = offer.prompt_section();
        out.with_tags(offer, crate::tags::log_context(&assistant));
        section
    }

    /// A turn that follows a press runs. In the device's open voice conversation it is
    /// part of that one and ends with it. Otherwise it counts as typed.
    fn turn_beside_voice(
        &self,
        from: &TurnOrigin,
        conversation: &str,
    ) -> Option<TypedTurnGuard<'_>> {
        let device = &from.actor.device;
        (!self.is_open_by_voice(device, conversation)).then(|| self.typed_turn(device))
    }

    /// Run the turn that follows a saved card answer, in the card's conversation.
    pub(super) async fn run_answer_turn(
        &self,
        from: &TurnOrigin,
        saved: SavedAnswer,
        sink: Arc<dyn ReplySink>,
    ) {
        let _typed = self.turn_beside_voice(from, &saved.conversation);
        self.now_shown(&from.actor.device, &saved.conversation);
        let mut out = Output::new(sink).with_assistant(&saved.assistant);
        out.is_read_aloud = saved.is_read_aloud;
        let tag_section = self.offer_tags(from, &saved.assistant, &mut out);
        // The device numbers lines per conversation: going back to another one
        // than the latest, its lines must not join those it shows.
        if !saved.was_latest {
            out.closed();
            if from.actor.person.is_some() {
                out.entered(&saved.conversation, &saved.assistant);
            }
        }
        let outcome =
            AssertUnwindSafe(self.converse_after_answer(from, &saved, &tag_section, &mut out))
                .catch_unwind()
                .await;
        self.end_turn(
            from,
            out,
            Some(saved.conversation),
            outcome,
            "a card answer turn",
        );
    }

    async fn converse_after_answer(
        &self,
        from: &TurnOrigin,
        saved: &SavedAnswer,
        tag_section: &str,
        out: &mut Output,
    ) -> Result<(), PortError> {
        let Some(assistant) = self.assistants.get(&saved.assistant)? else {
            return Err(PortError::not_found("the assistant does not exist"));
        };
        if let Some(hook) = self.reminder_hook.get() {
            hook.person_spoke(&saved.conversation);
        }
        // The saved answer counts as a line, though the device shows none.
        out.assistant_on_line(self.store.lines_used(&saved.conversation)? + 1);
        out.state(DeviceState::Thinking);
        let system = self.system_prompt(&assistant, from, tag_section);
        let mut messages = vec![chat(ChatRole::System, &system)];
        messages.extend(self.store.messages_for_model(&saved.conversation)?);
        // The saved answer, the last entry, is what this turn adds.
        let fresh = (messages.len() - 1, saved.earlier_saved_until);
        self.run_steps(
            from,
            &assistant,
            &saved.conversation,
            messages,
            fresh,
            false,
            out,
        )
        .await
    }

    /// Run the turn that follows a settled approval, in the conversation it was asked in.
    pub(super) async fn run_approval_turn(
        &self,
        from: &TurnOrigin,
        settled: &SettledApproval,
        conversation: &str,
        sink: Arc<dyn ReplySink>,
    ) {
        let _typed = self.turn_beside_voice(from, conversation);
        self.shown_if_nothing_else(&from.actor.device, conversation);
        let mut out = Output::new(sink);
        if let Ok(Some((assistant, _))) = self.store.speaker(conversation) {
            out = out.with_assistant(&assistant);
        }
        let tag_section = self.offer_tags(from, &settled.request.asked_by_assistant, &mut out);
        let mut saved_in = None;
        let outcome = AssertUnwindSafe(self.converse_after_approval(
            from,
            settled,
            conversation,
            &tag_section,
            &mut out,
            &mut saved_in,
        ))
        .catch_unwind()
        .await;
        self.end_turn(from, out, saved_in, outcome, "an approval turn");
    }

    /// The end of every turn: a failure is shown and saved, and the device goes idle.
    /// A spoken turn (`skip_final_answer`) is given the reminder sentence back,
    /// neither saved nor sent: the caller speaks it after the answer and saves it
    /// after what was heard.
    pub(super) fn end_turn(
        &self,
        from: &TurnOrigin,
        mut out: Output,
        conversation: Option<String>,
        outcome: std::thread::Result<Result<(), PortError>>,
        what: &str,
    ) -> Option<&'static str> {
        let mut spoken_reminder = None;
        if let Some(conversation) = &conversation {
            self.save_unsaved_effects(from, conversation, &out);
        }
        let apology = match &outcome {
            Ok(Err(error)) if error.kind == PortErrorKind::TimedOut => TOOK_TOO_LONG_SENTENCE,
            _ => FAILED_SENTENCE,
        };
        let failed = match outcome {
            Ok(Ok(())) => false,
            Ok(Err(error)) => {
                // Never the message: a provider can repeat in it what was sent
                // to it, and with that what a person entered.
                tracing::warn!(
                    kind = ?error.kind,
                    status = http_status(&error.message),
                    "{what} failed"
                );
                true
            }
            Err(_) => {
                tracing::warn!("{what} panicked");
                true
            }
        };
        if !failed {
            self.tell_tools_used(from, &out);
        }
        if failed {
            let shown = out.fail(apology);
            self.tell_tools_used(from, &out);
            if let Some(conversation) = &conversation {
                self.save_said(from, conversation, &shown);
                // An approval stored before the failure still waits: count from here.
                if out.asked_approval
                    && let Some(hook) = self.reminder_hook.get()
                {
                    let _ = hook.turn_ended(conversation, from.actor.person.as_ref(), true);
                }
            }
        } else if let (Some(conversation), Some(hook)) = (&conversation, self.reminder_hook.get())
            && let Some(sentence) =
                hook.turn_ended(conversation, from.actor.person.as_ref(), out.asked_approval)
        {
            if out.skip_final_answer {
                spoken_reminder = Some(sentence);
            } else if let Some(line) =
                self.save_reminder(conversation, &from.actor.device, sentence)
            {
                // Its own new line, right after the answer.
                out.reminder_text(line, sentence);
            }
        }
        // A spoken `[[end]]` ends the conversation: the next request starts a new one.
        if !failed
            && out.conversation_ended()
            && let Some(conversation) = &conversation
        {
            match self.store.end(conversation) {
                // The next line is numbered from 1 again: the device is told. Not when it
                // shows another conversation by now, which would close in its place.
                Ok(()) if self.is_shown(&from.actor.device, conversation) => out.closed(),
                Ok(()) => {}
                Err(error) => tracing::warn!("the conversation was not ended: {error}"),
            }
        }
        out.state(DeviceState::Idle);
        spoken_reminder
    }

    /// A turn that failed or was cut in the middle of a step leaves calls with an effect that
    /// the history does not have. They are saved with how each of them ended, so the next
    /// request does not do them again.
    fn save_unsaved_effects(&self, from: &TurnOrigin, conversation: &str, out: &Output) {
        let unsaved = out.effects.take_unsaved();
        if unsaved.is_empty() {
            return;
        }
        let mut entries = vec![NewEntry {
            tool_calls: unsaved.iter().map(|(call, _)| call.clone()).collect(),
            ..entry(from, ChatRole::Assistant, String::new())
        }];
        let mut outside: Vec<(usize, Option<String>)> = Vec::new();
        for (call, outcome) in unsaved {
            let mut result = outcome.for_model().to_string();
            if let ToolOutcome::Done(value) = &outcome {
                out.used_tools.note(&call.name);
                if self.gateway.result_comes_from_outside(&call.name) {
                    let email_id = value["email_id"].as_str().map(str::to_string);
                    outside.push((entries.len(), email_id));
                    result = without_tag_brackets(&result);
                }
            }
            entries.push(NewEntry {
                tool_call_id: Some(call.id),
                ..entry(from, ChatRole::Tool, result)
            });
        }
        let marks = self.entry_marks.get().map(|marks| marks.as_ref());
        if let Err(error) = self
            .store
            .append_marked(conversation, entries, marks, &outside)
        {
            tracing::warn!("what a cut turn did was not saved: {error}");
        }
        out.events_changed();
    }

    /// Name the tools under the answer's line, for who may be told. An answer
    /// without words has no line, and a spoken one is told by its caller, once
    /// it was heard.
    fn tell_tools_used(&self, from: &TurnOrigin, out: &Output) {
        if out.skip_final_answer || !out.has_said() {
            return;
        }
        if let Some(used) = out.used_tools.message(out.assistant())
            && self.may_be_told_tools(&from.actor)
        {
            out.tools_used(&used);
        }
    }

    /// Save a fixed sentence as the assistant's entry of the turn, so the next
    /// request alternates between the person and the assistant.
    pub(super) fn save_said(&self, from: &TurnOrigin, conversation: &str, sentence: &str) {
        let saved = self.store.append(
            conversation,
            entry(from, ChatRole::Assistant, sentence.to_string()),
        );
        if let Err(error) = saved {
            tracing::warn!("the answer of a failed turn was not saved: {error}");
        }
    }

    /// The turn that starts with a person's words. `saved_in` is set to the
    /// conversation once their entry is saved.
    /// `tag_section` is the reply-tag offer added to the instructions of a spoken
    /// turn (decision 1430); the typed turn passes an empty one.
    pub(super) async fn converse(
        &self,
        from: &TurnOrigin,
        assistant_id: &AssistantId,
        words: &PersonsWords,
        tag_section: &str,
        out: &mut Output,
        saved_in: &mut Option<String>,
    ) -> Result<(), PortError> {
        let device = &from.actor.device;
        let shown = self.shown_conversation(device);
        // Words that chose their conversation are told where they went before anything
        // else can fail, or that they are not taken: the device waits for one of the two.
        let chosen = match &words.conversation {
            None => None,
            Some(chosen) => match self.enter_chosen(&from.actor, assistant_id, chosen) {
                Ok(conversation) => {
                    // The lines of two conversations must not join.
                    if shown.as_ref() != Some(&conversation) {
                        out.closed();
                    }
                    out.entered(&conversation, assistant_id);
                    Some(conversation)
                }
                Err(error) => {
                    tracing::warn!("words did not go into the conversation they chose: {error}");
                    out.denied(&error.to_string());
                    return Ok(());
                }
            },
        };
        let Some(assistant) = self.assistants.get(assistant_id)? else {
            open_lines(out, 1, words);
            return Err(PortError::not_found("the assistant does not exist"));
        };
        if let Some(refused) = refusal(&from.actor, &assistant) {
            open_lines(out, 1, words);
            match refused {
                Refusal::NotOnDevice => {
                    return Err(PortError::refused("the assistant is not on this device"));
                }
                Refusal::Guest => out.refuse(GUESTS_REFUSED_SENTENCE),
                Refusal::NotShared => out.refuse(NOT_SHARED_SENTENCE),
            }
            return Ok(());
        }

        // The conversation to continue, and the line numbers that follow from it.
        let speaker = (assistant.id.clone(), from.actor.person.clone());
        // Only a spoken turn leaves its last answer to the caller.
        let is_spoken = out.skip_final_answer;
        let conversation = match chosen {
            Some(conversation) => conversation,
            None => {
                let conversation = self.store.continue_at_device(
                    &assistant.id,
                    from.actor.person.as_ref(),
                    self.open_voice_conversation(device, &speaker).as_deref(),
                    shown.as_deref(),
                )?;
                // The device shows another one with this assistant: it is told where
                // the words went. The lines of the two must not join.
                let is_told = match &shown {
                    Some(shown) if *shown != conversation && speaker.1.is_some() => {
                        self.store.speaker(shown)?.as_ref() == Some(&speaker)
                    }
                    _ => false,
                };
                if is_told && !is_spoken {
                    out.closed();
                    out.entered(&conversation, &assistant.id);
                }
                conversation
            }
        };
        self.note_turn(device, speaker, &conversation, is_spoken);
        if let Some(hook) = self.reminder_hook.get() {
            hook.person_spoke(&conversation);
        }
        let line = self.store.lines_used(&conversation)? + 1;
        open_lines(out, line, words);
        out.state(DeviceState::Thinking);

        let remembered = self.store.messages_for_model(&conversation)?;
        let earlier_saved_until = self.store.last_entry_at(&conversation)?;
        let shown = words.shown_text.as_deref().unwrap_or_default();
        let mut entries = vec![NewEntry {
            shown_text: (shown != words.told_text).then(|| shown.to_string()),
            was_typed: !is_spoken,
            ..entry(from, ChatRole::User, words.told_text.clone())
        }];
        // The calls and results that follow the person's words.
        let mut reading = Vec::new();
        // An email they pointed at is saved and marked as `email_read` would.
        let mut outside: Vec<(usize, Option<String>)> = Vec::new();
        if let Some(email) = &words.opened_email {
            let call = ToolCall {
                id: format!("opened-{}", new_id()),
                name: "email_read".to_string(),
                args: json!({ "email_id": email.email_id }),
            };
            // What the model reads out of it is then no tag of its own.
            let result = without_tag_brackets(&email.read_result.to_string());
            reading.push(ChatMessage {
                tool_calls: vec![call.clone()],
                ..chat(ChatRole::Assistant, "")
            });
            reading.push(ChatMessage {
                tool_call_id: Some(call.id.clone()),
                ..chat(ChatRole::Tool, &result)
            });
            entries.push(NewEntry {
                tool_calls: vec![call.clone()],
                ..entry(from, ChatRole::Assistant, String::new())
            });
            // The result is the third entry.
            outside.push((entries.len(), Some(email.email_id.clone())));
            entries.push(NewEntry {
                tool_call_id: Some(call.id),
                ..entry(from, ChatRole::Tool, result)
            });
        }
        let numbers = self.store.append_marked(
            &conversation,
            entries,
            self.entry_marks.get().map(|marks| marks.as_ref()),
            &outside,
        )?;
        // A summary of an email has no words of the person.
        if words.shown_text.is_some()
            && let Some(number) = numbers.first()
        {
            out.words_saved(&conversation, *number);
        }
        *saved_in = Some(conversation.clone());

        let system = self.system_prompt(&assistant, from, tag_section);
        let mut messages = vec![chat(ChatRole::System, &system)];
        messages.extend(remembered);
        let fresh = (messages.len(), earlier_saved_until);
        messages.push(chat(ChatRole::User, &words.told_text));
        messages.extend(reading);
        // The server's own words, never saved as the person's.
        if let Some(note) = words
            .opened_email
            .as_ref()
            .and_then(|email| email.server_note)
        {
            messages.push(chat(ChatRole::System, note));
        }
        let read_outside = !outside.is_empty();
        self.run_steps(
            from,
            &assistant,
            &conversation,
            messages,
            fresh,
            read_outside,
            out,
        )
        .await
    }

    /// The turn after a settled approval: the model is told how it ended, the
    /// waiting tool runs when it was approved, and the assistant answers.
    async fn converse_after_approval(
        &self,
        from: &TurnOrigin,
        settled: &SettledApproval,
        conversation: &str,
        tag_section: &str,
        out: &mut Output,
        saved_in: &mut Option<String>,
    ) -> Result<(), PortError> {
        let Some(assistant) = self.assistants.get(&settled.request.asked_by_assistant)? else {
            return Err(PortError::not_found("the assistant does not exist"));
        };
        // There is no typed line: the assistant's words go on the next free line.
        out.assistant_on_line(self.store.lines_used(conversation)? + 1);
        out.state(DeviceState::Thinking);
        *saved_in = Some(conversation.to_string());

        let remembered = self.store.messages_for_model(conversation)?;
        let earlier_saved_until = self.store.last_entry_at(conversation)?;
        let system = self.system_prompt(&assistant, from, tag_section);
        let mut messages = vec![chat(ChatRole::System, &system)];
        messages.extend(remembered);
        let fresh_from = messages.len();
        // The note is not kept in the conversation: only this turn tells the model.
        messages.push(chat(ChatRole::System, &settlement_note(settled)));

        // Whether the approved call brought in text from outside the house.
        let mut read_outside = false;
        if settled.settlement.runs_tool()
            && let Some(waiting) = &settled.request.waiting_tool_call
        {
            let call = ToolCall {
                id: format!("{}-approved", waiting.call_id),
                name: waiting.tool_name.clone(),
                args: waiting.arguments.clone(),
            };
            let mut caller = caller_for(from, &assistant);
            caller.turn_read_outside = self.conversation_is_marked(conversation)?;
            let outcome = self.gateway.call_approved(&caller, &call).await;
            out.timed_out.note(&call.name, &outcome);
            let mut outside: Vec<(usize, Option<String>)> = Vec::new();
            if matches!(outcome, ToolOutcome::Done(_)) {
                out.used_tools.note(&call.name);
            }
            if let ToolOutcome::Done(value) = &outcome
                && self.gateway.result_comes_from_outside(&call.name)
            {
                read_outside = true;
                // Place 1: the result, after the call.
                outside.push((1, value["email_id"].as_str().map(str::to_string)));
            }
            let mut result = outcome.for_model().to_string();
            if read_outside {
                result = without_tag_brackets(&result);
            }
            messages.push(ChatMessage {
                role: ChatRole::Assistant,
                text: String::new(),
                tool_calls: vec![call.clone()],
                tool_call_id: None,
            });
            messages.push(ChatMessage {
                role: ChatRole::Tool,
                text: result.clone(),
                tool_calls: Vec::new(),
                tool_call_id: Some(call.id.clone()),
            });
            self.store.append_marked(
                conversation,
                vec![
                    NewEntry {
                        tool_calls: vec![call.clone()],
                        ..entry(from, ChatRole::Assistant, String::new())
                    },
                    NewEntry {
                        tool_call_id: Some(call.id),
                        ..entry(from, ChatRole::Tool, result)
                    },
                ],
                self.entry_marks.get().map(|marks| marks.as_ref()),
                &outside,
            )?;
            // The tool may have stored events, such as a new list item.
            out.events_changed();
        }
        let fresh = (fresh_from, earlier_saved_until);
        self.run_steps(
            from,
            &assistant,
            conversation,
            messages,
            fresh,
            read_outside,
            out,
        )
        .await
    }

    /// The instructions of a turn, with the tags on offer when there are any.
    fn system_prompt(&self, assistant: &Assistant, from: &TurnOrigin, tag_section: &str) -> String {
        let household_way = self.household_way_of_talking.get().and_then(|read| read());
        let mut system = instructions(assistant, household_way.as_deref(), &from.capabilities);
        if let Some(find) = self.who_talks.get() {
            system.push_str("\n\n");
            system.push_str(&find(from).section());
        }
        if !tag_section.is_empty() {
            system.push_str("\n\n");
            system.push_str(tag_section);
        }
        system
    }

    /// Whether an entry of the conversation is marked: it holds text from
    /// outside the house.
    pub(super) fn conversation_is_marked(&self, conversation: &str) -> Result<bool, PortError> {
        Ok(match self.entry_marks.get() {
            Some(marks) => marks.any_marked(conversation, &self.store.entry_numbers(conversation)?),
            None => false,
        })
    }

    /// The model loop that typed turns and approval turns share. `messages` holds
    /// the system prompt, what is remembered and, from `fresh_from` on, what this
    /// turn adds, and when the newest entry before this turn was saved.
    /// `read_outside` is set when the turn already read outside text. A vendor's
    /// tool runs its own loop instead.
    #[allow(clippy::too_many_arguments)]
    async fn run_steps(
        &self,
        from: &TurnOrigin,
        assistant: &Assistant,
        conversation: &str,
        mut messages: Vec<ChatMessage>,
        (fresh_from, earlier_saved_until): (usize, Option<i64>),
        read_outside: bool,
        out: &mut Output,
    ) -> Result<(), PortError> {
        // Right before what this turn adds: all before it is the same in the next
        // turn, so the provider can keep it ready, and the person's words stay the
        // last message, as many models need. The note is never saved.
        if let Some(calendar) = self.calendar.get() {
            let elsewhere = self
                .device_elsewhere
                .get()
                .and_then(|find| find(&from.actor.device));
            // Only a spoken turn leaves its last answer to the caller.
            let spoken = out.skip_final_answer || out.is_read_aloud;
            let note = turn_note(
                calendar.as_ref(),
                elsewhere.as_ref(),
                self.clock.now(),
                spoken,
            );
            messages.insert(fresh_from, chat(ChatRole::System, &note));
        }
        // What the person ticked on a card and did not send comes just before, as their
        // own words do: a card can hold text from outside. It is not saved either.
        let on_cards = self
            .unsent_on_cards
            .get()
            .and_then(|find| find(conversation, &from.actor));
        if let Some(on_cards) = &on_cards {
            messages.insert(fresh_from, chat(ChatRole::User, &on_cards.told_text));
        }
        let mut caller = caller_for(from, assistant);
        // A turn starts marked when an entry it loads is marked.
        caller.turn_read_outside = read_outside
            || on_cards.is_some_and(|on_cards| on_cards.from_outside)
            || self.conversation_is_marked(conversation)?;
        let tools = self.gateway.tools_for(&caller).await;
        // Tells the watcher that the turn is over, also when it is cancelled.
        // Registered before a vendor's turn too: `screen.show` finds its
        // conversation through it.
        let watched = self.tool_input_watcher.get().map(|watcher| {
            let turn_id = new_id();
            watcher.turn_started(WatchedTurn {
                turn_id: turn_id.clone(),
                device: from.actor.device.clone(),
                assistant: assistant.id.clone(),
                person: from.actor.person.clone(),
                conversation_id: conversation.to_string(),
                read_outside: caller.turn_read_outside,
                request_id: out.request_id.clone(),
                is_read_aloud: out.is_read_aloud,
            });
            Watched {
                watcher: watcher.clone(),
                turn_id,
            }
        });
        if let Some(vendor) = self.vendor_turns.get()
            && vendor.handles(&assistant.provider_name)
        {
            self.vendor_used_tools.follow(conversation, &out.used_tools);
            return self
                .run_vendor_turn(
                    vendor.as_ref(),
                    from,
                    assistant,
                    conversation,
                    &messages,
                    fresh_from,
                    earlier_saved_until,
                    caller,
                    tools,
                    out,
                )
                .await;
        }
        let provider = self
            .providers
            .get(&assistant.provider_name)
            .ok_or_else(|| {
                PortError::unavailable(format!(
                    "no AI provider is set up for {}",
                    assistant.provider_name
                ))
            })?;
        // Set once a call asked for an approval: the next request has no tools, so
        // the assistant says that it asked, and the turn ends (decision 970).
        let mut tools_off = false;

        for step in 1..=STEP_LIMIT {
            // The last request gets no tools, so the model must answer in words.
            let last = step == STEP_LIMIT || tools_off;
            out.begin_step();
            if let Some(watched) = &watched {
                watched.watcher.step_started(&watched.turn_id);
            }
            let mut stream = provider
                .stream(AiRequest {
                    model: assistant.model_name.clone(),
                    messages: messages.clone(),
                    tools: if last { Vec::new() } else { tools.clone() },
                })
                .await?;
            let mut reply = String::new();
            let mut running: Vec<RunningCall> = Vec::new();
            let mut stop = None;
            while let Some(event) = stream.next().await {
                match event {
                    AiEvent::Text(piece) => {
                        reply.push_str(&piece);
                        out.piece(piece);
                    }
                    // A tool starts as soon as its call arrives. While the turn is
                    // unmarked, a call that could cause a harm waits for the reads
                    // of its batch: one of them may mark the turn.
                    AiEvent::ToolCall(call) if !last => {
                        let state =
                            if !caller.turn_read_outside && self.gateway.mark_matters(&call.name) {
                                CallState::Held
                            } else {
                                start_call(
                                    &self.gateway,
                                    &caller,
                                    &call,
                                    &out.effects,
                                    &out.timed_out,
                                    &out.used_tools,
                                )
                            };
                        running.push(RunningCall { call, state });
                    }
                    AiEvent::ToolCall(_) => {}
                    AiEvent::ToolCallPiece {
                        call_index,
                        tool_name,
                        arguments_piece,
                    } => {
                        if let Some(watched) = watched.as_ref().filter(|_| !last) {
                            watched.watcher.piece(
                                &watched.turn_id,
                                call_index,
                                &tool_name,
                                &arguments_piece,
                            );
                        }
                    }
                    AiEvent::Done { stop: reason } => {
                        stop = Some(reason);
                        break;
                    }
                }
            }
            match stop {
                None => {
                    wait_for(running, out).await;
                    return Err(PortError::other("the model stream ended without a Done"));
                }
                Some(StopReason::TimedOut) => {
                    wait_for(running, out).await;
                    return Err(PortError::timed_out("the model did not answer in time"));
                }
                Some(StopReason::Error(message)) => {
                    wait_for(running, out).await;
                    return Err(PortError::other(format!("the model failed: {message}")));
                }
                Some(_) => {}
            }

            // Held calls start once the reads of the batch are known: a read
            // that came back marks the turn for them.
            if running
                .iter()
                .any(|running_call| matches!(running_call.state, CallState::Held))
            {
                for running_call in running.iter_mut() {
                    if matches!(running_call.state, CallState::Started(_)) {
                        let state = std::mem::replace(&mut running_call.state, CallState::Held);
                        let outcome = finished(state).await;
                        if matches!(outcome, ToolOutcome::Done(_))
                            && self
                                .gateway
                                .result_comes_from_outside(&running_call.call.name)
                        {
                            caller.turn_read_outside = true;
                        }
                        running_call.state = CallState::Finished(outcome);
                    }
                }
                // A held call that reads from outside runs beside the other held
                // calls, so they start as if it had already brought text in.
                let held_reads = running
                    .iter()
                    .filter(|running_call| {
                        matches!(running_call.state, CallState::Held)
                            && self
                                .gateway
                                .result_comes_from_outside(&running_call.call.name)
                    })
                    .count();
                for running_call in running.iter_mut() {
                    if matches!(running_call.state, CallState::Held) {
                        let reads = self
                            .gateway
                            .result_comes_from_outside(&running_call.call.name);
                        let mut held_caller = caller.clone();
                        held_caller.turn_read_outside |= held_reads > usize::from(reads);
                        if held_caller.turn_read_outside
                            && let Some(watched) = &watched
                        {
                            watched.watcher.turn_read_outside(&watched.turn_id);
                        }
                        running_call.state = start_call(
                            &self.gateway,
                            &held_caller,
                            &running_call.call,
                            &out.effects,
                            &out.timed_out,
                            &out.used_tools,
                        );
                    }
                }
            }

            if running.is_empty() {
                // A turn that ends without any words has failed.
                if !out.has_answered() {
                    return Err(PortError::other("the model ended without any words"));
                }
                if !reply.is_empty() && !out.skip_final_answer {
                    self.store
                        .append(conversation, entry(from, ChatRole::Assistant, reply))?;
                }
                out.finish();
                return Ok(());
            }

            // Every call gets exactly one result.
            let calls: Vec<ToolCall> = running.iter().map(|r| r.call.clone()).collect();
            messages.push(ChatMessage {
                role: ChatRole::Assistant,
                text: reply.clone(),
                tool_calls: calls.clone(),
                tool_call_id: None,
            });
            // Saved together once every result is in, so a failure in between
            // never leaves calls without results.
            // Counted as saved only once it is: a cancelled turn must not trim
            // heard text by words that never reached the history.
            let reply_with_calls = reply.clone();
            let mut entries = vec![NewEntry {
                tool_calls: calls,
                ..entry(from, ChatRole::Assistant, reply)
            }];
            // The tool entries that hold text from outside the house: their
            // place in `entries`, and the email read when the result says.
            let mut outside: Vec<(usize, Option<String>)> = Vec::new();
            for running_call in running {
                let outcome = finished(running_call.state).await;
                if matches!(outcome, ToolOutcome::Done(_)) {
                    out.used_tools.note(&running_call.call.name);
                }
                if matches!(
                    outcome,
                    ToolOutcome::Failed { .. }
                        | ToolOutcome::Refused { .. }
                        | ToolOutcome::TimedOut { .. }
                ) && let Some(watched) = &watched
                {
                    watched
                        .watcher
                        .call_failed(&watched.turn_id, &running_call.call.name);
                }
                let mut result = match &outcome {
                    ToolOutcome::NeedsApproval {
                        kind,
                        touches_admin_matters,
                        arguments,
                    } => {
                        // The approval shows, and runs, the checked arguments.
                        let call = ToolCall {
                            args: arguments.clone(),
                            ..running_call.call.clone()
                        };
                        let asked = self
                            .ask_approval(
                                from,
                                assistant,
                                conversation,
                                &call,
                                *kind,
                                *touches_admin_matters,
                            )
                            .await;
                        match asked {
                            Ok(told) => {
                                tools_off = true;
                                out.asked_approval = true;
                                told
                            }
                            Err(reason) => json!({ "error": reason }),
                        }
                    }
                    other => other.for_model(),
                }
                .to_string();
                if let ToolOutcome::Done(value) = &outcome
                    && self
                        .gateway
                        .result_comes_from_outside(&running_call.call.name)
                {
                    let email_id = value["email_id"].as_str().map(str::to_string);
                    outside.push((entries.len(), email_id));
                    // What the model reads out of it is then no tag of its own.
                    result = without_tag_brackets(&result);
                }
                messages.push(ChatMessage {
                    role: ChatRole::Tool,
                    text: result.clone(),
                    tool_calls: Vec::new(),
                    tool_call_id: Some(running_call.call.id.clone()),
                });
                entries.push(NewEntry {
                    tool_call_id: Some(running_call.call.id),
                    ..entry(from, ChatRole::Tool, result)
                });
            }
            // The marks are written with the entries, in one transaction.
            self.store.append_marked(
                conversation,
                entries,
                self.entry_marks.get().map(|marks| marks.as_ref()),
                &outside,
            )?;
            out.effects.saved();
            // From the next step on, the turn is marked.
            if !outside.is_empty() {
                caller.turn_read_outside = true;
                if let Some(watched) = &watched {
                    watched.watcher.turn_read_outside(&watched.turn_id);
                }
            }
            out.saved_with_calls.push_str(&reply_with_calls);
            // A tool may have stored events, such as a new list item.
            out.events_changed();
        }
        // Not reached: the last request has no tools, so it ends the turn above.
        out.finish();
        Ok(())
    }

    /// Ask for the approval a call needs. Gives what the model is told; the error is the
    /// reason, for the model too.
    async fn ask_approval(
        &self,
        from: &TurnOrigin,
        assistant: &Assistant,
        conversation: &str,
        call: &ToolCall,
        kind: ApprovalKind,
        touches_admin_matters: bool,
    ) -> Result<serde_json::Value, String> {
        let Some(asker) = self.approval_asker.get() else {
            return Err("approvals are not available".to_string());
        };
        let Some(person) = from.actor.person.clone() else {
            return Err("a guest cannot ask for an approval".to_string());
        };
        let mut prompt_text = format!("{} asks to use {}", assistant.name, call.name);
        let caller = caller_for(from, assistant);
        let mut tool_description = None;
        if let Some(read_back) = self.gateway.approval_read_back(&caller, call) {
            prompt_text = format!("{prompt_text}:\n{read_back}");
        } else {
            // No read-back: the item shows the tool's description and one row
            // per value. The text has the same values as plain lines, never JSON.
            let rows = approval_rows(&call.args);
            if !rows.is_empty() {
                prompt_text = format!("{prompt_text}:\n{}", plain_lines(&rows));
            }
            tool_description = Some(self.gateway.description(&call.name).unwrap_or_default());
        }
        let request = ApprovalRequest {
            kind,
            touches_admin_matters,
            form: ApprovalForm::Approval,
            for_person: person,
            asked_by_assistant: assistant.id.clone(),
            origin: ApprovalOrigin::Conversation {
                conversation_id: conversation.to_string(),
                device: from.actor.device.clone(),
            },
            prompt_text,
            answer_needed_by: None,
            waiting_tool_call: Some(WaitingToolCall {
                call_id: call.id.clone(),
                tool_name: call.name.clone(),
                arguments: call.args.clone(),
                tool_description,
                asking_assistant_name: assistant.name.clone(),
            }),
        };
        let could_not_ask =
            |error: PortError| format!("the approval could not be asked: {}", error.message);
        let on_own_device = asker
            .answered_on_own_device(&request)
            .map_err(could_not_ask)?;
        asker.ask(request).await.map_err(could_not_ask)?;
        Ok(if on_own_device {
            json!({
                "approval": "asked",
                "answer_it_on": "the person's own phone or computer, not on this device",
            })
        } else {
            json!({ "approval": "asked" })
        })
    }
}

/// The watcher of one turn's tool calls. Dropping it ends the turn for it.
struct Watched {
    watcher: Arc<dyn ToolInputWatcher>,
    turn_id: String,
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.watcher.turn_ended(&self.turn_id);
    }
}

/// The HTTP status a provider's error opens with. Only the number is read, and
/// only there, so nothing the provider wrote gets through.
fn http_status(message: &str) -> Option<u16> {
    ["OpenRouter answered ", "Ollama answered "]
        .iter()
        .find_map(|opening| message.strip_prefix(opening))?
        .get(..3)?
        .parse()
        .ok()
}

/// Why an assistant does not answer who speaks.
pub(super) enum Refusal {
    NotOnDevice,
    Guest,
    NotShared,
}

/// Whether the assistant answers this person on this device.
pub(super) fn refusal(actor: &Actor, assistant: &Assistant) -> Option<Refusal> {
    if !assistant.devices.contains(&actor.device) {
        return Some(Refusal::NotOnDevice);
    }
    // A guest is served only by a household assistant that serves guests. A
    // person's own assistant never serves guests, whoever the owner is
    // (decision 1023).
    if actor.person.is_none() && (!assistant.serves_guests || assistant.owner.is_some()) {
        return Some(Refusal::Guest);
    }
    // A person's own assistant answers only its person, unless it is shared.
    if let (Some(owner), Some(person)) = (&assistant.owner, &actor.person)
        && owner != person
        && !assistant.shared_with_household
    {
        return Some(Refusal::NotShared);
    }
    None
}

/// Show the person's line, when there is one, and put the answer on the line
/// after it. The line counts also when nothing shows it.
fn open_lines(out: &mut Output, line: u32, words: &PersonsWords) {
    match &words.shown_text {
        Some(text) => out.typed_line(line, text),
        None => out.assistant_on_line(line + 1),
    }
}

/// Who calls the tools of this turn.
fn caller_for(from: &TurnOrigin, assistant: &Assistant) -> Caller {
    Caller {
        actor: from.actor.clone(),
        assistant: assistant.id.clone(),
        assistant_modules: assistant.modules.clone(),
        guest_assistant: assistant.serves_guests,
        capabilities: from.capabilities.clone(),
        speaker_is_known: from.speaker_is_known,
        turn_read_outside: false,
    }
}

/// Let the started tool calls end, so none is left running in the background.
/// When any ran, devices are told that stored events may have changed. Those that did
/// their work are named, though the answer fails.
async fn wait_for(running: Vec<RunningCall>, out: &Output) {
    let any = running
        .iter()
        .any(|call| matches!(call.state, CallState::Started(_)));
    for RunningCall { call, state } in running {
        if !matches!(state, CallState::Held)
            && matches!(finished(state).await, ToolOutcome::Done(_))
        {
            out.used_tools.note(&call.name);
        }
    }
    if any {
        out.events_changed();
    }
}
