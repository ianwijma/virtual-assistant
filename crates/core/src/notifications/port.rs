//! The interface tools use to send a notification.

use heem_protocol::ids::AssistantId;
use heem_protocol::notifications::{ListRef, NotificationId, NotificationKind, TimerRingRef};

use crate::ports::permission::Actor;
use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// Who a notification is sent to. Either is a name or an id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendTarget {
    /// A person.
    Person(String),
    /// A device.
    Device(String),
}

/// A request to send a notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendRequest {
    /// Who gets it.
    pub target: SendTarget,
    /// The title.
    pub title: String,
    /// The text.
    pub body: String,
    /// Whether it is spoken aloud.
    pub announcement: bool,
    /// The kind of notification, such as a timer or a reminder.
    pub kind: NotificationKind,
    /// The timer occurrence it rings for, when it is a ring.
    pub timer_ring: Option<TimerRingRef>,
    /// The list it opens, when a list is sent to a device.
    pub list_ref: Option<ListRef>,
    /// The assistant that sends it, whose voice speaks an announcement.
    pub sent_by_assistant: Option<AssistantId>,
}

/// Sends notifications for tools. The server fills it in.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait NotificationSender: SendOutsideWasm + SyncOutsideWasm {
    /// Send a notification. Returns its id.
    async fn send(&self, actor: &Actor, request: SendRequest) -> Result<NotificationId, PortError>;
}
