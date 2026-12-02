//! One step of the reference conversation.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Envelope;

/// One step of the reference conversation, as it is written down.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "step", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum Step {
    /// The device sent a message.
    Device {
        /// The message.
        envelope: Envelope,
    },
    /// The server sent a message.
    Server {
        /// The message.
        envelope: Envelope,
    },
    /// The connection dropped.
    Disconnected,
    /// The connection came back.
    Reconnected,
}
