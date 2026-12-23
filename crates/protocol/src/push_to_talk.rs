//! Push-to-talk: the person holds a key and the server listens without the wake word.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// What happened to the push-to-talk key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PushToTalkChange {
    /// The key went down: listen without the wake word.
    Pressed,
    /// The key was let go: what was said is the request.
    Released,
    /// The microphone was closed for another reason: what was said is dropped.
    Cancelled,
}

/// Device to server: the push-to-talk key was pressed or let go. It is sent in order
/// with the microphone frames: the request is the sound between the two. It names no
/// assistant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PushToTalk {
    /// What happened to the key.
    pub change: PushToTalkChange,
}

impl Message for PushToTalk {
    const TYPE: &'static str = "voice.push_to_talk";
}
