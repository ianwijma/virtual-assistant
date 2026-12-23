//! A person's answer on a card: whether it holds, and what the model reads.

use heem_protocol::a2ui::{CardAnswer, CardAnswerOutcome};
use heem_protocol::ids::{CardId, PersonId};
use serde_json::json;

use super::open_cards::OpenCard;

/// The largest answer the server takes.
const ANSWER_LIMIT: usize = 32 * 1024;

/// How the text of a card's answer starts, which also finds it in the history.
pub(super) fn answer_opening(card_id: &CardId) -> String {
    format!("On the card {} the person chose ", card_id.0)
}

/// The text for the model, stored as the person's words, so the values are in
/// the history and can be corrected in words later. What the person entered is
/// inside JSON strings, so no value can start a line of its own and read as
/// anything but a value. The error is what to tell the device. Whether the card
/// was answered already is for `OpenCardStore::note_answered` to decide.
pub fn answer_text(
    answer: &CardAnswer,
    person: Option<&PersonId>,
    open_card: Option<&OpenCard>,
) -> Result<String, CardAnswerOutcome> {
    let card = open_card
        .filter(|card| card.card_id == answer.card_id)
        .filter(|card| card.person.as_ref() == person && card.assistant == answer.assistant)
        .ok_or(CardAnswerOutcome::CardUnknown)?;
    if !card.action_names.contains(&answer.action_name) {
        return Err(CardAnswerOutcome::UnknownAction);
    }
    let entered = json!({
        "action_values": answer.action_values,
        "entered_values": answer.entered_values,
    })
    .to_string();
    if entered.len() + answer.action_name.len() > ANSWER_LIMIT {
        return Err(CardAnswerOutcome::TooLarge);
    }
    Ok(format!(
        "{}{}. Entered, exactly as typed: {entered}",
        answer_opening(&card.card_id),
        answer.action_name
    ))
}
