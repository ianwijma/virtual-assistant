//! Approvals and questions from an assistant: the rules, with no input or output.
//!
//! A tool that needs an approval is not run until it is given. The server
//! keeps the approvals and starts a new turn when one is settled.

pub mod kinds;
pub mod port;
pub mod reminders;
pub mod request;
pub mod view;

#[cfg(test)]
mod tests;

pub use kinds::{
    Answerer, ApprovalAnswer, ApprovalForm, ApprovalKind, Settlement, answer_fits_form,
    counts_as_no_when_conversation_stops, is_expired, may_answer, server_kind,
};
pub use port::{ApprovalItems, ApprovalTurns};
pub use reminders::{
    APPROVAL_REMINDER_SENTENCE, QUESTION_REMINDER_SENTENCE, REMIND_AFTER_SILENCE_MS,
    REMIND_EVERY_ANSWERS, ReminderOptions, ReminderTracker,
};
pub use request::{ApprovalOrigin, ApprovalRequest, SettledApproval, WaitingToolCall};
pub use view::{approval_rows, approval_view, is_hidden_character, plain_lines};
