//! Notifications: what the server sends to devices, and what devices do with them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{DeviceId, ListId, PersonId, TimerId, Timestamp};

/// A notification's id. An opaque string made by the server.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct NotificationId(pub String);

/// One delivery, change or removal of a notification to one device. An opaque
/// string made by the server; sending the same one again keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct DeliveryId(pub String);

/// Whose a notification is.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum NotificationOwner {
    /// One person's.
    Person {
        /// The person.
        person: PersonId,
    },
    /// The household's.
    Household,
}

/// What a notification is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    /// A plain notification.
    Notification,
    /// A reminder.
    Reminder,
    /// A request for approval.
    Approval,
    /// A question for the person.
    Question,
    /// A timer that went off.
    Timer,
    /// A change that was refused.
    RefusedChange,
    /// A report about a voice match.
    VoiceMatchReport,
    /// A notice that a new version of the server is ready to install.
    UpdateNotice,
}

/// The part of the list a notification sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    /// Waits for the person.
    NeedsAttention,
    /// Is being handled.
    BeingWorkedOn,
    /// Is done.
    Settled,
}

/// How a notification reaches a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Arrival {
    /// It only appears in the list.
    Silent,
    /// It appears and makes a sound.
    Sound,
    /// It appears without a sound, and the server speaks it over the voice path. The device
    /// does nothing of its own to be heard. One that ends up not spoken comes again, as a
    /// new delivery with a sound.
    Spoken,
}

/// Where a forwarded notification came from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ForwardOrigin {
    /// The device that forwarded it.
    pub device: DeviceId,
    /// The application that showed it on that device.
    pub application: String,
    /// The source device's own key for the notification.
    pub source_key: String,
    /// The application takes a reply to it. A reply is offered, never required.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub can_reply: bool,
    /// A reply that did not reach the application. The notification is open again,
    /// and takes no other reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub undelivered_reply: Option<String>,
}

/// The timer, alarm or reminder occurrence a ring notification is for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerRingRef {
    /// The timer that rang.
    pub timer_id: TimerId,
    /// The occurrence it rang for: the time the timer was due.
    pub due_at: Timestamp,
}

/// What a value of an approval's row is: the call's own text, or a word that
/// stands for a value without text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalValueKind {
    /// Text from the call, exactly as the tool receives it. Invisible and
    /// direction-changing characters in it are made visible where it is shown.
    Text,
    /// A word for a missing, empty or yes/no value: "Not given", "Empty",
    /// "Only spaces", "None", "Yes" or "No". Drawn unlike a text value, so a
    /// text that reads "Empty" is never taken for an empty one.
    Placeholder,
}

/// One value in a row of an approval's view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApprovalViewValue {
    /// Whether it is the call's text or a placeholder word.
    pub value_kind: ApprovalValueKind,
    /// The text, or the placeholder word.
    pub value_text: String,
}

/// One value of a tool call that waits for an approval: the argument's name
/// and its values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApprovalViewRow {
    /// The argument's name, made readable, such as "To" or "Items 2 · Name".
    /// When two names would read the same, both show their exact names.
    pub label: String,
    /// Whether the label is the exact name, case kept, shown as written.
    pub label_is_exact_name: bool,
    /// The values: one, or one per item of a list of plain values.
    pub values: Vec<ApprovalViewValue>,
}

/// What an approval shows for a tool that has no read-back of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApprovalView {
    /// The name of the assistant that asks, for the head line "Juno asks".
    pub assistant_name: String,
    /// The tool's technical name, such as `notifications.send`.
    pub tool_name: String,
    /// What the tool does, shown as the heading.
    pub tool_description: String,
    /// One row per value of the call, in the order the model gave them.
    pub rows: Vec<ApprovalViewRow>,
}

/// The list a notification opens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListRef {
    /// The list.
    pub list_id: ListId,
}

