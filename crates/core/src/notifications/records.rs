//! What the hub keeps, as plain records, so a server can store it and restore it.
//!
//! Not stored: the connected devices (after a restart nobody is connected),
//! the rules, the quiet hours and the morning times (they come from settings).

use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{
    Arrival, DeliveryId, Notification, NotificationId, SourceActionRequested,
};

/// Everything the hub keeps that must survive a restart.
#[derive(Clone, Debug, PartialEq)]
pub struct HubRecords {
    /// Every notification, with who it reached.
    pub notifications: Vec<NotificationRecord>,
    /// Deliveries that wait for quiet hours or a snooze to end.
    pub held: Vec<DeliveryRecord>,
    /// Deliveries, changes and removals that were sent and that their device
    /// has not confirmed yet, the first sent first. They are sent again when
    /// the device connects.
    pub unconfirmed: Vec<UnconfirmedRecord>,
    /// Requests that were sent to a source device and that it has not
    /// confirmed yet, the first sent first. They are sent again too.
    pub source_requests: Vec<SourceRequestRecord>,
    /// What waits for devices that are offline, in the order it was queued.
    pub queued: Vec<QueuedRecord>,
    /// The latest time the hub was told.
    pub latest_now: Timestamp,
}

/// One notification and who it reached.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationRecord {
    /// The notification.
    pub notification: Notification,
    /// The devices a delivery was really sent to.
    pub delivered_to: Vec<DeviceId>,
    /// The people a rule handed it to.
    pub reached_people: Vec<PersonId>,
    /// Who replied and when. Empty until a reply was acted on.
    pub answer: Option<AnswerRecord>,
    /// When it was settled. None while it is not.
    pub settled_at: Option<Timestamp>,
    /// The assistant that sent it, whose voice speaks it. None when no assistant did.
    pub sent_by_assistant: Option<AssistantId>,
    /// Its text may hold a login code: a household device never gets it.
    pub may_hold_code: bool,
}

/// Who replied to a notification, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct AnswerRecord {
    /// The person who replied. None when no person acted, for example on a
    /// household device.
    pub answered_by: Option<PersonId>,
    /// When the reply was acted on.
    pub answered_at: Timestamp,
}

/// A notification that is to reach a device, once it may.
#[derive(Clone, Debug, PartialEq)]
pub struct DeliveryRecord {
    /// The notification.
    pub notification_id: NotificationId,
    /// The device.
    pub device: DeviceId,
    /// How it is to arrive.
    pub arrival: Arrival,
    /// The delivery, once it was sent: sent again, it keeps this. None for
    /// one never sent, which is every held one.
    pub delivery_id: Option<DeliveryId>,
}

/// A message that was sent to a device and that the device has not confirmed.
#[derive(Clone, Debug, PartialEq)]
pub struct UnconfirmedRecord {
    /// The notification.
    pub notification_id: NotificationId,
    /// The device.
    pub device: DeviceId,
    /// The id the device confirms it by. Sent again, the message keeps it.
    pub delivery_id: DeliveryId,
    /// What was sent.
    pub message: UnconfirmedMessage,
    /// How often it was sent again on a live connection without a receipt.
    /// After a few tries it no longer takes one of its device's places.
    pub live_tries: u32,
}

/// What was sent and waits for a confirmation. Sent again, it is built from
/// the notification as it is then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnconfirmedMessage {
    /// A new notification, which may alert.
    Delivered {
        /// How it arrives.
        arrival: Arrival,
    },
    /// A notification changed. A change never alerts.
    Changed,
    /// A notification was deleted.
    Removed,
}

/// A request that was sent to a source device and that it has not confirmed.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceRequestRecord {
    /// The source device.
    pub device: DeviceId,
    /// The request, as it was sent.
    pub action: SourceActionRequested,
}

/// One message that waits for an offline device.
#[derive(Clone, Debug, PartialEq)]
pub struct QueuedRecord {
    /// The device that is offline.
    pub device: DeviceId,
    /// What waits.
    pub message: QueuedMessage,
}

/// What waits for an offline device. Built into a message when it connects.
#[derive(Clone, Debug, PartialEq)]
pub enum QueuedMessage {
    /// A new notification.
    Delivered {
        /// The notification.
        notification_id: NotificationId,
        /// How it is to arrive.
        arrival: Arrival,
    },
    /// A notification changed.
    Changed {
        /// The notification.
        notification_id: NotificationId,
    },
    /// A notification was deleted.
    Removed {
        /// The notification.
        notification_id: NotificationId,
    },
    /// A request to the notification's source device.
    SourceAction(SourceActionRequested),
}
