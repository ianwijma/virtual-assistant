//! A person's own conversations: the list of them, the lines of one, and which one typed
//! words go into. Only a person's own device gets them. A guest and a household device
//! see none.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{AssistantId, ConversationId, Timestamp};
use crate::voice::Speaker;

/// Device to server: list the person's conversations, newest first. The reply is a
/// `conversations.page`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConversationsList {
    /// Only what comes after this one: the last of the page before. Absent for the first
    /// page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub after: Option<ConversationPlace>,
}

impl Message for ConversationsList {
    const TYPE: &'static str = "conversations.list";
}

/// Where a conversation stands in the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConversationPlace {
    /// When something was last said in it.
    pub last_active_at: Timestamp,
    /// The conversation.
    pub conversation_id: ConversationId,
}

/// One conversation in the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConversationSummary {
    /// The conversation.
    pub conversation_id: ConversationId,
    /// The assistant it is with.
    pub assistant: AssistantId,
    /// The first words of the person, cut when they are long. Absent when they said none,
    /// as in a summary of an email.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub first_words: Option<String>,
    /// When something was last said in it.
    pub last_active_at: Timestamp,
    /// Words may go into it. False: it can only be read, as its assistant was removed, or
    /// does not answer this person on this device any more.
    pub can_go_on: bool,
}

/// Server to device: a page of the person's conversations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConversationsPage {
    /// Newest first.
    pub conversations: Vec<ConversationSummary>,
    /// There are older ones.
    pub has_more: bool,
}

impl Message for ConversationsPage {
    const TYPE: &'static str = "conversations.page";
}

/// Device to server: read the lines of one of the person's conversations. The reply is a
/// `conversations.lines`, or `permission.denied` for one that is not theirs or not there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConversationRead {
    /// The conversation.
    pub conversation_id: ConversationId,
    /// Only the lines before this one. Absent for the newest lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before_line: Option<u32>,
}

impl Message for ConversationRead {
    const TYPE: &'static str = "conversations.read";
}

/// One kept line, as the person saw it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConversationLine {
    /// Its number, as in `voice.text`. A number is left out where no line was shown. An
    /// answer that was cut off has the number of the line after it.
    pub line: u32,
    /// Who it is from.
    pub from: Speaker,
    /// The words.
    pub line_text: String,
    /// When it was said.
    pub said_at: Timestamp,
}

/// Server to device: a page of the lines of a conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConversationLines {
    /// The conversation.
    pub conversation_id: ConversationId,
    /// The assistant it is with.
    pub assistant: AssistantId,
    /// Oldest first.
    pub lines: Vec<ConversationLine>,
    /// There are earlier lines.
    pub has_more: bool,
}

impl Message for ConversationLines {
    const TYPE: &'static str = "conversations.lines";
}

/// The conversation that typed words go into.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "choice", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum ChosenConversation {
    /// They start a new one.
    New,
    /// They go on in this one of the person's own, however old it is.
    Kept {
        /// The conversation.
        conversation_id: ConversationId,
    },
}

/// Server to device: the person's words went into this conversation. It comes before their
/// `voice.text`, when they chose it, and when the device showed another one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConversationEntered {
    /// The conversation.
    pub conversation_id: ConversationId,
    /// The assistant it is with.
    pub assistant: AssistantId,
}

impl Message for ConversationEntered {
    const TYPE: &'static str = "conversations.entered";
}
