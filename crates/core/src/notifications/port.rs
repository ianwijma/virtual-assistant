//! The interface tools use to send a notification.

use heem_protocol::notifications::{NotificationId, NotificationKind, TimerRing};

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
    /// The timer and due time, when it is the ring of a timer.
    pub timer_ring: Option<TimerRing>,
    /// An id the caller made and wrote down before sending. The sender makes one when
    /// this is empty.
    pub notification_id: Option<NotificationId>,
}

/// Sends notifications for tools. The server fills it in.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait NotificationSender: SendOutsideWasm + SyncOutsideWasm {
    /// Send a notification. Returns its id.
    async fn send(&self, actor: &Actor, request: SendRequest) -> Result<NotificationId, PortError>;

    /// Settle a notification as an acknowledge does, whoever it is for: it leaves the
    /// inbox's open part and no device gets it as a new one any more. One that is gone or
    /// settled is left alone. A sender that keeps no notifications does nothing.
    async fn settle(&self, _notification_id: &NotificationId) -> Result<(), PortError> {
        Ok(())
    }

    /// Whether a notification with this id exists. A sender that keeps no notifications
    /// says yes, so nobody sends again what it cannot find.
    fn has_notification(&self, _notification_id: &NotificationId) -> bool {
        true
    }
}
