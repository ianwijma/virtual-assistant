//! Which assistants a device has.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::AssistantId;

/// One assistant on a device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AssignedAssistant {
    /// The assistant's id.
    pub assistant: AssistantId,
    /// The name of the assistant.
    pub name: String,
    /// The phrases that wake the assistant, in order.
    pub wake_phrases: Vec<AssignedWakePhrase>,
}

/// One wake phrase of an assistant on a device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AssignedWakePhrase {
    /// The ways to spell the phrase: the phrase as the household typed it
    /// first, then its other spellings.
    pub spellings: Vec<String>,
}

/// Server to device: the assistants this device has.
///
/// Sent without a request: right after the device is granted, and after
/// `session.welcome` when the device signs in with its credential.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AssistantsAssigned {
    /// The assistants on the device: the ones assigned to it and the ones on
    /// every device.
    pub assistants: Vec<AssignedAssistant>,
}

impl Message for AssistantsAssigned {
    const TYPE: &'static str = "assistants.assigned";
}