/// One notification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Notification {
    /// The id of the notification.
    pub notification_id: NotificationId,
    /// Whose it is.
    pub owner: NotificationOwner,
    /// What it is.
    pub kind: NotificationKind,
    /// Where it comes from, for example `email`, `assistant` or the forwarding application.
    pub source_name: String,
    /// The title.
    pub title: String,
    /// The text.
    pub body: String,
    /// When it arrived.
    pub arrived_at: Timestamp,
    /// The part of the list it sits in.
    pub section: Section,
    /// Whether it must be answered before it can be acknowledged.
    pub needs_answer: bool,
    /// The people who have seen it.
    pub seen_by: Vec<PersonId>,
    /// Hidden until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub snoozed_until: Option<Timestamp>,
    /// The answer, once given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub answer_text: Option<String>,
    /// Where it was forwarded from, if it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub forwarded_from: Option<ForwardOrigin>,
    /// Whether an action for the source device waits until that device is back.
    pub waiting_for_source: bool,
    /// The timer occurrence it rings for, when it is a ring. The timer card
    /// acts on the matching notification with `notifications.acted`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub timer_ring: Option<TimerRingRef>,
    /// The notification of a new email whose email holds a login code. The code
    /// itself is asked with `email.login_code.get`. Never set on the copy a
    /// household device gets, nor for a household mailbox.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub has_login_code: bool,
    /// The view of the call an approval waits for, when its tool has no
    /// read-back of its own. Without it the title says what is asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub approval_view: Option<ApprovalView>,
    /// The list it opens, when a list was sent to the device. Opening the
    /// notification opens the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub list_ref: Option<ListRef>,
    /// The feedback report it is about. Only an admin's device gets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub feedback_report_key: Option<String>,
    /// A reply to the email it is about may have gone out: the mail server stopped
    /// answering while it took it. Cleared once a reply went out for sure.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub reply_may_have_gone_out: bool,
}

/// What a person does with a notification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum NotificationAction {
    /// Open it. This marks it seen.
    Open,
    /// Open it on the device it came from.
    OpenOnSource,
    /// Acknowledge it.
    Acknowledge,
    /// Reply to it.
    Reply {
        /// The reply.
        text: String,
    },
    /// Approve the request of an approval item.
    Approve,
    /// Refuse the request of an approval item.
    Refuse,
    /// Accept the update a notice offers.
    Accept,
    /// Skip the version a notice offers: it is not announced again.
    SkipVersion,
    /// Hide it for a while.
    Snooze {
        /// Until when. Without it: until tomorrow morning.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        until: Option<Timestamp>,
    },
    /// Delete it.
    Delete,
    /// Move it to another section.
    Move {
        /// The section to move it to.
        section: Section,
    },
}

/// What the server asks a source device to do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum SourceRequest {
    /// Reply on the source.
    Reply {
        /// The reply.
        text: String,
    },
    /// Open the notification on the source.
    Open,
}

/// Server to device: a new notification.
///
/// The device answers with [`NotificationsReceived`] once it has taken it in.
/// Until then the server sends it again each time the device connects, with
/// the same `delivery_id`, so a device alerts once per `delivery_id`. A new
/// ring of the same notification, such as the end of a snooze, is a new
/// delivery with a new `delivery_id`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationDelivered {
    /// The notification.
    pub notification: Notification,
    /// This delivery to this device. Kept when it is sent again.
    pub delivery_id: DeliveryId,
    /// How it reaches this device.
    pub arrival: Arrival,
    /// When set, title and body are empty: a household device may only say who it is for.
    pub owner_only: bool,
}

impl Message for NotificationDelivered {
    const TYPE: &'static str = "notifications.delivered";
}

/// Device to server: the device has taken these deliveries, changes and
/// removals in (kept, shown, updated or removed). The server counts each as
/// done only then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationsReceived {
    /// The deliveries, changes and removals taken in.
    pub delivery_ids: Vec<DeliveryId>,
}

impl Message for NotificationsReceived {
    const TYPE: &'static str = "notifications.received";
}

/// Server to device: the server saved these receipts and never sends these
/// messages again. A device remembers a delivery it showed until this comes,
/// so a delivery sent again never alerts twice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationsConfirmed {
    /// The deliveries, changes and removals whose receipt is saved.
    pub delivery_ids: Vec<DeliveryId>,
}

impl Message for NotificationsConfirmed {
    const TYPE: &'static str = "notifications.confirmed";
}

