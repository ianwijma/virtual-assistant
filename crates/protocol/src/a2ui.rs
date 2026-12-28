//! Cards an assistant composes: the server sends a device a card, the device
//! sends back what a person pressed and entered, and the server says what came
//! of it.
//!
//! What a person entered is private: the `Debug` form of an answer leaves it
//! out, so it can never reach a log.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{AssistantId, CardId};

/// Server to device: a card, checked and complete.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ComposedCard {
    /// The card's id.
    pub card_id: CardId,
    /// The assistant that composed it.
    pub assistant: AssistantId,
    /// A2UI 1.0 messages, in order. The surface id is the card id.
    #[ts(type = "Array<unknown>")]
    pub a2ui_messages: Vec<serde_json::Value>,
}

impl Message for ComposedCard {
    const TYPE: &'static str = "a2ui.card";
}

/// Server to device: new values for a card that was shown before. The card
/// moves to the end of the conversation. A new value also replaces what the
/// person entered in that place. The device answers with `a2ui.values_result`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CardValues {
    /// Names this change in its result.
    pub update_id: String,
    /// The card that changes.
    pub card_id: CardId,
    /// A2UI 1.0 `updateDataModel` messages, in order. They name only what differs.
    #[ts(type = "Array<unknown>")]
    pub a2ui_messages: Vec<serde_json::Value>,
    /// How long the server waits for the result, in milliseconds. When this has passed
    /// since the message arrived, the device leaves the card as it is.
    pub expires_after_ms: u32,
}

impl Message for CardValues {
    const TYPE: &'static str = "a2ui.values";
}

/// Device to server: whether the new values show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CardValuesResult {
    /// The change, as `a2ui.values` named it.
    pub update_id: String,
    /// False when the device no longer has the card, when the card was answered, or when
    /// the values came too late.
    pub shown: bool,
}

impl Message for CardValuesResult {
    const TYPE: &'static str = "a2ui.values_result";
}

/// Device to server: the button a person pressed, and what they entered.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CardAnswer {
    /// The card that was answered.
    pub card_id: CardId,
    /// The assistant that composed it.
    pub assistant: AssistantId,
    /// The name of the pressed button's action.
    pub action_name: String,
    /// The action's own context, as the card gave it.
    #[ts(type = "Record<string, unknown>")]
    pub action_values: serde_json::Map<String, serde_json::Value>,
    /// The card's data as the person left it, unchanged.
    #[ts(type = "Record<string, unknown>")]
    pub entered_values: serde_json::Map<String, serde_json::Value>,
}

impl std::fmt::Debug for CardAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardAnswer")
            .field("card_id", &self.card_id)
            .field("assistant", &self.assistant)
            .field("action_name", &self.action_name)
            .field("action_values", &"..")
            .field("entered_values", &"..")
            .finish()
    }
}

impl Message for CardAnswer {
    const TYPE: &'static str = "a2ui.answer";
}

/// Device to server: what stands on a card that is not sent yet, after a person changed
/// something on it. The assistant hears it with the person's next words. It has no
/// answer. A device does not send it for a card with a password field.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CardEntered {
    /// The card.
    pub card_id: CardId,
    /// The assistant that composed it.
    pub assistant: AssistantId,
    /// The card's data as it is now, unchanged.
    #[ts(type = "Record<string, unknown>")]
    pub entered_values: serde_json::Map<String, serde_json::Value>,
}

impl std::fmt::Debug for CardEntered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardEntered")
            .field("card_id", &self.card_id)
            .field("assistant", &self.assistant)
            .field("entered_values", &"..")
            .finish()
    }
}

impl Message for CardEntered {
    const TYPE: &'static str = "a2ui.entered";
}

/// Server to device: what came of the answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CardAnswerResult {
    /// The card that was answered.
    pub card_id: CardId,
    /// What came of it.
    pub outcome: CardAnswerOutcome,
}

impl Message for CardAnswerResult {
    const TYPE: &'static str = "a2ui.answer_result";
}

/// What came of a card's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CardAnswerOutcome {
    /// The assistant gets the answer.
    Accepted,
    /// The server knows no such card for this person.
    CardUnknown,
    /// The card was answered before.
    AlreadyAnswered,
    /// The card has no action of that name.
    UnknownAction,
    /// The answer is larger than the server takes.
    TooLarge,
    /// Too much is waiting to be handled. The card stays open.
    Busy,
}
