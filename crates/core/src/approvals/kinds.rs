//! The kinds, forms, answers and settlements of an approval, and who may answer.

use heem_protocol::ids::{DeviceId, PersonId, Timestamp};

use super::request::ApprovalOrigin;

/// What an approval is about. Who may answer follows the kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalKind {
    /// A personal matter: only the person it is for.
    Personal,
    /// A household matter that is not important: anyone in the household.
    Household,
    /// An admin matter: only an admin.
    Admin,
}

/// The kind the server uses. It may only be stricter than the one stated.
///
/// It is always `Admin` when the request touches devices, people, roles or
/// server settings. The caller says whether it does.
pub fn server_kind(stated: ApprovalKind, touches_admin_matters: bool) -> ApprovalKind {
    if touches_admin_matters {
        ApprovalKind::Admin
    } else {
        stated
    }
}

/// How the person answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalForm {
    /// An approval: the answers are yes and no.
    Approval,
    /// A question: the answer is a text, typed or said.
    Question,
}

/// An answer to an approval or a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApprovalAnswer {
    /// Approve.
    Yes,
    /// Refuse.
    No,
    /// The text answer to a question.
    Text(String),
    /// Close it without an answer.
    Dismiss,
}

/// Whether an answer fits the form. Dismiss fits both.
pub fn answer_fits_form(form: ApprovalForm, answer: &ApprovalAnswer) -> bool {
    matches!(
        (form, answer),
        (_, ApprovalAnswer::Dismiss)
            | (
                ApprovalForm::Approval,
                ApprovalAnswer::Yes | ApprovalAnswer::No
            )
            | (ApprovalForm::Question, ApprovalAnswer::Text(_))
    )
}

/// How an approval ended. A settlement is final.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settlement {
    /// Approved: the waiting tool runs.
    Approved,
    /// Refused.
    Refused,
    /// A question was answered with this text.
    Answered(String),
    /// Dismissed without an answer.
    Dismissed,
    /// Nobody answered in time.
    Expired,
    /// A personal approval was ignored until the conversation stopped.
    CountedAsNo,
}

impl Settlement {
    /// Whether the waiting tool runs. Only an approval does that.
    pub fn runs_tool(&self) -> bool {
        matches!(self, Settlement::Approved)
    }

    /// The settlement an answer gives.
    pub fn from_answer(answer: ApprovalAnswer) -> Self {
        match answer {
            ApprovalAnswer::Yes => Settlement::Approved,
            ApprovalAnswer::No => Settlement::Refused,
            ApprovalAnswer::Text(text) => Settlement::Answered(text),
            ApprovalAnswer::Dismiss => Settlement::Dismissed,
        }
    }
}

/// Who answers, as far as the server knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answerer {
    /// The person, when known. No person means a guest.
    pub person: Option<PersonId>,
    /// The person has the admin role.
    pub is_admin: bool,
    /// The answer comes from a household device.
    pub on_household_device: bool,
}

/// Whether the answerer may answer an approval of this kind.
///
/// `origin` is where the approval was asked and `answering_device` is the
/// device the answer comes from.
pub fn may_answer(
    kind: ApprovalKind,
    for_person: &PersonId,
    origin: &ApprovalOrigin,
    answerer: &Answerer,
    answering_device: &DeviceId,
) -> bool {
    let Some(person) = &answerer.person else {
        return false;
    };
    match kind {
        // Reading, to confirm: see Open questions in approvals.md.
        // Only the person it is for. At a household device only the one the
        // approval was asked on, in a conversation with them.
        ApprovalKind::Personal => {
            person == for_person
                && (!answerer.on_household_device
                    || matches!(
                        origin,
                        ApprovalOrigin::Conversation { device, .. } if device == answering_device
                    ))
        }
        ApprovalKind::Household => true,
        ApprovalKind::Admin => answerer.is_admin && !answerer.on_household_device,
    }
}

/// Whether the time to answer has passed. No time never expires.
pub fn is_expired(answer_needed_by: Option<Timestamp>, now: Timestamp) -> bool {
    answer_needed_by.is_some_and(|limit| limit <= now)
}

/// Whether an ignored approval counts as No when its conversation stops.
///
/// Only a personal approval asked in a conversation does.
pub fn counts_as_no_when_conversation_stops(kind: ApprovalKind, origin: &ApprovalOrigin) -> bool {
    kind == ApprovalKind::Personal && matches!(origin, ApprovalOrigin::Conversation { .. })
}