/// Server to device: a notification changed. A change never alerts.
///
/// The device answers with [`NotificationsReceived`] once it has taken it in.
/// Until then the server sends it again, with the latest state and the same
/// `delivery_id`, each time the device connects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationChanged {
    /// The notification as it is now.
    pub notification: Notification,
    /// This change to this device. Kept when it is sent again.
    pub delivery_id: DeliveryId,
}

impl Message for NotificationChanged {
    const TYPE: &'static str = "notifications.changed";
}

/// Server to device: a notification was deleted.
///
/// The device answers with [`NotificationsReceived`] once it has removed it,
/// also when it never had it. Until then the server sends it again, with the
/// same `delivery_id`, each time the device connects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationRemoved {
    /// The notification that is gone.
    pub notification_id: NotificationId,
    /// This removal to this device. Kept when it is sent again.
    pub delivery_id: DeliveryId,
}

impl Message for NotificationRemoved {
    const TYPE: &'static str = "notifications.removed";
}

/// Device to server: a notification that the device showed, for other devices to show.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationForwarded {
    /// The application that showed it.
    pub application: String,
    /// The device's own key for it.
    pub source_key: String,
    /// The title.
    pub title: String,
    /// The text.
    pub body: String,
    /// Whether it must be answered.
    pub needs_answer: bool,
    /// Whether the application takes a reply to it. It does not make the reply required.
    pub can_reply: bool,
}

impl Message for NotificationForwarded {
    const TYPE: &'static str = "notifications.forwarded";
}

/// Source device to server: its notification service started. It knows nothing of what an
/// earlier run forwarded, so nothing can be done on those any more.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationSourceStarted {
    /// What every `source_key` of this run begins with.
    pub key_prefix: String,
}

impl Message for NotificationSourceStarted {
    const TYPE: &'static str = "notifications.source_started";
}

/// Source device to server: the application has a forwarded notification no more, so
/// nothing can be done on it: it closed it, replaced it, or was told to open it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationSourceClosed {
    /// The device's own key for it.
    pub source_key: String,
    /// The application put another one in its place, which is forwarded on its own.
    pub was_replaced: bool,
}

impl Message for NotificationSourceClosed {
    const TYPE: &'static str = "notifications.source_closed";
}

/// How a request to the source of a notification ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SourceActionOutcome {
    /// The application was told: it has the reply, or was asked to open.
    CarriedOut,
    /// It failed: the application has the notification no more, or another in its place.
    NotificationGone,
    /// It failed: the application did not offer this.
    NotOffered,
    /// It failed: the application has quit.
    ApplicationGone,
    /// It failed: the application could not be told.
    NotHandedOver,
}

/// Source device to server: a request asked with `notifications.source_action` ended, and
/// how. The device keeps it until the server answers with `notifications.confirmed` and
/// the same delivery id, and sends it again until then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SourceActionEnded {
    /// The request.
    pub delivery_id: DeliveryId,
    /// How it ended.
    pub outcome: SourceActionOutcome,
}

impl Message for SourceActionEnded {
    const TYPE: &'static str = "notifications.source_action_ended";
}

/// Device to server: the person did something with a notification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationActed {
    /// The notification.
    pub notification_id: NotificationId,
    /// What was done.
    pub action: NotificationAction,
    /// When, if it may have waited for a connection. Absent: just now. An
    /// acknowledgment from before the last snooze changes nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub acted_at: Option<Timestamp>,
}

impl Message for NotificationActed {
    const TYPE: &'static str = "notifications.acted";
}

/// Core to page: an answer to an approval did not go out, as there was no
/// connection. It is not kept to be sent later. It answers that
/// `notifications.acted`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NotificationAnswerNotSent {}

impl Message for NotificationAnswerNotSent {
    const TYPE: &'static str = "notifications.answer_not_sent";
}

/// Server to source device: do this on the notification's source. The device answers with
/// `notifications.source_action_ended`, whether it worked or not. Until then it comes
/// again, and the device never does the same request twice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SourceActionRequested {
    /// This request. Kept when it is sent again.
    pub delivery_id: DeliveryId,
    /// The notification.
    pub notification_id: NotificationId,
    /// The application that showed it.
    pub application: String,
    /// The device's own key for it.
    pub source_key: String,
    /// What to do.
    pub request: SourceRequest,
}

impl Message for SourceActionRequested {
    const TYPE: &'static str = "notifications.source_action";
}
