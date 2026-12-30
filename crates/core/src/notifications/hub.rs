//! The notification hub: the state machine behind every notification.
//!
//! One hub lives in the server, in memory. It never sends anything itself.
//! Each method returns the messages to send ([`Outgoing`]), only for devices
//! that are connected. The caller must send them in the order returned, and
//! must keep the hub locked until it has, so that the order devices see is the
//! order the hub decided.
//!
//! A delivery that waits (quiet hours, a snooze, a device that is offline) is
//! only a record of which notification goes to which device. The message is
//! built from the notification as it is at the moment it is sent, so a late
//! delivery never shows old state. [`NotificationHub::device_connected`]
//! returns what was waiting for a device.
//!
//! A delivery that was sent stays unconfirmed until the device says it took
//! it in ([`NotificationHub::confirm`]). The socket may close after the server
//! sent it, so each time the device connects, what it did not confirm is sent
//! again, in the order it was first sent, with the same delivery id. Each
//! delivery that is really sent gets a new delivery id; the device alerts once
//! per delivery id, so a resend stays quiet and a new ring (a snooze that
//! ends) alerts again.
//!
//! A change or a removal sent to a device is kept the same way, with its own
//! delivery id, until the device confirms it. Only the latest state of a
//! notification matters to a device: a removal replaces whatever of that
//! notification it has not confirmed, so a device that never got the
//! notification never shows it; a newer change replaces an older one. A
//! change does not replace a delivery: the delivery may still have to alert.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{
    ApprovalView, Arrival, DeliveryId, ForwardOrigin, ListRef, Notification, NotificationAction,
    NotificationChanged, NotificationDelivered, NotificationForwarded, NotificationId,
    NotificationKind, NotificationOwner, NotificationRemoved, Section, SourceActionOutcome,
    SourceActionRequested, SourceRequest, TimerRingRef,
};

use crate::timers::SNOOZE_MS;

use super::directory::Directory;
use super::records::{
    AnswerRecord, DeliveryRecord, HubRecords, NotificationRecord, QueuedMessage, QueuedRecord,
    SourceRequestRecord, UnconfirmedMessage, UnconfirmedRecord,
};
use super::routing::{RoutingRule, a_rule_names, only_for_owner, people_handed_to, route};
use super::schedule::{LocalCalendar, LocalTime, WeeklySchedule};
use super::spoken::is_worth_speaking;

/// One message for one device.
#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    /// The device to send to.
    pub device: DeviceId,
    /// What to send.
    pub message: OutgoingMessage,
}

/// What the hub sends to a device.
#[derive(Clone, Debug, PartialEq)]
pub enum OutgoingMessage {
    /// A new notification.
    Delivered(NotificationDelivered),
    /// A notification changed.
    Changed(NotificationChanged),
    /// A notification was deleted.
    Removed(NotificationRemoved),
    /// A request to the notification's source device.
    SourceAction(SourceActionRequested),
}

/// Why a person's action was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationError {
    /// There is no such notification.
    NotFound,
    /// The notification is not this person's.
    NotAllowed,
    /// The notification needs an answer, not an acknowledgement.
    NeedsAnswer,
    /// Somebody replied before: the first reply stands.
    AlreadyAnswered,
    /// The notification was not forwarded, so it has no source.
    NoSource,
    /// The action is for the approvals to settle, not the hub.
    NotForHub,
    /// The ring of a timer, an alarm or a reminder is settled: it is not snoozed.
    SettledRing,
}

impl std::fmt::Display for NotificationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            NotificationError::NotFound => "no such notification",
            NotificationError::NotAllowed => "not allowed to act on this notification",
            NotificationError::NeedsAnswer => "this notification needs an answer",
            NotificationError::AlreadyAnswered => "somebody replied to this notification before",
            NotificationError::NoSource => "this notification has no source device",
            NotificationError::NotForHub => "the approvals settle this action",
            NotificationError::SettledRing => "a settled ring is not snoozed",
        })
    }
}

impl std::error::Error for NotificationError {}

/// Whether a notification is the ring of a timer or an alarm, sent by the
/// server: not the running-timer item and not a forwarded one.
pub fn is_timer_ring(notification: &Notification) -> bool {
    notification.kind == NotificationKind::Timer
        && notification.forwarded_from.is_none()
        && notification.source_name != RUNNING_TIMER_ITEM_SOURCE
}

/// Whether a notification is the "being worked on" item of a running timer,
/// posted by the server (a forwarded one never is).
pub fn is_running_timer_item(notification: &Notification) -> bool {
    notification.kind == NotificationKind::Timer
        && notification.forwarded_from.is_none()
        && notification.source_name == RUNNING_TIMER_ITEM_SOURCE
}

/// The source name of the item of a running timer.
pub const RUNNING_TIMER_ITEM_SOURCE: &str = "timers";

/// Whether a notification is an urgent ring: the ring of a timer or an alarm,
/// or a reminder of the server. It goes before ordinary deliveries, and the
/// limit of unconfirmed messages per device does not hold it back.
fn is_urgent_ring(notification: &Notification) -> bool {
    is_timer_ring(notification)
        || (notification.kind == NotificationKind::Reminder
            && notification.forwarded_from.is_none())
}

/// A notification that is about to be posted.
#[derive(Clone, Debug)]
pub struct NewNotification {
    /// Whose it is.
    pub owner: NotificationOwner,
    /// What it is.
    pub kind: NotificationKind,
    /// Where it comes from.
    pub source_name: String,
    /// The title.
    pub title: String,
    /// The text.
    pub body: String,
    /// Whether it must be answered.
    pub needs_answer: bool,
    /// Where it was forwarded from, if it was.
    pub forwarded_from: Option<ForwardOrigin>,
    /// Replaces the arrival the rules give. Announcements use it.
    pub arrival_override: Option<Arrival>,
    /// The timer occurrence it rings for, when it is a ring.
    pub timer_ring: Option<TimerRingRef>,
    /// A new email's notification whose email holds a login code.
    pub has_login_code: bool,
    /// The view of the call an approval waits for, when its tool has no read-back.
    pub approval_view: Option<ApprovalView>,
    /// The list it opens, when a list was sent to a device.
    pub list_ref: Option<ListRef>,
    /// The feedback report it is about.
    pub feedback_report_key: Option<String>,
    /// A notification that no rule matches also reaches the own desktops of its
    /// owner, or of the admins for a household one, next to their phones and open
    /// web apps.
    pub also_to_desktops: bool,
}

#[derive(Clone)]
struct Stored {
    notification: Notification,
    delivered_to: BTreeSet<DeviceId>,
    /// People a rule handed it to. They may open it, to mark it seen.
    reached_people: BTreeSet<PersonId>,
    /// Who replied and when.
    answer: Option<AnswerRecord>,
    /// When it was settled, while it is.
    settled_at: Option<Timestamp>,
    /// When a person last snoozed it, also once it came back. In memory only:
    /// after a restart it is worked out for one that is still snoozed.
    snoozed_at: Option<Timestamp>,
    /// The assistant that sent it.
    sent_by_assistant: Option<AssistantId>,
}

impl Stored {
    fn record(&self, may_hold_code: bool) -> NotificationRecord {
        NotificationRecord {
            may_hold_code,
            notification: self.notification.clone(),
            delivered_to: self.delivered_to.iter().cloned().collect(),
            reached_people: self.reached_people.iter().cloned().collect(),
            answer: self.answer.clone(),
            settled_at: self.settled_at,
            sent_by_assistant: self.sent_by_assistant.clone(),
        }
    }
}

/// Where the directory places a device: whose it is, and whether it is the
/// household's. Neither means the directory could not say.
struct Placement {
    device: DeviceId,
    person: Option<PersonId>,
    household: bool,
    /// The admins. A household always has one: nobody means the directory could not say.
    admins: Vec<PersonId>,
}

impl Placement {
    fn unknown(&self) -> bool {
        self.person.is_none() && !self.household
    }
}

/// A notification that is to reach a device, once it may.
#[derive(Clone)]
struct Delivery {
    notification_id: NotificationId,
    device: DeviceId,
    arrival: Arrival,
    /// Set once it was sent: a resend keeps it, so the device knows it.
    delivery_id: Option<DeliveryId>,
}

impl Delivery {
    fn new(notification_id: NotificationId, device: DeviceId, arrival: Arrival) -> Self {
        Self {
            notification_id,
            device,
            arrival,
            delivery_id: None,
        }
    }

    fn from_record(record: DeliveryRecord) -> Self {
        Self {
            notification_id: record.notification_id,
            device: record.device,
            arrival: record.arrival,
            delivery_id: record.delivery_id,
        }
    }

    fn record(&self) -> DeliveryRecord {
        DeliveryRecord {
            notification_id: self.notification_id.clone(),
            device: self.device.clone(),
            arrival: self.arrival,
            delivery_id: self.delivery_id.clone(),
        }
    }
}

/// A delivery, change or removal sent to a device and not yet confirmed.
#[derive(Clone)]
struct Unconfirmed {
    sent: UnconfirmedRecord,
    /// A sent delivery that quiet hours or a snooze hold back while its device
    /// is connected: sent again once they end. Not kept across a restart: on
    /// connect every unconfirmed message is looked at again.
    waiting: bool,
    /// When it is sent again on a live connection because no receipt came
    /// (the device may have failed to store it): none when it was not sent
    /// while this server runs. How often that happened is kept in `sent`.
    retry_at: Option<Timestamp>,
}

impl Unconfirmed {
    fn new(sent: UnconfirmedRecord) -> Self {
        Self {
            sent,
            waiting: false,
            retry_at: None,
        }
    }

    /// Whether it takes one of its device's places: one sent again too often
    /// on a live connection no longer does, so it never holds others back. Nor does a
    /// change that waits.
    fn takes_a_place(&self) -> bool {
        self.sent.live_tries < TRIES_HOLDING_A_PLACE && !self.is_waiting_change()
    }

    /// Whether it is a change that waits until its device can be looked up.
    fn is_waiting_change(&self) -> bool {
        self.waiting && matches!(self.sent.message, UnconfirmedMessage::Changed)
    }

    fn is_delivery(&self) -> bool {
        matches!(self.sent.message, UnconfirmedMessage::Delivered { .. })
    }

    /// Whether it is about the same notification on the same device.
    fn same_target(&self, notification_id: &NotificationId, device: &DeviceId) -> bool {
        &self.sent.notification_id == notification_id && &self.sent.device == device
    }
}

/// A request sent to a source device that has not said how it ended.
#[derive(Clone)]
struct SentRequest {
    device: DeviceId,
    action: SourceActionRequested,
    /// When it is sent again on a live connection: none when it was not sent
    /// while this server runs.
    retry_at: Option<Timestamp>,
    /// How often it was sent again on a live connection. Not kept across a
    /// restart: it only spaces the tries.
    live_tries: u32,
}

impl SentRequest {
    fn is_reply_to(&self, id: &NotificationId) -> bool {
        is_reply_to(&self.action, id)
    }
}

/// Whether a request replies to this notification.
fn is_reply_to(action: &SourceActionRequested, id: &NotificationId) -> bool {
    &action.notification_id == id && matches!(action.request, SourceRequest::Reply { .. })
}

/// What waits for a device that is offline. Built into messages on connect.
#[derive(Clone)]
enum Queued {
    Delivered {
        notification_id: NotificationId,
        arrival: Arrival,
    },
    Changed(NotificationId),
    Removed(NotificationId),
    SourceAction(SourceActionRequested),
}

impl Queued {
    fn notification_id(&self) -> &NotificationId {
        match self {
            Queued::Delivered {
                notification_id, ..
            } => notification_id,
            Queued::Changed(id) | Queued::Removed(id) => id,
            Queued::SourceAction(action) => &action.notification_id,
        }
    }
}

/// A notification a device may speak now.
#[derive(Clone, Debug, PartialEq)]
pub struct ToSpeak {
    /// The copy the device may see.
    pub copy: Notification,
    /// The copy only holds who it is for.
    pub owner_only: bool,
    /// The device is the household's: others may be in the room.
    pub on_household_device: bool,
    /// The assistant that sent it, if one did.
    pub sent_by_assistant: Option<AssistantId>,
}

/// The state machine behind every notification.
pub struct NotificationHub {
    directory: Arc<dyn Directory>,
    next_id: Box<dyn FnMut() -> String + Send>,
    notifications: BTreeMap<NotificationId, Stored>,
    /// The notifications whose text may hold a login code.
    possible_codes: BTreeSet<NotificationId>,
    connected: BTreeSet<DeviceId>,
    queues: BTreeMap<DeviceId, Vec<Queued>>,
    /// Deliveries never sent that wait for quiet hours or a snooze to end.
    held: Vec<Delivery>,
    /// Deliveries, changes and removals sent and not yet confirmed by their
    /// device, the first sent first. Only the latest state of a notification
    /// counts: a newer message replaces the older ones it makes needless. A
    /// delivery that quiet hours or a snooze hold back stays here, in its
    /// place.
    unconfirmed: Vec<Unconfirmed>,
    /// Requests sent to a source device and not yet confirmed by it, the first
    /// sent first. None replaces another, and none is dropped with its
    /// notification: a reply goes out also when the notification is deleted.
    source_requests: Vec<SentRequest>,
    rules: Vec<RoutingRule>,
    person_quiet: BTreeMap<PersonId, WeeklySchedule>,
    device_quiet: BTreeMap<DeviceId, WeeklySchedule>,
    morning_minutes: BTreeMap<PersonId, u16>,
    latest_now: Timestamp,
}

/// What the hub held at one moment: see [`NotificationHub::state`].
pub struct HubState {
    notifications: BTreeMap<NotificationId, Stored>,
    possible_codes: BTreeSet<NotificationId>,
    queues: BTreeMap<DeviceId, Vec<Queued>>,
    held: Vec<Delivery>,
    unconfirmed: Vec<Unconfirmed>,
    source_requests: Vec<SentRequest>,
}

/// The most messages sent to one device and not yet confirmed that take a
/// place. What comes after waits in the device's queue, and is sent as the
/// device confirms: a long catch-up goes in parts. An urgent ring is not held
/// back by it. A device remembers a shown delivery until the server says its
/// receipt is saved, so no number here can make it alert twice.
const MAX_UNCONFIRMED_PER_DEVICE: usize = 128;

/// How long a message sent on a live connection waits for its receipt before
/// it is sent again: one minute, twice as long after each send, at most an
/// hour.
const RETRY_FIRST_MS: i64 = 60_000;
const RETRY_LONGEST_MS: i64 = 60 * 60_000;

/// When a message sent now, after so many tries, is sent again.
fn retry_time(now: Timestamp, live_tries: u32) -> Timestamp {
    let wait = RETRY_FIRST_MS
        .saturating_mul(1_i64 << live_tries.min(16))
        .min(RETRY_LONGEST_MS);
    Timestamp(now.0.saturating_add(wait))
}

/// How often an unconfirmed message is sent again on a live connection before
/// it no longer takes a place, after about two hours: one a device cannot
/// confirm never holds others back. It is never let go: it is still sent
/// again every hour and on every new connection. Sending it again on a new
/// connection does not count.
const TRIES_HOLDING_A_PLACE: u32 = 6;

/// The morning time of a person who has not set one: 08:00.
pub const DEFAULT_MORNING_MINUTE: u16 = 8 * 60;

impl NotificationHub {
    /// A hub with no notifications. `next_id` makes the id of each new one.
    pub fn new(directory: Arc<dyn Directory>, next_id: Box<dyn FnMut() -> String + Send>) -> Self {
        Self {
            directory,
            next_id,
            notifications: BTreeMap::new(),
            possible_codes: BTreeSet::new(),
            connected: BTreeSet::new(),
            queues: BTreeMap::new(),
            held: Vec::new(),
            unconfirmed: Vec::new(),
            source_requests: Vec::new(),
            rules: Vec::new(),
            person_quiet: BTreeMap::new(),
            device_quiet: BTreeMap::new(),
            morning_minutes: BTreeMap::new(),
            latest_now: Timestamp(0),
        }
    }

    /// A hub with the notifications of an earlier run, from [`Self::export`].
    /// Nobody is connected yet, and there are no rules or quiet hours.
    pub fn restore(
        directory: Arc<dyn Directory>,
        next_id: Box<dyn FnMut() -> String + Send>,
        records: HubRecords,
    ) -> Self {
        let mut hub = Self::new(directory, next_id);
        hub.latest_now = records.latest_now;
        for record in records.notifications {
            if record.may_hold_code {
                hub.note_may_hold_code(&record.notification.notification_id);
            }
            hub.notifications.insert(
                record.notification.notification_id.clone(),
                Stored {
                    // Right for a ring. Another one may be snoozed for longer,
                    // such as until the morning, but never later than now.
                    snoozed_at: record
                        .notification
                        .snoozed_until
                        .map(|until| Timestamp(until.0 - SNOOZE_MS).min(records.latest_now)),
                    notification: record.notification,
                    delivered_to: record.delivered_to.into_iter().collect(),
                    reached_people: record.reached_people.into_iter().collect(),
                    answer: record.answer,
                    settled_at: record.settled_at,
                    sent_by_assistant: record.sent_by_assistant,
                },
            );
        }
        hub.held = records
            .held
            .into_iter()
            .map(Delivery::from_record)
            .collect();
        hub.unconfirmed = records
            .unconfirmed
            .into_iter()
            .map(Unconfirmed::new)
            .collect();
        hub.source_requests = records
            .source_requests
            .into_iter()
            .map(|record| SentRequest {
                device: record.device,
                action: record.action,
                retry_at: None,
                live_tries: 0,
            })
            .collect();
        for record in records.queued {
            let queued = match record.message {
                QueuedMessage::Delivered {
                    notification_id,
                    arrival,
                } => Queued::Delivered {
                    notification_id,
                    arrival,
                },
                QueuedMessage::Changed { notification_id } => Queued::Changed(notification_id),
                QueuedMessage::Removed { notification_id } => Queued::Removed(notification_id),
                QueuedMessage::SourceAction(action) => Queued::SourceAction(action),
            };
            hub.queues.entry(record.device).or_default().push(queued);
        }
        hub
    }

    /// What the hub keeps that must survive a restart.
    pub fn export(&self) -> HubRecords {
        let mut queued = Vec::new();
        for (device, queue) in &self.queues {
            for entry in queue {
                let message = match entry {
                    Queued::Delivered {
                        notification_id,
                        arrival,
                    } => QueuedMessage::Delivered {
                        notification_id: notification_id.clone(),
                        arrival: *arrival,
                    },
                    Queued::Changed(id) => QueuedMessage::Changed {
                        notification_id: id.clone(),
                    },
                    Queued::Removed(id) => QueuedMessage::Removed {
                        notification_id: id.clone(),
                    },
                    Queued::SourceAction(action) => QueuedMessage::SourceAction(action.clone()),
                };
                queued.push(QueuedRecord {
                    device: device.clone(),
                    message,
                });
            }
        }
        HubRecords {
            notifications: self
                .notifications
                .iter()
                .map(|(id, stored)| stored.record(self.possible_codes.contains(id)))
                .collect(),
            held: self.held.iter().map(Delivery::record).collect(),
            unconfirmed: self
                .unconfirmed
                .iter()
                .map(|unconfirmed| unconfirmed.sent.clone())
                .collect(),
            source_requests: self
                .source_requests
                .iter()
                .map(|request| SourceRequestRecord {
                    device: request.device.clone(),
                    action: request.action.clone(),
                })
                .collect(),
            queued,
            latest_now: self.latest_now,
        }
    }

    /// Replace the routing rules.
    pub fn set_rules(&mut self, rules: Vec<RoutingRule>) {
        self.rules = rules;
    }

    /// Set the quiet hours of a person.
    pub fn set_person_quiet(&mut self, person: PersonId, schedule: WeeklySchedule) {
        self.person_quiet.insert(person, schedule);
    }

    /// Set the quiet hours of a device.
    pub fn set_device_quiet(&mut self, device: DeviceId, schedule: WeeklySchedule) {
        self.device_quiet.insert(device, schedule);
    }

    /// Set the morning time of a person, in minutes from midnight. A snooze
    /// "until tomorrow morning" ends then. The default is 08:00.
    pub fn set_person_morning(&mut self, person: PersonId, minute_of_day: u16) {
        self.morning_minutes.insert(person, minute_of_day);
    }

    /// Post a notification and deliver it to the devices the rules name.
    pub fn post(
        &mut self,
        new: NewNotification,
        now: Timestamp,
        at: LocalTime,
    ) -> (NotificationId, Vec<Outgoing>) {
        let admins = self.directory.admins();
        self.post_in(None, new, Section::NeedsAttention, now, at, &admins)
    }

    /// Post the notification of a feedback report. None, and nothing posted, when the
    /// directory cannot say who the admins are: nobody would be told of it.
    pub fn post_report(
        &mut self,
        new: NewNotification,
        now: Timestamp,
        at: LocalTime,
    ) -> Option<(NotificationId, Vec<Outgoing>)> {
        let admins = self.directory.admins();
        (!admins.is_empty())
            .then(|| self.post_in(None, new, Section::NeedsAttention, now, at, &admins))
    }

    /// Post a notification with an id the caller chose, and deliver it to the
    /// devices the rules name. When a notification with that id exists, the
    /// post was saved before and nothing happens: what it sent waits for its
    /// receipts, and is sent again from the kept records, with the same
    /// delivery id. A new delivery id would make a device alert twice.
    pub fn post_with_id(
        &mut self,
        id: NotificationId,
        new: NewNotification,
        now: Timestamp,
        at: LocalTime,
    ) -> (NotificationId, Vec<Outgoing>) {
        if self.notifications.contains_key(&id) {
            return (id, Vec::new());
        }
        let admins = self.directory.admins();
        self.post_in(Some(id), new, Section::NeedsAttention, now, at, &admins)
    }

    /// Take a notification back that was just posted and could not be saved:
    /// nothing keeps it, and the retry posts it fresh.
    pub fn withdraw(&mut self, id: &NotificationId) {
        self.notifications.remove(id);
        self.possible_codes.remove(id);
        self.held.retain(|held| &held.notification_id != id);
        self.unconfirmed
            .retain(|unconfirmed| &unconfirmed.sent.notification_id != id);
        for queue in self.queues.values_mut() {
            queue.retain(|queued| queued.notification_id() != id);
        }
    }

    /// A device took these deliveries, changes and removals in: they are not
    /// sent to it again. Only the message with that id is done: a newer ring
    /// or change of the same notification is not. A resend that waits for
    /// quiet hours to end counts too. What waited in the device's queue for
    /// room is sent now. Returns whether anything changed, so the caller saves
    /// only then, and what to send.
    pub fn confirm(
        &mut self,
        device: &DeviceId,
        ids: &[DeliveryId],
        now: Timestamp,
        at: LocalTime,
    ) -> (bool, Vec<Outgoing>) {
        let before = self.unconfirmed.len();
        self.unconfirmed.retain(|unconfirmed| {
            &unconfirmed.sent.device != device || !ids.contains(&unconfirmed.sent.delivery_id)
        });
        let mut out = Vec::new();
        if before == self.unconfirmed.len() {
            return (false, out);
        }
        self.latest_now = now;
        self.send_queue(device, now, at, &mut out);
        (true, out)
    }

    /// A device was revoked for good: nothing waits for it any more, and a
    /// later change of a notification it had no longer queues for it. A reply
    /// that waited for it is taken back as not delivered, and no other is
    /// offered on what it forwarded: the messages say so to the other devices.
    pub fn forget_device(&mut self, device: &DeviceId, now: Timestamp) -> Vec<Outgoing> {
        self.latest_now = now;
        self.connected.remove(device);
        let mut out = Vec::new();
        // It confirms nothing any more: a reply it did not confirm counts as one that
        // still waits for it, and is not delivered.
        let unanswered = self
            .source_requests
            .extract_if(.., |request| &request.device == device)
            .map(|request| Queued::SourceAction(request.action));
        self.queues
            .entry(device.clone())
            .or_default()
            .extend(unanswered);
        for id in self.forwarded_by(device, |_| true) {
            self.source_is_lost(&id, &mut out);
        }
        self.queues.remove(device);
        self.held.retain(|delivery| &delivery.device != device);
        self.unconfirmed
            .retain(|unconfirmed| &unconfirmed.sent.device != device);
        for stored in self.notifications.values_mut() {
            stored.delivered_to.remove(device);
        }
        out
    }

    /// Delete a notification whatever its section, and tell the devices it
    /// reached (or queue the removal for those offline). For a source that
    /// removes its own notification, such as an email that is no longer kept.
    pub fn remove_notification(&mut self, id: &NotificationId) -> Vec<Outgoing> {
        let mut out = Vec::new();
        self.remove(id, &mut out);
        out
    }

    /// The notifications settled at `cutoff` or before, with what is kept of them. Not one
    /// with a request to its source that has not ended: a reply that fails opens it again.
    pub fn settled_until(&self, cutoff: Timestamp) -> Vec<NotificationRecord> {
        self.notifications
            .iter()
            .filter(|(id, stored)| {
                stored.settled_at.is_some_and(|settled| settled <= cutoff) && !self.has_request(id)
            })
            .map(|(id, stored)| stored.record(self.possible_codes.contains(id)))
            .collect()
    }

    /// The text of this notification may hold a login code, so a household device never
    /// gets it. Said before the notification is posted.
    pub fn note_may_hold_code(&mut self, id: &NotificationId) {
        self.possible_codes.insert(id.clone());
    }

    /// Note which assistant sent a notification: its voice speaks it.
    pub fn note_sending_assistant(&mut self, id: &NotificationId, assistant: AssistantId) {
        if let Some(stored) = self.notifications.get_mut(id) {
            stored.sent_by_assistant = Some(assistant);
        }
    }

    /// What a device may say of a notification now, and the assistant that sent it. `None`
    /// when it needs no alert any more: it is gone, settled, snoozed, seen by its person or
    /// not for this device. Quiet hours are for the caller: see [`Self::hold_back`].
    pub fn to_speak(
        &self,
        id: &NotificationId,
        device: &DeviceId,
        now: Timestamp,
    ) -> Option<ToSpeak> {
        let stored = self.notifications.get(id)?;
        let notification = &stored.notification;
        let snoozed = notification.snoozed_until.is_some_and(|until| until > now);
        if notification.section == Section::Settled || snoozed || !is_worth_speaking(notification) {
            return None;
        }
        let (copy, owner_only) = self.copy_for(notification, device)?;
        Some(ToSpeak {
            copy,
            owner_only,
            on_household_device: self.directory.is_household_device(device),
            sent_by_assistant: stored.sent_by_assistant.clone(),
        })
    }

    /// Whether a device is connected.
    pub fn is_connected(&self, device: &DeviceId) -> bool {
        self.connected.contains(device)
    }

    /// A notification that was to be spoken on a device was not: it alerts there with a
    /// sound, as a new delivery. One that is settled or gone does not.
    pub fn alert_with_sound(
        &mut self,
        id: &NotificationId,
        device: &DeviceId,
        now: Timestamp,
        at: LocalTime,
    ) -> Vec<Outgoing> {
        self.latest_now = now;
        let mut out = Vec::new();
        let delivery = Delivery::new(id.clone(), device.clone(), Arrival::Sound);
        self.deliver(delivery, now, at, &mut out);
        out
    }

    /// Post a notification straight into `section`, and deliver it to the
    /// devices the rules name. The delivered copy already carries the section.
    pub fn post_in_section(
        &mut self,
        new: NewNotification,
        section: Section,
        now: Timestamp,
        at: LocalTime,
    ) -> (NotificationId, Vec<Outgoing>) {
        let admins = self.directory.admins();
        self.post_in(None, new, section, now, at, &admins)
    }

    /// Whether a snoozed notification is due to return at `now`.
    pub fn snooze_due(&self, now: Timestamp) -> bool {
        self.notifications.values().any(|stored| {
            stored
                .notification
                .snoozed_until
                .is_some_and(|until| until <= now)
        })
    }

    fn post_in(
        &mut self,
        chosen_id: Option<NotificationId>,
        new: NewNotification,
        section: Section,
        now: Timestamp,
        at: LocalTime,
        admins: &[PersonId],
    ) -> (NotificationId, Vec<Outgoing>) {
        self.latest_now = now;
        let arrival_override = new.arrival_override;
        let also_to_desktops = new.also_to_desktops;
        let origin_device = new
            .forwarded_from
            .as_ref()
            .map(|origin| origin.device.clone());
        let id = match chosen_id {
            Some(id) => self.create_as(id, new, now),
            None => self.create(new, now),
        };
        self.edit(&id, |n| n.section = section);
        let notification = self.notifications[&id].notification.clone();
        let handed_to = people_handed_to(&notification, &self.rules, at);
        if let Some(stored) = self.notifications.get_mut(&id) {
            stored.reached_people.extend(handed_to);
        }
        let routes = route(
            &notification,
            &self.rules,
            self.directory.as_ref(),
            at,
            also_to_desktops,
            &self.connected,
            admins,
        );
        let mut out = Vec::new();
        self.list_in_web_apps(
            &id,
            admins,
            |device| routes.iter().any(|(routed, _)| routed == device),
            &mut out,
        );
        for (device, arrival) in routes {
            // The device it came from already showed it.
            if origin_device.as_ref() == Some(&device) {
                continue;
            }
            self.deliver(
                Delivery::new(id.clone(), device, arrival_override.unwrap_or(arrival)),
                now,
                at,
                &mut out,
            );
        }
        (id, out)
    }

    /// Post a notification to one device, without looking at the rules.
    pub fn post_to_device(
        &mut self,
        new: NewNotification,
        device: DeviceId,
        arrival: Arrival,
        now: Timestamp,
        at: LocalTime,
    ) -> (NotificationId, Vec<Outgoing>) {
        self.latest_now = now;
        let id = self.create(new, now);
        let mut out = Vec::new();
        let admins = self.directory.admins();
        self.list_in_web_apps(&id, &admins, |other| other == &device, &mut out);
        self.deliver(
            Delivery::new(id.clone(), device, arrival),
            now,
            at,
            &mut out,
        );
        (id, out)
    }

    /// Put a new notification in the list of the personal web apps that get no delivery of
    /// it, without an alert: at once, or when a closed one opens. A web app keeps no other
    /// way to learn of what went to a phone only.
    fn list_in_web_apps(
        &mut self,
        id: &NotificationId,
        admins: &[PersonId],
        is_delivered_to: impl Fn(&DeviceId) -> bool,
        out: &mut Vec<Outgoing>,
    ) {
        let Some(stored) = self.notifications.get(id) else {
            return;
        };
        let web_apps: BTreeSet<DeviceId> = self
            .people_with_it(stored, admins)
            .iter()
            .flat_map(|person| self.directory.web_apps_of(person))
            .filter(|device| !is_delivered_to(device))
            .collect();
        for device in web_apps {
            self.emit_changed(id, &device, None, out);
        }
    }

    /// The people whose list holds a notification: its owner, or everyone for a household
    /// one, and those a rule handed it to. A report is for the admins only.
    fn people_with_it(&self, stored: &Stored, admins: &[PersonId]) -> BTreeSet<PersonId> {
        let mut people = stored
            .reached_people
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>();
        match &stored.notification.owner {
            NotificationOwner::Person { person } => {
                people.insert(person.clone());
            }
            NotificationOwner::Household if stored.notification.feedback_report_key.is_some() => {
                people.extend(admins.iter().cloned());
            }
            NotificationOwner::Household => people.extend(self.directory.people()),
        }
        people
    }

    /// Give a device a notification it does not have yet, silently and at
    /// once, so that it can show it: quiet hours and the rules are not looked
    /// at. It is the copy the device may see, or nothing. Nothing is kept: it
    /// does not count as delivered, and a delivery that waits still comes.
    pub fn show_on_device(&mut self, id: &NotificationId, device: &DeviceId) -> Vec<Outgoing> {
        let Some(stored) = self.notifications.get(id) else {
            return Vec::new();
        };
        if stored.delivered_to.contains(device) {
            return Vec::new();
        }
        let Some((notification, owner_only)) = self.copy_for(&stored.notification, device) else {
            return Vec::new();
        };
        let delivery_id = DeliveryId((self.next_id)());
        vec![Outgoing {
            device: device.clone(),
            message: OutgoingMessage::Delivered(NotificationDelivered {
                notification,
                delivery_id,
                arrival: Arrival::Silent,
                owner_only,
            }),
        }]
    }

    /// Post a notification a device forwarded from its own applications.
    pub fn forward(
        &mut self,
        from: &DeviceId,
        message: NotificationForwarded,
        now: Timestamp,
        at: LocalTime,
    ) -> (NotificationId, Vec<Outgoing>) {
        let owner = match self.directory.person_of_device(from) {
            Some(person) => NotificationOwner::Person { person },
            None => NotificationOwner::Household,
        };
        let new = NewNotification {
            owner,
            kind: NotificationKind::Notification,
            source_name: message.application.clone(),
            title: message.title,
            body: message.body,
            needs_answer: message.needs_answer,
            forwarded_from: Some(ForwardOrigin {
                device: from.clone(),
                application: message.application,
                source_key: message.source_key,
                can_reply: message.can_reply,
                undelivered_reply: None,
            }),
            arrival_override: None,
            timer_ring: None,
            has_login_code: false,
            approval_view: None,
            list_ref: None,
            feedback_report_key: None,
            also_to_desktops: false,
        };
        self.post(new, now, at)
    }

    /// The notifications `device` forwarded whose key `wanted` picks.
    fn forwarded_by(
        &self,
        device: &DeviceId,
        wanted: impl Fn(&str) -> bool,
    ) -> Vec<NotificationId> {
        self.notifications
            .iter()
            .filter(|(_, stored)| {
                stored
                    .notification
                    .forwarded_from
                    .as_ref()
                    .is_some_and(|origin| &origin.device == device && wanted(&origin.source_key))
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Nothing can be done on the source of this notification any more. A reply that still
    /// waited for it is taken back. One that was sent is not: it may have arrived, and the
    /// device says so when it answers the request. Returns whether anything changed.
    fn source_is_lost(&mut self, id: &NotificationId, out: &mut Vec<Outgoing>) -> bool {
        let sent = self
            .source_requests
            .iter()
            .any(|request| &request.action.notification_id == id);
        // The mark on the notification does not tell: a request to open waits too.
        let reply_waits = self.queues.values().flatten().any(
            |queued| matches!(queued, Queued::SourceAction(action) if is_reply_to(action, id)),
        );
        let Some(stored) = self.notifications.get(id) else {
            return false;
        };
        let waiting = stored.notification.waiting_for_source && !sent;
        let can_reply = stored
            .notification
            .forwarded_from
            .as_ref()
            .is_some_and(|origin| origin.can_reply);
        if reply_waits && stored.notification.answer_text.is_some() {
            self.reopen_unanswered(id);
        } else if waiting || can_reply {
            self.edit(id, |n| {
                n.waiting_for_source &= sent;
                if let Some(origin) = &mut n.forwarded_from {
                    origin.can_reply = false;
                }
            });
        } else {
            return false;
        }
        self.notify_changed(id, out);
        true
    }

    /// The application service of `from` started afresh: it knows only the keys that begin
    /// with `key_prefix`, so no reply reaches what an earlier run forwarded. `None` when
    /// nothing changed.
    pub fn source_started(
        &mut self,
        from: &DeviceId,
        key_prefix: &str,
        now: Timestamp,
    ) -> Option<Vec<Outgoing>> {
        self.latest_now = now;
        let mut out = Vec::new();
        let mut changed = false;
        for id in self.forwarded_by(from, |key| !key.starts_with(key_prefix)) {
            changed |= self.source_is_lost(&id, &mut out);
        }
        changed.then_some(out)
    }

    /// The application on `from` has the notification it forwarded with this key no more:
    /// no reply can reach it. One it replaced is done with: the new one stands for it.
    /// `None` when nothing changed.
    pub fn source_closed(
        &mut self,
        from: &DeviceId,
        source_key: &str,
        was_replaced: bool,
        now: Timestamp,
    ) -> Option<Vec<Outgoing>> {
        self.latest_now = now;
        let id = self.forwarded_by(from, |key| key == source_key).pop()?;
        let stored = self.notifications.get(&id)?;
        let could_reply = stored
            .notification
            .forwarded_from
            .as_ref()
            .is_some_and(|origin| origin.can_reply);
        let settles = was_replaced && stored.notification.section != Section::Settled;
        if !could_reply && !settles {
            return None;
        }
        self.edit(&id, |n| {
            if let Some(origin) = &mut n.forwarded_from {
                origin.can_reply = false;
            }
            if settles {
                n.section = Section::Settled;
                n.snoozed_until = None;
            }
        });
        let mut out = Vec::new();
        self.notify_changed(&id, &mut out);
        Some(out)
    }

    /// The device `from` ended a request to the source: it is not sent again. When a reply
    /// did not reach the application, the notification opens again in the same step, new
    /// for who replied, with the text of the reply kept. Nothing for a request the hub does
    /// not have, such as one that was answered before.
    pub fn source_action_ended(
        &mut self,
        from: &DeviceId,
        delivery_id: &DeliveryId,
        outcome: SourceActionOutcome,
        now: Timestamp,
    ) -> Vec<Outgoing> {
        self.latest_now = now;
        let mut out = Vec::new();
        let Some(at) = self.source_requests.iter().position(|request| {
            &request.device == from && &request.action.delivery_id == delivery_id
        }) else {
            return out;
        };
        let ended = self.source_requests.remove(at);
        let id = ended.action.notification_id.clone();
        let failed_reply = outcome != SourceActionOutcome::CarriedOut && ended.is_reply_to(&id);
        self.end_request(&id, failed_reply, &mut out);
        out
    }

    /// A request to the source of a notification is over. A reply that failed is taken
    /// back, and the notification opens again.
    fn end_request(&mut self, id: &NotificationId, failed_reply: bool, out: &mut Vec<Outgoing>) {
        let answered = self
            .notifications
            .get(id)
            .is_some_and(|stored| stored.notification.answer_text.is_some());
        if failed_reply && answered {
            self.reopen_unanswered(id);
            self.notify_changed(id, out);
        } else {
            self.set_waiting(id, false, out);
        }
    }

    /// The person of a device was removed: no request waits for it any more, and with that
    /// no words of a reply. The rest stays, as the person can be restored with the device.
    pub fn forget_source_requests(&mut self, device: &DeviceId, now: Timestamp) -> Vec<Outgoing> {
        self.latest_now = now;
        let mut ended: Vec<SourceActionRequested> = self
            .source_requests
            .extract_if(.., |request| &request.device == device)
            .map(|request| request.action)
            .collect();
        if let Some(queue) = self.queues.remove(device) {
            let mut rest = Vec::new();
            for queued in queue {
                match queued {
                    Queued::SourceAction(action) => ended.push(action),
                    other => rest.push(other),
                }
            }
            self.queues.insert(device.clone(), rest);
        }
        let mut out = Vec::new();
        for action in ended {
            let id = &action.notification_id;
            self.end_request(id, is_reply_to(&action, id), &mut out);
        }
        out
    }

    /// Whether a request to the source of this notification has not ended.
    fn has_request(&self, id: &NotificationId) -> bool {
        self.source_requests
            .iter()
            .any(|request| &request.action.notification_id == id)
            || self.queues.values().flatten().any(|queued| {
                matches!(queued, Queued::SourceAction(_)) && queued.notification_id() == id
            })
    }

    /// All that changes when a person acts, to put back with [`Self::put_back`] when it
    /// cannot be stored.
    pub fn state(&self) -> HubState {
        HubState {
            notifications: self.notifications.clone(),
            possible_codes: self.possible_codes.clone(),
            queues: self.queues.clone(),
            held: self.held.clone(),
            unconfirmed: self.unconfirmed.clone(),
            source_requests: self.source_requests.clone(),
        }
    }

    /// Undo everything since `state` was taken. For before anything was sent.
    pub fn put_back(&mut self, state: HubState) {
        self.notifications = state.notifications;
        self.possible_codes = state.possible_codes;
        self.queues = state.queues;
        self.held = state.held;
        self.unconfirmed = state.unconfirmed;
        self.source_requests = state.source_requests;
    }

    /// Take a reply back that its sender believes to be sent: the notification is new for
    /// them again.
    fn reopen_unanswered(&mut self, id: &NotificationId) {
        let replied = self
            .notifications
            .get(id)
            .and_then(|stored| stored.answer.as_ref())
            .and_then(|answer| answer.answered_by.clone());
        self.take_reply_back(id);
        self.edit(id, |n| {
            n.seen_by.retain(|who| Some(who) != replied.as_ref())
        });
    }

    /// The reply of a notification did not reach its application, and no other will: it
    /// is no answer, and its text is kept with the notification, which is open again.
    fn take_reply_back(&mut self, id: &NotificationId) {
        // It is never sent again.
        self.source_requests
            .retain(|request| !request.is_reply_to(id));
        for queue in self.queues.values_mut() {
            queue.retain(
                |queued| !matches!(queued, Queued::SourceAction(action) if is_reply_to(action, id)),
            );
        }
        self.edit(id, |n| {
            n.section = Section::NeedsAttention;
            n.waiting_for_source = false;
            let text = n.answer_text.take();
            if let Some(origin) = &mut n.forwarded_from {
                origin.can_reply = false;
                origin.undelivered_reply = text;
            }
        });
        if let Some(stored) = self.notifications.get_mut(id) {
            stored.answer = None;
        }
    }

    /// Do what a person asked with a notification.
    ///
    /// `person` is who is signed in on `device`, if anyone. A notification of
    /// the household may be acted on by anyone, a personal one only by its
    /// owner. The one exception: a person a rule handed it to may open it.
    /// `calendar` finds the end of a snooze until tomorrow morning.
    pub fn act(
        &mut self,
        device: &DeviceId,
        person: Option<&PersonId>,
        id: &NotificationId,
        action: NotificationAction,
        now: Timestamp,
        calendar: &dyn LocalCalendar,
    ) -> Result<Vec<Outgoing>, NotificationError> {
        self.latest_now = now;
        let stored = self
            .notifications
            .get(id)
            .ok_or(NotificationError::NotFound)?;
        let opens = matches!(action, NotificationAction::Open);
        let is_report = stored.notification.feedback_report_key.is_some();
        let allowed = match &stored.notification.owner {
            NotificationOwner::Household if is_report => {
                person.is_some_and(|who| self.directory.admins().contains(who))
                    || (opens && a_rule_names(&stored.notification, &self.rules, device, person))
            }
            NotificationOwner::Household => true,
            NotificationOwner::Person { person: owner } => {
                person == Some(owner)
                    || (opens && person.is_some_and(|who| stored.reached_people.contains(who)))
            }
        };
        if !allowed {
            return Err(NotificationError::NotAllowed);
        }
        let needs_answer = stored.notification.needs_answer;
        let answered = stored.notification.answer_text.is_some();
        let forwarded = stored.notification.forwarded_from.is_some();
        let can_reply = stored
            .notification
            .forwarded_from
            .as_ref()
            .is_some_and(|origin| origin.can_reply);
        let mut out = Vec::new();
        match action {
            NotificationAction::Open => self.mark_seen(id, person),
            NotificationAction::Acknowledge => {
                if needs_answer {
                    return Err(NotificationError::NeedsAnswer);
                }
                self.edit(id, |n| {
                    n.section = Section::Settled;
                    n.snoozed_until = None;
                });
                self.mark_seen(id, person);
            }
            NotificationAction::Reply { text } => {
                if answered {
                    return Err(NotificationError::AlreadyAnswered);
                }
                self.mark_seen(id, person);
                self.edit(id, |n| {
                    n.answer_text = Some(text.clone());
                    n.reply_may_have_gone_out = false;
                    n.section = Section::Settled;
                    n.snoozed_until = None;
                });
                if let Some(stored) = self.notifications.get_mut(id) {
                    stored.answer = Some(AnswerRecord {
                        answered_by: person.cloned(),
                        answered_at: now,
                    });
                }
                // The application may have closed it while the person typed.
                let reaches_source = can_reply
                    && self.send_source_action(id, SourceRequest::Reply { text }, &mut out);
                if forwarded && !reaches_source {
                    self.take_reply_back(id);
                }
            }
            NotificationAction::Approve
            | NotificationAction::Refuse
            | NotificationAction::Accept
            | NotificationAction::SkipVersion => {
                return Err(NotificationError::NotForHub);
            }
            NotificationAction::OpenOnSource => {
                if !forwarded {
                    return Err(NotificationError::NoSource);
                }
                self.mark_seen(id, person);
                self.send_source_action(id, SourceRequest::Open, &mut out);
            }
            NotificationAction::Snooze { until } => {
                // A settled ring stays settled: a late snooze would make it ring again.
                let stored = &self.notifications[id].notification;
                let ring = is_timer_ring(stored)
                    || (stored.kind == NotificationKind::Reminder
                        && stored.forwarded_from.is_none());
                if ring && stored.section == Section::Settled {
                    return Err(NotificationError::SettledRing);
                }
                let until = until.unwrap_or_else(|| {
                    let morning = person
                        .and_then(|person| self.morning_minutes.get(person))
                        .copied()
                        .unwrap_or(DEFAULT_MORNING_MINUTE);
                    calendar.next_day_at(now, morning)
                });
                self.edit(id, |n| n.snoozed_until = Some(until));
                self.note_snoozed_at(id, now);
            }
            NotificationAction::Delete => {
                self.remove(id, &mut out);
                return Ok(out);
            }
            NotificationAction::Move { section } => self.edit(id, |n| {
                n.section = section;
                n.snoozed_until = None;
            }),
        }
        self.notify_changed(id, &mut out);
        Ok(out)
    }

    /// When a person last snoozed it, also once it came back. None when nobody
    /// did, or when that is not known any more.
    pub fn snoozed_at(&self, id: &NotificationId) -> Option<Timestamp> {
        self.notifications.get(id)?.snoozed_at
    }

    /// The snooze was made at `at`: it waited for a connection since.
    pub fn note_snoozed_at(&mut self, id: &NotificationId, at: Timestamp) {
        if let Some(stored) = self.notifications.get_mut(id) {
            stored.snoozed_at = Some(at);
        }
    }

    /// Tell its devices how it stands, for one that acted on an older state.
    pub fn tell_again(&mut self, id: &NotificationId) -> Vec<Outgoing> {
        let mut out = Vec::new();
        self.notify_changed(id, &mut out);
        out
    }

    /// Let time pass: bring snoozed notifications back and release held deliveries.
    pub fn tick(&mut self, now: Timestamp, at: LocalTime) -> Vec<Outgoing> {
        self.latest_now = now;
        let mut out = Vec::new();
        let due: Vec<NotificationId> = self
            .notifications
            .iter()
            .filter(|(_, stored)| {
                stored
                    .notification
                    .snoozed_until
                    .is_some_and(|until| until <= now)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in due {
            self.edit(&id, |n| {
                n.snoozed_until = None;
                n.section = Section::NeedsAttention;
            });
            self.notify_changed(&id, &mut out);
            // A snoozed timer or alarm rings again where it rang: a change alone
            // is silent, and an alarm always rings (design: server/timers.md).
            // The silent item of a running timer is no ring.
            let rang_on: Vec<DeviceId> = self
                .notifications
                .get(&id)
                .filter(|stored| is_timer_ring(&stored.notification))
                .map(|stored| stored.delivered_to.iter().cloned().collect())
                .unwrap_or_default();
            for device in rang_on {
                let delivery = Delivery::new(id.clone(), device, Arrival::Sound);
                self.deliver(delivery, now, at, &mut out);
            }
        }
        // Sent before and held back on a connected device: sent again first,
        // in the order they were first sent, then what was never sent.
        let waiting: Vec<UnconfirmedRecord> = self
            .unconfirmed
            .iter()
            .filter(|unconfirmed| {
                unconfirmed.waiting && self.connected.contains(&unconfirmed.sent.device)
            })
            .map(|unconfirmed| unconfirmed.sent.clone())
            .collect();
        for sent in waiting {
            self.resend(sent, now, at, &mut out);
        }
        for delivery in std::mem::take(&mut self.held) {
            if self.is_only_listed_by_now(&delivery, now, at) {
                self.emit_changed(&delivery.notification_id, &delivery.device, None, &mut out);
            } else if !self.is_seen_repeat(&delivery) {
                self.deliver(delivery, now, at, &mut out);
            }
        }
        // Sent on a live connection and not confirmed in time, for example
        // because the device could not store it: sent again with its delivery
        // id, urgent rings first, each in the order first sent. It is never
        // let go: one sent too often no longer takes a place, so it never
        // holds others back.
        let mut due = Vec::new();
        for unconfirmed in &mut self.unconfirmed {
            let is_due = !unconfirmed.waiting
                && unconfirmed.retry_at.is_some_and(|retry_at| retry_at <= now)
                && self.connected.contains(&unconfirmed.sent.device);
            if is_due {
                unconfirmed.sent.live_tries = unconfirmed.sent.live_tries.saturating_add(1);
                due.push(unconfirmed.sent.clone());
            }
        }
        for sent in self.urgent_first(due) {
            self.resend(sent, now, at, &mut out);
        }
        self.look_after_source_requests(now, &mut out);
        // Room may have come free without a receipt, for example when a
        // notification was settled or a message stopped taking a place.
        let waiting: Vec<DeviceId> = self
            .queues
            .keys()
            .filter(|device| self.connected.contains(*device))
            .cloned()
            .collect();
        for device in waiting {
            self.send_queue(&device, now, at, &mut out);
        }
        out
    }

    /// A device connected. Returns what was waiting for it: first the urgent
    /// rings, then the deliveries it did not confirm, then its queue, as far
    /// as there is room among the unconfirmed. The rest of the queue is sent
    /// as the device confirms.
    ///
    /// A queued delivery that may not be sent yet (quiet hours, a snooze) goes
    /// back to being held.
    pub fn device_connected(
        &mut self,
        device: &DeviceId,
        now: Timestamp,
        at: LocalTime,
    ) -> Vec<Outgoing> {
        self.latest_now = now;
        self.connected.insert(device.clone());
        let mut out = Vec::new();
        // Sent before, perhaps lost with the old socket. Sent again as it is
        // now: a delivery of one that was settled or deleted meanwhile is
        // dropped. Each keeps its delivery id and its place, also a delivery
        // that waits for quiet hours to end.
        let resend: Vec<UnconfirmedRecord> = self
            .unconfirmed
            .iter()
            .filter(|unconfirmed| &unconfirmed.sent.device == device)
            .map(|unconfirmed| unconfirmed.sent.clone())
            .collect();
        // An urgent ring goes before older ordinary deliveries, also one that
        // waited in the queue.
        let (urgent, ordinary): (Vec<_>, Vec<_>) = resend
            .into_iter()
            .partition(|sent| self.rings(&sent.notification_id));
        for sent in urgent {
            self.resend(sent, now, at, &mut out);
        }
        self.send_urgent_queued(device, now, at, &mut out);
        for sent in ordinary {
            self.resend(sent, now, at, &mut out);
        }
        // Requests the device may never have got. It knows the ones it did.
        for request in &mut self.source_requests {
            if &request.device == device {
                request.retry_at = Some(retry_time(now, request.live_tries));
                out.push(Outgoing {
                    device: device.clone(),
                    message: OutgoingMessage::SourceAction(request.action.clone()),
                });
            }
        }
        self.send_queue(device, now, at, &mut out);
        out
    }

    /// The requests a source device has not confirmed: one that is overdue on a live
    /// connection is sent again. The person is told that a request waits when its device
    /// is away or does not answer.
    fn look_after_source_requests(&mut self, now: Timestamp, out: &mut Vec<Outgoing>) {
        let mut late = Vec::new();
        for request in &mut self.source_requests {
            let is_connected = self.connected.contains(&request.device);
            let is_due = request.retry_at.is_some_and(|retry_at| retry_at <= now);
            if is_connected && !is_due {
                continue;
            }
            late.push(request.action.notification_id.clone());
            if is_connected {
                request.live_tries = request.live_tries.saturating_add(1);
                request.retry_at = Some(retry_time(now, request.live_tries));
                out.push(Outgoing {
                    device: request.device.clone(),
                    message: OutgoingMessage::SourceAction(request.action.clone()),
                });
            }
        }
        for id in late {
            self.set_waiting(&id, true, out);
        }
    }

    /// Note whether a request to the source of a notification still waits, and tell the
    /// devices when that changed.
    fn set_waiting(&mut self, id: &NotificationId, waits: bool, out: &mut Vec<Outgoing>) {
        let changes = self
            .notifications
            .get(id)
            .is_some_and(|stored| stored.notification.waiting_for_source != waits);
        if changes {
            self.edit(id, |n| n.waiting_for_source = waits);
            self.notify_changed(id, out);
        }
    }

    /// Send a request to its connected source device, and keep it until the device
    /// confirms it.
    fn send_request(
        &mut self,
        device: DeviceId,
        action: SourceActionRequested,
        out: &mut Vec<Outgoing>,
    ) {
        out.push(Outgoing {
            device: device.clone(),
            message: OutgoingMessage::SourceAction(action.clone()),
        });
        self.source_requests.push(SentRequest {
            device,
            action,
            retry_at: Some(retry_time(self.latest_now, 0)),
            live_tries: 0,
        });
    }

    /// Whether a held delivery may go now, to a web app that was closed meanwhile: it then
    /// only lists it, as any other that came while it was closed. One that a rule names
    /// still alerts, and so does what needs an answer.
    fn is_only_listed_by_now(&self, delivery: &Delivery, now: Timestamp, at: LocalTime) -> bool {
        let device = &delivery.device;
        if self.connected.contains(device) || self.hold_back(device, at) {
            return false;
        }
        let Some(stored) = self.notifications.get(&delivery.notification_id) else {
            return false;
        };
        let notification = &stored.notification;
        let person = self.directory.person_of_device(device);
        !notification.needs_answer
            && notification.snoozed_until.is_none_or(|until| until <= now)
            && person
                .as_ref()
                .is_some_and(|person| self.directory.web_apps_of(person).contains(device))
            && !a_rule_names(notification, &self.rules, device, person.as_ref())
    }

    /// Whether a held delivery only repeats, with a sound, what its device shows already,
    /// and the person has seen it since. A ring is never one: it rings until it is stopped.
    fn is_seen_repeat(&self, delivery: &Delivery) -> bool {
        self.notifications
            .get(&delivery.notification_id)
            .is_some_and(|stored| {
                let person = match &stored.notification.owner {
                    NotificationOwner::Person { person } => Some(person.clone()),
                    NotificationOwner::Household => {
                        self.directory.person_of_device(&delivery.device)
                    }
                };
                stored.delivered_to.contains(&delivery.device)
                    && !is_urgent_ring(&stored.notification)
                    && person.is_some_and(|person| stored.notification.seen_by.contains(&person))
            })
    }

    /// Whether a notification is an urgent ring.
    fn rings(&self, id: &NotificationId) -> bool {
        self.notifications
            .get(id)
            .is_some_and(|stored| is_urgent_ring(&stored.notification))
    }

    /// Messages in their order, the urgent rings first.
    fn urgent_first(&self, sent: Vec<UnconfirmedRecord>) -> Vec<UnconfirmedRecord> {
        let (mut urgent, ordinary): (Vec<_>, Vec<_>) = sent
            .into_iter()
            .partition(|sent| self.rings(&sent.notification_id));
        urgent.extend(ordinary);
        urgent
    }

    /// Send the urgent rings, and their changes, that wait in a connected
    /// device's queue, before the rest and whatever the room: the limit of
    /// unconfirmed messages does not hold them back. The rest keeps its order.
    fn send_urgent_queued(
        &mut self,
        device: &DeviceId,
        now: Timestamp,
        at: LocalTime,
        out: &mut Vec<Outgoing>,
    ) {
        if !self.connected.contains(device) {
            return;
        }
        let Some(queue) = self.queues.remove(device) else {
            return;
        };
        let (urgent, rest): (Vec<Queued>, Vec<Queued>) = queue.into_iter().partition(|queued| {
            matches!(queued, Queued::Delivered { .. } | Queued::Changed(_))
                && self.rings(queued.notification_id())
        });
        if !rest.is_empty() {
            self.queues.insert(device.clone(), rest);
        }
        for queued in urgent {
            match queued {
                Queued::Delivered {
                    notification_id,
                    arrival,
                } => self.deliver(
                    Delivery::new(notification_id, device.clone(), arrival),
                    now,
                    at,
                    out,
                ),
                Queued::Changed(id) => self.emit_changed(&id, device, None, out),
                Queued::Removed(_) | Queued::SourceAction(_) => {}
            }
        }
    }

    /// Send what waits in a connected device's queue, in order, as long as
    /// there is room among its unconfirmed deliveries. What is left stays in
    /// the queue, in its place, for the next receipt. Urgent rings go first.
    fn send_queue(
        &mut self,
        device: &DeviceId,
        now: Timestamp,
        at: LocalTime,
        out: &mut Vec<Outgoing>,
    ) {
        if !self.connected.contains(device) {
            return;
        }
        self.send_urgent_queued(device, now, at, out);
        // Taken out, so that what is sent now goes out and is not queued
        // behind itself.
        let mut queue = self.queues.remove(device).unwrap_or_default().into_iter();
        while let Some(queued) = queue.next() {
            // A delivery, a change and a removal each take a place among the
            // unconfirmed; a request to the source does not.
            let takes_room = !matches!(queued, Queued::SourceAction(_));
            if takes_room && !self.has_room(device) {
                let mut rest = vec![queued];
                rest.extend(queue);
                rest.extend(self.queues.remove(device).unwrap_or_default());
                self.queues.insert(device.clone(), rest);
                break;
            }
            match queued {
                Queued::Delivered {
                    notification_id,
                    arrival,
                } => self.deliver(
                    Delivery::new(notification_id, device.clone(), arrival),
                    now,
                    at,
                    out,
                ),
                Queued::Changed(id) => self.emit_changed(&id, device, None, out),
                Queued::Removed(id) => self.emit_removed(&id, device, None, false, out),
                // It counts as waiting until the device confirms it.
                Queued::SourceAction(action) => self.send_request(device.clone(), action, out),
            }
        }
    }

    /// Whether a device has room for one more unconfirmed message.
    fn has_room(&self, device: &DeviceId) -> bool {
        self.unconfirmed
            .iter()
            .filter(|unconfirmed| &unconfirmed.sent.device == device && unconfirmed.takes_a_place())
            .count()
            < MAX_UNCONFIRMED_PER_DEVICE
    }

    /// Whether a message to a device goes out now: it is connected and
    /// nothing waits in its queue to go first.
    fn sends_now(&self, device: &DeviceId) -> bool {
        self.connected.contains(device) && self.queues.get(device).is_none_or(Vec::is_empty)
    }

    /// Whether a message goes out to a device now. A resend has its place
    /// among the unconfirmed already, and an urgent ring goes before the rest
    /// whatever the room. A new message goes out only when nothing waits
    /// before it and there is room; else it waits in the queue.
    fn goes_out(&self, device: &DeviceId, resend: bool, urgent: bool) -> bool {
        if resend || urgent {
            self.connected.contains(device)
        } else {
            self.sends_now(device) && self.has_room(device)
        }
    }

    /// The device a forwarded notification came from, while it is still one
    /// of the household's: a revoked one gets nothing more.
    fn active_origin(&self, notification: &Notification) -> Option<DeviceId> {
        let origin = &notification.forwarded_from.as_ref()?.device;
        (self.directory.find_device(&origin.0).as_ref() == Some(origin)).then(|| origin.clone())
    }

    /// A device disconnected. What is sent to it from now on is queued.
    pub fn device_disconnected(&mut self, device: &DeviceId) {
        self.connected.remove(device);
    }

    /// One notification.
    pub fn notification(&self, id: &NotificationId) -> Option<&Notification> {
        self.notifications
            .get(id)
            .map(|stored| &stored.notification)
    }

    /// The notifications of an owner, for the list `viewer` sees.
    ///
    /// Ordered by section, then those the viewer has not seen yet, then those
    /// that need an answer, then newest first. Snoozed ones are left out until
    /// their time has come.
    pub fn list_for(
        &self,
        owner: &NotificationOwner,
        viewer: Option<&PersonId>,
    ) -> Vec<Notification> {
        let unseen = |n: &Notification| viewer.is_some_and(|viewer| !n.seen_by.contains(viewer));
        let mut list: Vec<Notification> = self
            .notifications
            .values()
            .map(|stored| &stored.notification)
            .filter(|n| &n.owner == owner)
            .filter(|n| n.snoozed_until.is_none_or(|until| until <= self.latest_now))
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            a.section
                .cmp(&b.section)
                .then(unseen(b).cmp(&unseen(a)))
                .then(b.needs_answer.cmp(&a.needs_answer))
                .then(b.arrived_at.cmp(&a.arrived_at))
        });
        list
    }

    /// Whether a delivery waits. It is held back until the quiet hours end of
    /// the receiving device, or of the person that device belongs to. The
    /// notification's owner does not matter: a notification handed on to Sam
    /// waits for Sam's quiet hours, and a household one that falls back to the
    /// admins' phones waits for each admin's. A household device has no person
    /// and only has its own quiet hours. Kept in one place so it is easy to change.
    pub fn hold_back(&self, device: &DeviceId, at: LocalTime) -> bool {
        let device_quiet = self
            .device_quiet
            .get(device)
            .is_some_and(|schedule| schedule.contains(at));
        let person_quiet = self
            .directory
            .person_of_device(device)
            .and_then(|person| self.person_quiet.get(&person))
            .is_some_and(|schedule| schedule.contains(at));
        device_quiet || person_quiet
    }

    fn create(&mut self, new: NewNotification, now: Timestamp) -> NotificationId {
        let id = NotificationId((self.next_id)());
        self.create_as(id, new, now)
    }

    fn create_as(
        &mut self,
        id: NotificationId,
        new: NewNotification,
        now: Timestamp,
    ) -> NotificationId {
        let notification = Notification {
            notification_id: id.clone(),
            owner: new.owner,
            kind: new.kind,
            source_name: new.source_name,
            title: new.title,
            body: new.body,
            arrived_at: now,
            section: Section::NeedsAttention,
            needs_answer: new.needs_answer,
            seen_by: Vec::new(),
            snoozed_until: None,
            answer_text: None,
            forwarded_from: new.forwarded_from,
            waiting_for_source: false,
            timer_ring: new.timer_ring,
            has_login_code: new.has_login_code,
            approval_view: new.approval_view,
            list_ref: new.list_ref,
            feedback_report_key: new.feedback_report_key,
            reply_may_have_gone_out: false,
        };
        self.notifications.insert(
            id.clone(),
            Stored {
                notification,
                delivered_to: BTreeSet::new(),
                reached_people: BTreeSet::new(),
                answer: None,
                settled_at: None,
                snoozed_at: None,
                sent_by_assistant: None,
            },
        );
        id
    }

    fn edit(&mut self, id: &NotificationId, change: impl FnOnce(&mut Notification)) {
        let now = self.latest_now;
        if let Some(stored) = self.notifications.get_mut(id) {
            change(&mut stored.notification);
            // The time it was settled first counts, also when it changes afterwards.
            stored.settled_at = (stored.notification.section == Section::Settled)
                .then(|| stored.settled_at.unwrap_or(now));
            // A settled one is never delivered again: no delivery of it waits
            // for a confirmation or for quiet hours to end. Its changes still
            // wait: the device must learn that it is settled.
            if stored.notification.section == Section::Settled {
                self.unconfirmed.retain(|unconfirmed| {
                    &unconfirmed.sent.notification_id != id || !unconfirmed.is_delivery()
                });
                self.held.retain(|held| &held.notification_id != id);
            }
        }
    }

    fn mark_seen(&mut self, id: &NotificationId, person: Option<&PersonId>) {
        if let Some(person) = person {
            self.edit(id, |n| {
                if !n.seen_by.contains(person) {
                    n.seen_by.push(person.clone());
                }
            });
        }
    }

    /// The copy of a notification a device may see, and whether it is the
    /// owner-only copy. A household device only learns who a personal
    /// notification is for, and not at all that a personal approval exists.
    /// A device of another person gets nothing of a personal approval or
    /// question: not when it is delivered, changed or sent again.
    fn copy_for(
        &self,
        notification: &Notification,
        device: &DeviceId,
    ) -> Option<(Notification, bool)> {
        self.copy_for_placed(notification, &self.place(device))
    }

    /// Where the directory places a device, looked up once: a routing uses
    /// this one answer throughout, so a lookup that fails and then works
    /// cannot both hold a delivery back and keep it from waiting.
    fn place(&self, device: &DeviceId) -> Placement {
        Placement {
            device: device.clone(),
            person: self.directory.person_of_device(device),
            household: self.directory.is_household_device(device),
            admins: self.directory.admins(),
        }
    }

    /// Whether a report must wait: the directory could not say just now whose the device
    /// is, or who the admins are. A removed device is never placed again: nothing waits
    /// for it. Nor does anything for a household device, which never gets a report.
    fn report_waits(&self, notification: &Notification, placement: &Placement) -> bool {
        notification.feedback_report_key.is_some()
            && !placement.household
            && (placement.person.is_none() || placement.admins.is_empty())
            && !self.directory.device_is_removed(&placement.device)
    }

    /// [`Self::copy_for`], for a device already placed.
    fn copy_for_placed(
        &self,
        notification: &Notification,
        placement: &Placement,
    ) -> Option<(Notification, bool)> {
        // Fails closed: a device the directory cannot place gets nothing.
        if let Some(owner) = only_for_owner(notification) {
            match &placement.person {
                Some(person) if person == owner => {}
                Some(_) => return None,
                None if !placement.household => return None,
                None => {}
            }
        }
        let mut notification = notification.clone();
        // A report is for an admin to review: nobody else learns which it is. Without a
        // rule that names this device or its person it gets nothing of it, also when they
        // were an admin before. A household device never gets it, whatever the rules say,
        // nor does a device the directory cannot place.
        if notification.feedback_report_key.is_some() {
            let person = placement.person.as_ref()?;
            if placement.admins.is_empty() {
                return None;
            }
            if !placement.admins.contains(person) {
                if !a_rule_names(&notification, &self.rules, &placement.device, Some(person)) {
                    return None;
                }
                notification.feedback_report_key = None;
            }
        }
        let person = match &notification.owner {
            NotificationOwner::Person { person } if placement.household => Some(person.clone()),
            _ => None,
        };
        // Nor does a household device show that somebody was given a list.
        if person.is_some()
            && (notification.list_ref.is_some()
                || matches!(
                    notification.kind,
                    NotificationKind::Approval | NotificationKind::VoiceMatchReport
                ))
        {
            return None;
        }
        // Only its owner may reply: whom a rule handed it to only reads it.
        if let NotificationOwner::Person { person: owner } = &notification.owner
            && placement.person.as_ref() != Some(owner)
            && let Some(origin) = &mut notification.forwarded_from
        {
            origin.can_reply = false;
            origin.undelivered_reply = None;
        }
        // The person may have allowed this device to say what it holds. That never opens up
        // a message of an application, nor an email with a login code.
        let private = notification.forwarded_from.is_some()
            || notification.has_login_code
            || self.possible_codes.contains(&notification.notification_id);
        let owner_only = person.as_ref().is_some_and(|person| {
            private || !self.directory.may_say_more(&placement.device, person)
        });
        if person.is_some() && !owner_only {
            // Still nothing that is only for a device of their own.
            notification.timer_ring = None;
            notification.seen_by.clear();
            // The title and the text, not what the person answered.
            notification.answer_text = None;
            notification.reply_may_have_gone_out = false;
        }
        if owner_only {
            // The name of a forwarded application can say too much.
            if notification.forwarded_from.is_some() {
                notification.source_name.clear();
            }
            notification.title.clear();
            notification.body.clear();
            notification.answer_text = None;
            notification.reply_may_have_gone_out = false;
            notification.forwarded_from = None;
            notification.timer_ring = None;
            notification.has_login_code = false;
            notification.approval_view = None;
            notification.list_ref = None;
            notification.seen_by.clear();
        }
        Some((notification, owner_only))
    }

    /// Send a delivery now, or keep it until it may be sent.
    ///
    /// The message is built from the notification as it is now. A delivery for
    /// a notification that is gone or settled is dropped, one for a snoozed
    /// notification or in quiet hours is held. A new delivery replaces an
    /// older unconfirmed one of the same notification to the same device: the
    /// newest ring wins, and the device gets only that one.
    fn deliver(
        &mut self,
        mut delivery: Delivery,
        now: Timestamp,
        at: LocalTime,
        out: &mut Vec<Outgoing>,
    ) {
        // One lookup decides it: the delivery is sent, waits or is dropped
        // by the same answer, and the message is built from it too.
        let placement = self.place(&delivery.device);
        let open = self
            .notifications
            .get(&delivery.notification_id)
            .filter(|stored| stored.notification.section != Section::Settled);
        let sendable = open.is_some_and(|stored| {
            self.copy_for_placed(&stored.notification, &placement)
                .is_some()
        });
        // The directory could not say whose the device is, for a personal
        // approval or question or a report, as when it cannot be read. Nothing
        // of it goes there, and its delivery waits, so it still reaches its
        // owner or the admin once the lookup works again.
        let unknown = open.is_some_and(|stored| {
            (only_for_owner(&stored.notification).is_some() && placement.unknown())
                || self.report_waits(&stored.notification, &placement)
        });
        if unknown {
            // Not sent, and not lost: tried again on the next tick.
            if delivery.delivery_id.is_some() {
                self.keep_delivery_unconfirmed(&delivery, true);
            } else {
                self.held.push(delivery);
            }
            return;
        }
        if !sendable {
            if let Some(delivery_id) = &delivery.delivery_id {
                self.unconfirmed
                    .retain(|unconfirmed| &unconfirmed.sent.delivery_id != delivery_id);
            }
            return;
        }
        if delivery.delivery_id.is_none() {
            self.unconfirmed.retain(|unconfirmed| {
                !unconfirmed.is_delivery()
                    || !unconfirmed.same_target(&delivery.notification_id, &delivery.device)
            });
        }
        let Some(stored) = self.notifications.get(&delivery.notification_id) else {
            return;
        };
        let notification = &stored.notification;
        let snoozed = notification.snoozed_until.is_some_and(|until| until > now);
        // A timer or alarm always rings, quiet hours or not (design: server/timers.md).
        let quiet =
            notification.kind != NotificationKind::Timer && self.hold_back(&delivery.device, at);
        if snoozed || quiet {
            if delivery.delivery_id.is_some() {
                // Sent before: it waits among the unconfirmed, in its place,
                // with its delivery id.
                self.keep_delivery_unconfirmed(&delivery, true);
            } else {
                self.held.push(delivery);
            }
            return;
        }
        let urgent = is_urgent_ring(notification);
        if self.goes_out(&delivery.device, delivery.delivery_id.is_some(), urgent) {
            // Only a delivery that is really sent counts as delivered.
            if let Some(stored) = self.notifications.get_mut(&delivery.notification_id) {
                stored.delivered_to.insert(delivery.device.clone());
            }
            // An urgent ring that passes the queue carries the latest state:
            // what of it waits there is needless.
            if urgent && let Some(queue) = self.queues.get_mut(&delivery.device) {
                queue.retain(|queued| {
                    !(matches!(queued, Queued::Delivered { .. } | Queued::Changed(_))
                        && queued.notification_id() == &delivery.notification_id)
                });
            }
            // A first send gets its delivery id; a resend keeps it. Done only
            // once the device confirms it.
            if delivery.delivery_id.is_none() {
                delivery.delivery_id = Some(DeliveryId((self.next_id)()));
            }
            self.keep_delivery_unconfirmed(&delivery, false);
            if let Some(message) = self.delivered_message(&delivery, &placement) {
                if let Some(delivery_id) = &delivery.delivery_id {
                    self.note_sent(delivery_id);
                }
                out.push(Outgoing {
                    device: delivery.device,
                    message,
                });
            }
        } else if delivery.delivery_id.is_some() {
            // Sent before and released while the device is away: it waits
            // with its delivery id, for the next connection.
            self.keep_delivery_unconfirmed(&delivery, false);
        } else {
            // The newest wins also in the queue: the device gets it once.
            let queue = self.queues.entry(delivery.device).or_default();
            queue.retain(|queued| {
                !(matches!(queued, Queued::Delivered { .. })
                    && queued.notification_id() == &delivery.notification_id)
            });
            queue.push(Queued::Delivered {
                notification_id: delivery.notification_id,
                arrival: delivery.arrival,
            });
        }
    }

    /// Keep a sent delivery until it is confirmed. `waiting` when quiet hours
    /// or a snooze hold it back.
    fn keep_delivery_unconfirmed(&mut self, delivery: &Delivery, waiting: bool) {
        let Some(delivery_id) = delivery.delivery_id.clone() else {
            return;
        };
        self.keep_unconfirmed(Unconfirmed {
            sent: UnconfirmedRecord {
                notification_id: delivery.notification_id.clone(),
                device: delivery.device.clone(),
                delivery_id,
                message: UnconfirmedMessage::Delivered {
                    arrival: delivery.arrival,
                },
                live_tries: 0,
            },
            waiting,
            retry_at: None,
        });
    }

    /// A kept message was sent to its device. With no receipt it is sent
    /// again on the live connection, after a minute, then each time after
    /// twice as long, at most an hour.
    fn note_sent(&mut self, delivery_id: &DeliveryId) {
        let now = self.latest_now;
        if let Some(kept) = self
            .unconfirmed
            .iter_mut()
            .find(|unconfirmed| &unconfirmed.sent.delivery_id == delivery_id)
        {
            kept.retry_at = Some(retry_time(now, kept.sent.live_tries));
        }
    }

    /// Keep a sent message until it is confirmed. A resend keeps its place in
    /// the send order. A new message goes last, and replaces what of the same
    /// notification to the same device it makes needless, as only the latest
    /// state counts: a delivery is built from the state at sending and
    /// replaces an older delivery and a change; a change replaces an older
    /// change but not a delivery, which may still have to alert; a removal
    /// replaces all of them. Nothing else leaves but a receipt, settling and
    /// a revoked device: nothing is ever let go. A new message waits in the
    /// queue until there is room among the [`MAX_UNCONFIRMED_PER_DEVICE`]
    /// places, so a long catch-up goes in parts.
    fn keep_unconfirmed(&mut self, mut new: Unconfirmed) {
        if let Some(kept) = self
            .unconfirmed
            .iter_mut()
            .find(|unconfirmed| unconfirmed.sent.delivery_id == new.sent.delivery_id)
        {
            // It keeps its count of tries, so one that never comes through
            // stops taking a place in time.
            new.sent.live_tries = kept.sent.live_tries;
            *kept = Unconfirmed {
                retry_at: kept.retry_at,
                ..new
            };
            return;
        }
        self.unconfirmed.retain(|older| {
            !older.same_target(&new.sent.notification_id, &new.sent.device)
                || match new.sent.message {
                    UnconfirmedMessage::Delivered { .. } => {
                        matches!(older.sent.message, UnconfirmedMessage::Removed)
                    }
                    UnconfirmedMessage::Changed => {
                        !matches!(older.sent.message, UnconfirmedMessage::Changed)
                    }
                    UnconfirmedMessage::Removed => false,
                }
        });
        self.unconfirmed.push(new);
    }

    /// Send again a message the device has not confirmed, built from the
    /// notification as it is now. It keeps its delivery id and its place.
    fn resend(
        &mut self,
        sent: UnconfirmedRecord,
        now: Timestamp,
        at: LocalTime,
        out: &mut Vec<Outgoing>,
    ) {
        match sent.message {
            UnconfirmedMessage::Delivered { arrival } => self.deliver(
                Delivery {
                    notification_id: sent.notification_id,
                    device: sent.device,
                    // Spoken once at most: a device that did not show it yet
                    // makes a sound for it.
                    arrival: match arrival {
                        Arrival::Spoken => Arrival::Sound,
                        other => other,
                    },
                    delivery_id: Some(sent.delivery_id),
                },
                now,
                at,
                out,
            ),
            UnconfirmedMessage::Changed => {
                let (id, device) = (sent.notification_id, sent.device);
                self.emit_changed(&id, &device, Some(sent.delivery_id), out);
            }
            UnconfirmedMessage::Removed => {
                let (id, device) = (sent.notification_id, sent.device);
                self.emit_removed(&id, &device, Some(sent.delivery_id), false, out);
            }
        }
    }

    /// A delivery id for a message: the one it had when sent again, or a new one.
    fn delivery_id_for(&mut self, resent: Option<DeliveryId>) -> DeliveryId {
        resent.unwrap_or_else(|| DeliveryId((self.next_id)()))
    }

    fn delivered_message(
        &self,
        delivery: &Delivery,
        placement: &Placement,
    ) -> Option<OutgoingMessage> {
        let stored = self.notifications.get(&delivery.notification_id)?;
        let (notification, owner_only) = self.copy_for_placed(&stored.notification, placement)?;
        Some(OutgoingMessage::Delivered(NotificationDelivered {
            notification,
            delivery_id: delivery.delivery_id.clone()?,
            arrival: delivery.arrival,
            owner_only,
        }))
    }

    /// The devices a change to a notification must reach: the ones a delivery
    /// was really sent to (not one that is still held or queued), the one it
    /// came from while it is not revoked, every personal device of the people
    /// whose inbox it is in (its owner, or everyone for a household one), and
    /// the devices of the people a rule handed it to. The last ones follow the state even while their
    /// delivery is pending: a change is silent, not an alert.
    fn change_targets(&self, stored: &Stored) -> BTreeSet<DeviceId> {
        let mut devices = stored.delivered_to.clone();
        devices.extend(self.active_origin(&stored.notification));
        for person in self.people_with_it(stored, &self.directory.admins()) {
            devices.extend(self.directory.devices_of(&person));
        }
        devices
    }

    /// This person changed which household devices may say more: every household
    /// device gets their notifications again as it may show them now, so one that may
    /// not any more also loses the text it has.
    pub fn say_more_changed(&mut self, person: &PersonId, now: Timestamp) -> Vec<Outgoing> {
        self.latest_now = now;
        let shown: Vec<(NotificationId, DeviceId)> = self
            .notifications
            .iter()
            .filter(|(_, stored)| {
                matches!(&stored.notification.owner,
                    NotificationOwner::Person { person: owner } if owner == person)
            })
            .flat_map(|(id, stored)| {
                stored
                    .delivered_to
                    .iter()
                    .filter(|device| self.directory.is_household_device(device))
                    .map(|device| (id.clone(), device.clone()))
            })
            .collect();
        let mut out = Vec::new();
        for (id, device) in shown {
            self.emit_changed(&id, &device, None, &mut out);
        }
        out
    }

    /// Note whether a reply to the email of a notification may have gone out. Tells no
    /// device yet: see [`Self::tell_changed`]. Returns what was noted before; false for
    /// a notification that is gone.
    pub fn set_reply_may_have_gone_out(&mut self, id: &NotificationId, may_have: bool) -> bool {
        let before = self
            .notification(id)
            .is_some_and(|notification| notification.reply_may_have_gone_out);
        self.edit(id, |n| n.reply_may_have_gone_out = may_have);
        before
    }

    /// Tell every device that shows a notification how it is now.
    pub fn tell_changed(&mut self, id: &NotificationId) -> Vec<Outgoing> {
        let mut out = Vec::new();
        self.notify_changed(id, &mut out);
        out
    }

    /// Send Changed to every device that must know.
    fn notify_changed(&mut self, id: &NotificationId, out: &mut Vec<Outgoing>) {
        let Some(stored) = self.notifications.get(id) else {
            return;
        };
        for device in self.change_targets(stored) {
            self.emit_changed(id, &device, None, out);
        }
    }

    /// Changed for one device, built from the notification as it is now, and
    /// kept until the device confirms it. `resent` is the delivery id of a
    /// change sent before. Queued once per notification when the device is
    /// offline, or when something waits in its queue to go first or there is
    /// no room among its unconfirmed.
    fn emit_changed(
        &mut self,
        id: &NotificationId,
        device: &DeviceId,
        resent: Option<DeliveryId>,
        out: &mut Vec<Outgoing>,
    ) {
        let placement = self.place(device);
        let stored = self.notifications.get(id);
        let waits =
            stored.is_some_and(|stored| self.report_waits(&stored.notification, &placement));
        let copy = stored.and_then(|stored| self.copy_for_placed(&stored.notification, &placement));
        let Some((notification, _)) = copy else {
            if waits {
                // Not lost: it waits among the unconfirmed, as a delivery does, and is
                // tried again on the next tick. In the queue it would hold up the rest.
                let delivery_id = self.delivery_id_for(resent);
                self.keep_unconfirmed(Unconfirmed {
                    waiting: true,
                    ..Unconfirmed::new(UnconfirmedRecord {
                        notification_id: id.clone(),
                        device: device.clone(),
                        delivery_id,
                        message: UnconfirmedMessage::Changed,
                        live_tries: 0,
                    })
                });
                // It carries the latest state: an older one in the queue is needless.
                if let Some(queue) = self.queues.get_mut(device) {
                    queue.retain(|queued| {
                        !(matches!(queued, Queued::Changed(_)) && queued.notification_id() == id)
                    });
                }
            } else if let Some(resent) = &resent {
                // Nothing the device may see: a change sent before is done.
                self.unconfirmed
                    .retain(|unconfirmed| &unconfirmed.sent.delivery_id != resent);
            }
            return;
        };
        // The change of an urgent ring, such as an alarm stopped on another
        // device, follows its ring past the queue.
        let urgent = is_urgent_ring(&notification);
        if self.goes_out(device, resent.is_some(), urgent) {
            if urgent && let Some(queue) = self.queues.get_mut(device) {
                queue.retain(|queued| {
                    !(matches!(queued, Queued::Changed(_)) && queued.notification_id() == id)
                });
            }
            let delivery_id = self.delivery_id_for(resent);
            self.keep_unconfirmed(Unconfirmed::new(UnconfirmedRecord {
                notification_id: id.clone(),
                device: device.clone(),
                delivery_id: delivery_id.clone(),
                message: UnconfirmedMessage::Changed,
                live_tries: 0,
            }));
            self.note_sent(&delivery_id);
            out.push(Outgoing {
                device: device.clone(),
                message: OutgoingMessage::Changed(NotificationChanged {
                    notification,
                    delivery_id,
                }),
            });
            return;
        }
        // A queued or waiting change is built from the current state. A queued delivery
        // does not cover it: it is dropped when the notification is settled.
        let waits = self
            .unconfirmed
            .iter()
            .any(|kept| kept.is_waiting_change() && kept.same_target(id, device));
        let queue = self.queues.entry(device.clone()).or_default();
        let covered = waits
            || queue.iter().any(|queued| {
                matches!(queued, Queued::Changed(_)) && queued.notification_id() == id
            });
        if !covered {
            queue.push(Queued::Changed(id.clone()));
        }
    }

    fn remove(&mut self, id: &NotificationId, out: &mut Vec<Outgoing>) {
        let Some(stored) = self.notifications.get(id) else {
            return;
        };
        let mut targets = self.change_targets(stored);
        if stored.notification.feedback_report_key.is_some() {
            // Somebody who was an admin before may still have it.
            for person in self.directory.people() {
                targets.extend(self.directory.devices_of(&person));
            }
        }
        let urgent = is_urgent_ring(&stored.notification);
        self.notifications.remove(id);
        self.possible_codes.remove(id);
        self.held.retain(|held| &held.notification_id != id);
        // A removal replaces whatever of it a device has not confirmed, also a
        // delivery that waits for quiet hours: a device that never got it
        // never shows it.
        self.unconfirmed
            .retain(|unconfirmed| &unconfirmed.sent.notification_id != id);
        for device in targets {
            self.emit_removed(id, &device, None, urgent, out);
        }
    }

    /// Removed for one device, kept until the device confirms it. `resent` is
    /// the delivery id of a removal sent before. Queued when the device is
    /// offline, or cannot take it yet, in place of what of the notification
    /// waits for it. The removal of an urgent ring (`urgent`) follows its
    /// ring past the queue.
    fn emit_removed(
        &mut self,
        id: &NotificationId,
        device: &DeviceId,
        resent: Option<DeliveryId>,
        urgent: bool,
        out: &mut Vec<Outgoing>,
    ) {
        if self.goes_out(device, resent.is_some(), urgent) {
            if let Some(queue) = self.queues.get_mut(device) {
                queue.retain(|queued| {
                    !(matches!(queued, Queued::Delivered { .. } | Queued::Changed(_))
                        && queued.notification_id() == id)
                });
            }
            let delivery_id = self.delivery_id_for(resent);
            self.keep_unconfirmed(Unconfirmed::new(UnconfirmedRecord {
                notification_id: id.clone(),
                device: device.clone(),
                delivery_id: delivery_id.clone(),
                message: UnconfirmedMessage::Removed,
                live_tries: 0,
            }));
            self.note_sent(&delivery_id);
            out.push(Outgoing {
                device: device.clone(),
                message: OutgoingMessage::Removed(NotificationRemoved {
                    notification_id: id.clone(),
                    delivery_id,
                }),
            });
            return;
        }
        let queue = self.queues.entry(device.clone()).or_default();
        queue.retain(|queued| {
            !(matches!(queued, Queued::Delivered { .. } | Queued::Changed(_))
                && queued.notification_id() == id)
        });
        queue.push(Queued::Removed(id.clone()));
    }

    /// Ask the source device to do something, now or once it is back. False when it never
    /// can.
    fn send_source_action(
        &mut self,
        id: &NotificationId,
        request: SourceRequest,
        out: &mut Vec<Outgoing>,
    ) -> bool {
        let Some(stored) = self.notifications.get(id) else {
            return false;
        };
        // A revoked source can never take the request.
        let (Some(origin), Some(device)) = (
            stored.notification.forwarded_from.clone(),
            self.active_origin(&stored.notification),
        ) else {
            return false;
        };
        let action = SourceActionRequested {
            delivery_id: self.delivery_id_for(None),
            notification_id: id.clone(),
            application: origin.application,
            source_key: origin.source_key,
            request,
        };
        if self.sends_now(&device) {
            self.send_request(device, action, out);
        } else {
            self.edit(id, |n| n.waiting_for_source = true);
            self.queues
                .entry(device)
                .or_default()
                .push(Queued::SourceAction(action));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::directory::MemoryDirectory;
    use crate::notifications::routing::{RuleTarget, RuleWhat, RuleWhen};
    use crate::notifications::schedule::{FixedOffsetCalendar, Weekday, WeeklyWindow};

    fn person(name: &str) -> PersonId {
        PersonId(name.to_owned())
    }

    fn device(name: &str) -> DeviceId {
        DeviceId(name.to_owned())
    }

    fn at(weekday: Weekday, hour: u16) -> LocalTime {
        LocalTime {
            weekday,
            minute_of_day: hour * 60,
        }
    }

    fn calendar() -> FixedOffsetCalendar {
        FixedOffsetCalendar { offset_minutes: 0 }
    }

    fn hub() -> NotificationHub {
        let directory = MemoryDirectory::new()
            .add_person(person("ian"), "Ian", true)
            .add_person(person("sam"), "Sam", false)
            .add_device(
                device("ian-phone"),
                "Ian's phone",
                Some(person("ian")),
                true,
            )
            .add_desktop(device("ian-desktop"), "Desktop", person("ian"))
            .add_device(device("tablet"), "Tablet", None, false)
            .add_device(
                device("sam-laptop"),
                "Sam's laptop",
                Some(person("sam")),
                false,
            )
            .add_removed_device(device("old-tablet"))
            .add_removed_person(person("gone"));
        let mut count = 0;
        let mut hub = NotificationHub::new(
            Arc::new(directory),
            Box::new(move || {
                count += 1;
                format!("n{count}")
            }),
        );
        for name in ["ian-phone", "ian-desktop", "tablet"] {
            hub.device_connected(&device(name), Timestamp(0), at(Weekday::Monday, 12));
        }
        hub
    }

    fn ian() -> NotificationOwner {
        NotificationOwner::Person {
            person: person("ian"),
        }
    }

    fn new_notification(owner: NotificationOwner, source_name: &str) -> NewNotification {
        NewNotification {
            owner,
            kind: NotificationKind::Notification,
            source_name: source_name.to_owned(),
            title: "Title".to_owned(),
            body: "Body".to_owned(),
            needs_answer: false,
            forwarded_from: None,
            arrival_override: None,
            timer_ring: None,
            has_login_code: false,
            approval_view: None,
            list_ref: None,
            feedback_report_key: None,
            also_to_desktops: false,
        }
    }

    fn rule(what: RuleWhat, targets: &[&str], arrival: Arrival) -> RoutingRule {
        RoutingRule {
            rule_id: "r".to_owned(),
            owner: ian(),
            what,
            when: RuleWhen::Always,
            targets: targets
                .iter()
                .map(|name| RuleTarget::Device(device(name)))
                .collect(),
            arrival,
        }
    }

    fn quiet_at_night() -> WeeklySchedule {
        WeeklySchedule {
            windows: vec![WeeklyWindow {
                weekdays: vec![Weekday::Monday],
                start_minute: 22 * 60,
                end_minute: 7 * 60,
            }],
        }
    }

    #[test]
    fn posting_an_id_again_sends_nothing_and_a_withdrawn_one_posts_fresh() {
        let mut hub = hub();
        let monday = at(Weekday::Monday, 12);
        let id = NotificationId("email-1".to_owned());
        let post = |hub: &mut NotificationHub| {
            hub.post_with_id(
                id.clone(),
                new_notification(ian(), "email"),
                Timestamp(1),
                monday,
            )
            .1
        };
        // Saved once, a retry sends nothing new: the kept delivery waits for
        // its receipt, so the device never gets a second delivery id.
        assert_eq!(post(&mut hub).len(), 1);
        assert!(post(&mut hub).is_empty());

        // A notification that could not be saved is taken back, and posts fresh.
        hub.withdraw(&id);
        assert_eq!(post(&mut hub).len(), 1);
    }

    #[test]
    fn a_household_one_that_wants_desktops_reaches_an_admins_too_unless_a_rule_matches() {
        let mut hub = hub();
        let monday = at(Weekday::Monday, 12);
        let devices_of = |out: Vec<Outgoing>| -> Vec<DeviceId> {
            out.into_iter().map(|sent| sent.device).collect()
        };
        let report = |source: &str| {
            let mut new = new_notification(NotificationOwner::Household, source);
            new.also_to_desktops = true;
            new
        };

        // No rule: the admin's phone and desktop. Never the tablet, never a member.
        let (_, out) = hub.post(report("Feedback"), Timestamp(1), monday);
        assert_eq!(
            devices_of(out),
            [device("ian-phone"), device("ian-desktop")]
        );
        // Another household notification stays on the phone.
        let plain = new_notification(NotificationOwner::Household, "email");
        let (_, out) = hub.post(plain, Timestamp(2), monday);
        assert_eq!(devices_of(out), [device("ian-phone")]);
        // A personal one that wants desktops reaches its owner's.
        let mut own = new_notification(ian(), "assistant");
        own.also_to_desktops = true;
        let (_, out) = hub.post(own, Timestamp(2), monday);
        assert_eq!(
            devices_of(out),
            [device("ian-phone"), device("ian-desktop")]
        );
        // Also an approval that the owner's rule sends to the tablet, which never gets it.
        let mut only_tablet = rule(RuleWhat::Everything, &["tablet"], Arrival::Sound);
        only_tablet.owner = ian();
        hub.set_rules(vec![only_tablet.clone()]);
        let mut approval = new_notification(ian(), "assistant");
        approval.kind = NotificationKind::Approval;
        approval.also_to_desktops = true;
        let (_, out) = hub.post(approval, Timestamp(2), monday);
        assert_eq!(
            devices_of(out),
            [device("ian-phone"), device("ian-desktop")]
        );
        // A rule decides alone.
        only_tablet.owner = NotificationOwner::Household;
        hub.set_rules(vec![only_tablet]);
        let (_, out) = hub.post(report("Feedback"), Timestamp(3), monday);
        assert_eq!(devices_of(out), [device("tablet")]);
    }

    #[test]
    fn route_uses_every_matching_rule_and_falls_back_to_the_phone() {
        let mut hub = hub();
        let monday = at(Weekday::Monday, 12);
        // No rule: the owner's phone. Household: the phone of every admin.
        let (_, out) = hub.post(new_notification(ian(), "email"), Timestamp(1), monday);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].device, device("ian-phone"));
        let (_, out) = hub.post(
            new_notification(NotificationOwner::Household, "email"),
            Timestamp(2),
            monday,
        );
        assert_eq!(out[0].device, device("ian-phone"));
        // A person without a phone: history only.
        let (_, out) = hub.post(
            new_notification(
                NotificationOwner::Person {
                    person: person("sam"),
                },
                "email",
            ),
            Timestamp(3),
            monday,
        );
        assert!(out.is_empty());

        hub.set_rules(vec![
            rule(RuleWhat::Everything, &["ian-desktop"], Arrival::Sound),
            rule(
                RuleWhat::Source {
                    source_name: "EMAIL".to_owned(),
                },
                &["ian-desktop", "tablet"],
                Arrival::Silent,
            ),
        ]);
        let (_, out) = hub.post(new_notification(ian(), "email"), Timestamp(4), monday);
        let sent: Vec<(DeviceId, Arrival)> = out
            .iter()
            .map(|o| match &o.message {
                OutgoingMessage::Delivered(d) => (o.device.clone(), d.arrival),
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(
            sent,
            vec![
                (device("ian-desktop"), Arrival::Sound),
                (device("tablet"), Arrival::Silent)
            ]
        );
    }

    #[test]
    fn a_rule_with_only_a_removed_device_falls_back_to_the_phone() {
        let mut hub = hub();
        let monday = at(Weekday::Monday, 12);
        let devices_of = |out: Vec<Outgoing>| -> Vec<DeviceId> {
            out.into_iter().map(|sent| sent.device).collect()
        };
        hub.set_rules(vec![rule(
            RuleWhat::Everything,
            &["old-tablet"],
            Arrival::Silent,
        )]);
        let (_, out) = hub.post(new_notification(ian(), "email"), Timestamp(1), monday);
        assert_eq!(devices_of(out), [device("ian-phone")]);
        // Another device of the rule is left: the rule decides, without the removed one.
        hub.set_rules(vec![rule(
            RuleWhat::Everything,
            &["old-tablet", "tablet"],
            Arrival::Silent,
        )]);
        let (_, out) = hub.post(new_notification(ian(), "email"), Timestamp(2), monday);
        assert_eq!(devices_of(out), [device("tablet")]);
        assert!(!hub.queues.contains_key(&device("old-tablet")));

        // A removed person counts in the same way.
        let mut to_gone = rule(RuleWhat::Everything, &[], Arrival::Sound);
        to_gone.targets = vec![RuleTarget::Person(person("gone"))];
        hub.set_rules(vec![to_gone]);
        let (_, out) = hub.post(new_notification(ian(), "email"), Timestamp(3), monday);
        assert_eq!(devices_of(out), [device("ian-phone")]);

        // Handed to a person whose own rule names a removed device and one that is left.
        let mut to_ian = rule(RuleWhat::Everything, &[], Arrival::Sound);
        to_ian.owner = NotificationOwner::Household;
        to_ian.targets = vec![RuleTarget::Person(person("ian"))];
        let household = || new_notification(NotificationOwner::Household, "email");
        hub.set_rules(vec![
            to_ian.clone(),
            rule(
                RuleWhat::Everything,
                &["old-tablet", "ian-desktop"],
                Arrival::Sound,
            ),
        ]);
        let (_, out) = hub.post(household(), Timestamp(4), monday);
        assert_eq!(devices_of(out), [device("ian-desktop")]);
        // With only the removed one: that person's phone.
        hub.set_rules(vec![
            to_ian,
            rule(RuleWhat::Everything, &["old-tablet"], Arrival::Sound),
        ]);
        let (_, out) = hub.post(household(), Timestamp(5), monday);
        assert_eq!(devices_of(out), [device("ian-phone")]);
    }

    #[test]
    fn an_approval_reaches_the_tablet_of_someone_without_a_phone_despite_a_dead_rule() {
        let directory = MemoryDirectory::new()
            .add_person(person("ian"), "Ian", true)
            .add_desktop(device("ian-desktop"), "Desktop", person("ian"))
            .add_device(device("ian-tablet"), "Tablet", Some(person("ian")), false)
            .add_removed_device(device("old-tablet"));
        let mut approval = new_notification(ian(), "assistant");
        approval.kind = NotificationKind::Approval;
        approval.needs_answer = true;
        approval.also_to_desktops = true;
        let monday = at(Weekday::Monday, 12);
        let mut count = 0;
        let mut hub = NotificationHub::new(
            Arc::new(directory),
            Box::new(move || {
                count += 1;
                format!("n{count}")
            }),
        );
        for name in ["ian-desktop", "ian-tablet"] {
            hub.device_connected(&device(name), Timestamp(0), monday);
        }
        hub.set_rules(vec![rule(
            RuleWhat::Everything,
            &["old-tablet"],
            Arrival::Sound,
        )]);
        let (_, out) = hub.post(approval, Timestamp(1), monday);
        let devices: Vec<DeviceId> = out.into_iter().map(|sent| sent.device).collect();
        assert_eq!(devices, [device("ian-desktop"), device("ian-tablet")]);
    }

    #[test]
    fn a_rule_that_targets_a_person_uses_their_rules_one_step_only() {
        let mut hub = hub();
        let sam = NotificationOwner::Person {
            person: person("sam"),
        };
        let mut to_sam = rule(RuleWhat::Everything, &[], Arrival::Sound);
        to_sam.targets = vec![RuleTarget::Person(person("sam"))];
        let mut sams = rule(RuleWhat::Everything, &[], Arrival::Spoken);
        sams.owner = sam;
        sams.targets = vec![
            RuleTarget::Device(device("tablet")),
            RuleTarget::Device(device("sam-laptop")),
            RuleTarget::Person(person("ian")),
        ];
        hub.set_rules(vec![to_sam, sams]);
        let (_, out) = hub.post(
            new_notification(ian(), "email"),
            Timestamp(1),
            at(Weekday::Monday, 12),
        );
        let sent: Vec<(DeviceId, Arrival)> = out
            .iter()
            .map(|o| match &o.message {
                OutgoingMessage::Delivered(d) => (o.device.clone(), d.arrival),
                other => panic!("unexpected {other:?}"),
            })
            .collect();
        assert_eq!(sent, vec![(device("tablet"), Arrival::Spoken)]);
        let waiting_for_sam =
            |hub: &NotificationHub| hub.queues.get(&device("sam-laptop")).map_or(0, Vec::len);
        assert_eq!(waiting_for_sam(&hub), 1);

        // An approval only Ian may answer is never handed to Sam, and it is
        // never on the tablet: with none of Ian's own devices left, it goes
        // to his phone.
        let mut approval = new_notification(ian(), "assistant");
        approval.kind = NotificationKind::Approval;
        approval.needs_answer = true;
        let (_, out) = hub.post(approval, Timestamp(2), at(Weekday::Monday, 12));
        let devices: Vec<&DeviceId> = out.iter().map(|o| &o.device).collect();
        assert_eq!(devices, vec![&device("ian-phone")]);
        assert_eq!(waiting_for_sam(&hub), 1);
    }

    /// A directory whose device lookups fail while `failing` is set, as when
    /// it cannot be read, and also the next `failing_lookups` ones.
    struct FlakyDirectory {
        inner: MemoryDirectory,
        failing: std::sync::atomic::AtomicBool,
        failing_lookups: std::sync::atomic::AtomicUsize,
        /// Set while the admins cannot be read.
        failing_admins: std::sync::atomic::AtomicBool,
    }

    impl FlakyDirectory {
        fn failing(&self) -> bool {
            use std::sync::atomic::Ordering::SeqCst;
            let counted = self
                .failing_lookups
                .try_update(SeqCst, SeqCst, |left| left.checked_sub(1))
                .is_ok();
            counted || self.failing.load(SeqCst)
        }
    }

    impl Directory for FlakyDirectory {
        fn person_of_device(&self, device: &DeviceId) -> Option<PersonId> {
            (!self.failing())
                .then(|| self.inner.person_of_device(device))
                .flatten()
        }
        fn is_household_device(&self, device: &DeviceId) -> bool {
            !self.failing() && self.inner.is_household_device(device)
        }
        fn phone_of(&self, person: &PersonId) -> Option<DeviceId> {
            self.inner.phone_of(person)
        }
        fn desktops_of(&self, person: &PersonId) -> Vec<DeviceId> {
            self.inner.desktops_of(person)
        }
        fn web_apps_of(&self, person: &PersonId) -> Vec<DeviceId> {
            self.inner.web_apps_of(person)
        }
        fn admins(&self) -> Vec<PersonId> {
            if self
                .failing_admins
                .load(std::sync::atomic::Ordering::SeqCst)
            {
                return Vec::new();
            }
            self.inner.admins()
        }
        fn devices_of(&self, person: &PersonId) -> Vec<DeviceId> {
            self.inner.devices_of(person)
        }
        fn people(&self) -> Vec<PersonId> {
            self.inner.people()
        }
        fn find_person(&self, name_or_id: &str) -> Option<PersonId> {
            self.inner.find_person(name_or_id)
        }
        fn find_device(&self, name_or_id: &str) -> Option<DeviceId> {
            self.inner.find_device(name_or_id)
        }
    }

    #[test]
    fn an_approval_waits_while_its_device_cannot_be_looked_up() {
        let directory = Arc::new(FlakyDirectory {
            inner: MemoryDirectory::new()
                .add_person(person("ian"), "Ian", true)
                .add_device(
                    device("ian-phone"),
                    "Ian's phone",
                    Some(person("ian")),
                    true,
                ),
            failing: std::sync::atomic::AtomicBool::new(true),
            failing_lookups: std::sync::atomic::AtomicUsize::new(0),
            failing_admins: std::sync::atomic::AtomicBool::new(false),
        });
        let mut hub = NotificationHub::new(directory.clone(), Box::new(|| "n1".to_owned()));
        let monday = at(Weekday::Monday, 12);
        hub.device_connected(&device("ian-phone"), Timestamp(0), monday);
        let mut approval = new_notification(ian(), "assistant");
        approval.kind = NotificationKind::Approval;
        approval.needs_answer = true;

        // Whose the phone is cannot be read: nothing of the approval goes out.
        let (_, out) = hub.post(approval, Timestamp(1), monday);
        assert!(out.is_empty());
        assert!(hub.tick(Timestamp(2), monday).is_empty());

        // The lookup fails once more, then works a moment later: one answer
        // decides the routing, so the approval waits again and is not dropped.
        directory
            .failing
            .store(false, std::sync::atomic::Ordering::SeqCst);
        directory
            .failing_lookups
            .store(2, std::sync::atomic::Ordering::SeqCst);
        assert!(hub.tick(Timestamp(3), monday).is_empty());

        // Once it can, the approval reaches its owner.
        let out = hub.tick(Timestamp(4), monday);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].device, device("ian-phone"));
    }

    #[test]
    fn a_report_is_not_lost_while_its_device_cannot_be_looked_up() {
        use std::sync::atomic::Ordering::SeqCst;
        let directory = Arc::new(FlakyDirectory {
            inner: MemoryDirectory::new()
                .add_person(person("ian"), "Ian", true)
                .add_device(device("phone"), "Phone", Some(person("ian")), true)
                .add_web_app(device("web"), "Browser", person("ian"))
                .add_device(device("tablet"), "Tablet", None, false),
            failing: std::sync::atomic::AtomicBool::new(false),
            failing_lookups: std::sync::atomic::AtomicUsize::new(0),
            failing_admins: std::sync::atomic::AtomicBool::new(false),
        });
        let mut count = 0;
        let mut hub = NotificationHub::new(
            directory.clone(),
            Box::new(move || {
                count += 1;
                format!("n{count}")
            }),
        );
        let monday = at(Weekday::Monday, 12);
        for name in ["phone", "tablet"] {
            hub.device_connected(&device(name), Timestamp(0), monday);
        }
        let mut to_tablet = rule(RuleWhat::Everything, &["tablet"], Arrival::Sound);
        to_tablet.owner = NotificationOwner::Household;
        hub.set_rules(vec![to_tablet]);
        let mut report = new_notification(NotificationOwner::Household, "Feedback");
        report.feedback_report_key = Some("r1".to_owned());
        let reached = |out: &[Outgoing]| {
            let mut names: Vec<String> = out.iter().map(|out| out.device.0.clone()).collect();
            names.sort();
            names
        };

        // Nothing goes out while no device can be placed, also not to a browser that opens.
        directory.failing.store(true, SeqCst);
        let (id, out) = hub.post(report, Timestamp(1), monday);
        assert!(out.is_empty());
        let web = device("web");
        assert!(hub.device_connected(&web, Timestamp(2), monday).is_empty());
        assert!(hub.tick(Timestamp(3), monday).is_empty());

        // Then the admin gets it on both, and the tablet the rule names nothing.
        directory.failing.store(false, SeqCst);
        assert_eq!(reached(&hub.tick(Timestamp(4), monday)), ["phone", "web"]);

        // What is sent again waits in the same way, also while the admins cannot be read.
        // Another notification in the queue is not held up by it.
        for (failing, time) in [(&directory.failing, 10), (&directory.failing_admins, 20)] {
            hub.device_disconnected(&web);
            hub.tell_changed(&id);
            let mut plain = new_notification(ian(), "email");
            plain.arrival_override = Some(Arrival::Silent);
            hub.post_to_device(plain, web.clone(), Arrival::Sound, Timestamp(time), monday);
            failing.store(true, SeqCst);
            let out = hub.device_connected(&web, Timestamp(time + 1), monday);
            assert_eq!(reached(&out), ["web"]);
            assert!(matches!(&out[0].message,
                OutgoingMessage::Delivered(sent) if sent.notification.notification_id != id));
            failing.store(false, SeqCst);
            let out = hub.tick(Timestamp(time + 2), monday);
            assert_eq!(reached(&out), ["web"]);
            assert!(matches!(&out[0].message,
                OutgoingMessage::Changed(sent) if sent.notification.notification_id == id));
            // The devices confirm everything.
            hub.unconfirmed.clear();
        }

        // However many wait, there is room for the rest, and each is sent once.
        hub.device_disconnected(&web);
        for number in 0..MAX_UNCONFIRMED_PER_DEVICE {
            let mut report = new_notification(NotificationOwner::Household, "Feedback");
            report.feedback_report_key = Some(format!("more-{number}"));
            hub.post_report(report, Timestamp(30), monday).unwrap();
        }
        hub.post_to_device(
            new_notification(ian(), "email"),
            web.clone(),
            Arrival::Sound,
            Timestamp(31),
            monday,
        );
        directory.failing_admins.store(true, SeqCst);
        hub.tell_changed(&id);
        let out = hub.device_connected(&web, Timestamp(32), monday);
        assert_eq!(reached(&out), ["web"]);
        // Nobody could be told of a new one: it is not posted.
        let mut report = new_notification(NotificationOwner::Household, "Feedback");
        report.feedback_report_key = Some("refused".to_owned());
        let kept = hub.notifications.len();
        assert!(hub.post_report(report, Timestamp(33), monday).is_none());
        assert_eq!(hub.notifications.len(), kept);
        directory.failing_admins.store(false, SeqCst);
        let to_web = |out: Vec<Outgoing>| out.iter().filter(|out| out.device == web).count();
        assert_eq!(
            to_web(hub.tick(Timestamp(34), monday)),
            MAX_UNCONFIRMED_PER_DEVICE
        );
        assert_eq!(to_web(hub.tick(Timestamp(35), monday)), 0);

        // One that was queued before it had to wait is sent once too.
        hub.unconfirmed.clear();
        hub.device_disconnected(&web);
        hub.tell_changed(&id);
        directory.failing.store(true, SeqCst);
        hub.tell_changed(&id);
        directory.failing.store(false, SeqCst);
        hub.tell_changed(&id);
        let out = hub.device_connected(&web, Timestamp(36), monday);
        assert_eq!(to_web(out), 1);
    }

    #[test]
    fn a_rule_that_does_not_count_for_a_report_does_not_make_the_fallback_silent() {
        use std::sync::atomic::Ordering::SeqCst;
        let directory = FlakyDirectory {
            inner: MemoryDirectory::new()
                .add_person(person("ian"), "Ian", true)
                .add_device(device("phone"), "Phone", Some(person("ian")), true),
            failing: std::sync::atomic::AtomicBool::new(false),
            failing_lookups: std::sync::atomic::AtomicUsize::new(0),
            failing_admins: std::sync::atomic::AtomicBool::new(false),
        };
        let mut silent = rule(RuleWhat::Everything, &["phone"], Arrival::Silent);
        silent.owner = NotificationOwner::Household;
        let mut hub = hub();
        let mut report = new_notification(NotificationOwner::Household, "Feedback");
        report.feedback_report_key = Some("r1".to_owned());
        let id = hub.post(report, Timestamp(1), at(Weekday::Monday, 12)).0;
        let routed = || {
            route(
                hub.notification(&id).unwrap(),
                std::slice::from_ref(&silent),
                &directory,
                at(Weekday::Monday, 12),
                false,
                &BTreeSet::new(),
                &directory.admins(),
            )
        };
        assert_eq!(routed(), [(device("phone"), Arrival::Silent)]);
        // Whose the phone is cannot be read: the rule does not count.
        directory.failing.store(true, SeqCst);
        assert_eq!(routed(), [(device("phone"), Arrival::Sound)]);
    }

    #[test]
    fn a_person_whose_own_rule_leaves_a_report_no_device_gets_it_on_their_phone() {
        let directory = MemoryDirectory::new()
            .add_person(person("ian"), "Ian", true)
            .add_person(person("sam"), "Sam", false)
            .add_device(device("sam-phone"), "Phone", Some(person("sam")), true)
            .add_device(device("tablet"), "Tablet", None, false);
        let mut hub = NotificationHub::new(Arc::new(directory), Box::new(|| "n".to_owned()));
        let monday = at(Weekday::Monday, 12);
        for name in ["sam-phone", "tablet"] {
            hub.device_connected(&device(name), Timestamp(0), monday);
        }
        let to = |owner, targets| RoutingRule {
            owner,
            targets,
            ..rule(RuleWhat::Everything, &[], Arrival::Sound)
        };
        let sam = NotificationOwner::Person {
            person: person("sam"),
        };
        hub.set_rules(vec![
            to(
                NotificationOwner::Household,
                vec![RuleTarget::Person(person("sam"))],
            ),
            to(
                sam,
                vec![
                    RuleTarget::Device(device("tablet")),
                    RuleTarget::Person(person("ian")),
                ],
            ),
        ]);
        let mut report = new_notification(NotificationOwner::Household, "Feedback");
        report.feedback_report_key = Some("r1".to_owned());
        let (_, out) = hub.post(report, Timestamp(1), monday);
        let devices: Vec<&DeviceId> = out.iter().map(|out| &out.device).collect();
        assert_eq!(devices, [&device("sam-phone")]);
    }

    #[test]
    fn without_a_rule_the_open_web_apps_get_it_next_to_the_phone() {
        let directory = MemoryDirectory::new()
            .add_person(person("ian"), "Ian", true)
            .add_person(person("sam"), "Sam", false)
            .add_device(
                device("ian-phone"),
                "Ian's phone",
                Some(person("ian")),
                true,
            )
            .add_web_app(device("ian-web"), "Browser", person("ian"))
            .add_web_app(device("ian-closed"), "Old browser", person("ian"))
            .add_web_app(device("sam-web"), "Sam's browser", person("sam"));
        let mut count = 0;
        let mut hub = NotificationHub::new(
            Arc::new(directory),
            Box::new(move || {
                count += 1;
                format!("n{count}")
            }),
        );
        let monday = at(Weekday::Monday, 12);
        for name in ["ian-phone", "ian-web", "sam-web"] {
            hub.device_connected(&device(name), Timestamp(0), monday);
        }
        // The devices that alert, and those that only list it.
        let sorted = |out: Vec<Outgoing>| {
            let mut alerted = Vec::new();
            let mut listed = Vec::new();
            for Outgoing { device, message } in out {
                match message {
                    OutgoingMessage::Delivered(_) => alerted.push(device.0),
                    OutgoingMessage::Changed(_) => listed.push(device.0),
                    other => panic!("not expected: {other:?}"),
                }
            }
            alerted.sort();
            (alerted, listed)
        };
        let reached = |hub: &mut NotificationHub, owner: NotificationOwner| {
            sorted(
                hub.post(new_notification(owner, "email"), Timestamp(1), monday)
                    .1,
            )
        };
        let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();

        assert_eq!(
            reached(&mut hub, ian()),
            (names(&["ian-phone", "ian-web"]), names(&[]))
        );
        // The admins' open web apps alert. A member's only lists it.
        assert_eq!(
            reached(&mut hub, NotificationOwner::Household),
            (names(&["ian-phone", "ian-web"]), names(&["sam-web"]))
        );
        // A report is the admins' alone: a member's web app does not list it, and a member
        // can do nothing with it.
        let mut report = new_notification(NotificationOwner::Household, "Feedback");
        report.feedback_report_key = Some("r1".to_owned());
        let (report, out) = hub.post(report, Timestamp(1), monday);
        assert_eq!(sorted(out), (names(&["ian-phone", "ian-web"]), names(&[])));
        let mut acknowledge = |name: &str| {
            hub.act(
                &device("web"),
                Some(&person(name)),
                &report,
                NotificationAction::Acknowledge,
                Timestamp(1),
                &calendar(),
            )
        };
        assert!(acknowledge("sam").is_err());
        let (_, told) = sorted(acknowledge("ian").unwrap());
        assert_eq!(told, names(&["ian-phone", "ian-web"]));
        // Without a phone the open web app still gets it.
        let sam = NotificationOwner::Person {
            person: person("sam"),
        };
        assert_eq!(reached(&mut hub, sam), (names(&["sam-web"]), names(&[])));
        // The web app that was closed lists all three of Ian's when it opens, without an alert.
        let opened = hub.device_connected(&device("ian-closed"), Timestamp(2), monday);
        assert_eq!(sorted(opened), (names(&[]), names(&["ian-closed"; 3])));

        // A matching rule decides alone who alerts.
        hub.set_rules(vec![RoutingRule {
            rule_id: "to-phone".to_owned(),
            owner: ian(),
            what: RuleWhat::Everything,
            when: RuleWhen::Always,
            targets: vec![RuleTarget::Device(device("ian-phone"))],
            arrival: Arrival::Sound,
        }]);
        assert_eq!(
            reached(&mut hub, ian()),
            (names(&["ian-phone"]), names(&["ian-closed", "ian-web"]))
        );
    }

    #[test]
    fn a_web_app_that_closed_in_quiet_hours_lists_what_waited_without_an_alert() {
        let directory = MemoryDirectory::new()
            .add_person(person("ian"), "Ian", true)
            .add_web_app(device("web"), "Browser", person("ian"));
        let mut count = 0;
        let mut hub = NotificationHub::new(
            Arc::new(directory),
            Box::new(move || {
                count += 1;
                format!("n{count}")
            }),
        );
        hub.set_person_quiet(
            person("ian"),
            WeeklySchedule {
                windows: vec![WeeklyWindow {
                    weekdays: vec![Weekday::Monday],
                    start_minute: 22 * 60,
                    end_minute: 7 * 60,
                }],
            },
        );
        let night = at(Weekday::Monday, 23);
        let morning = at(Weekday::Tuesday, 8);
        let web = device("web");
        let opened = |hub: &mut NotificationHub| {
            hub.device_connected(&web, Timestamp(0), night);
            let (_, out) = hub.post(new_notification(ian(), "email"), Timestamp(1), night);
            assert!(out.is_empty());
            hub.device_disconnected(&web);
            assert!(hub.tick(Timestamp(2), morning).is_empty());
            let mut sent = hub.device_connected(&web, Timestamp(3), morning);
            hub.device_disconnected(&web);
            sent.pop().map(|out| out.message)
        };
        assert!(matches!(
            opened(&mut hub),
            Some(OutgoingMessage::Changed(_))
        ));
        // One that a rule names is told of it, also so late.
        hub.set_rules(vec![RoutingRule {
            rule_id: "to-web".to_owned(),
            owner: ian(),
            what: RuleWhat::Everything,
            when: RuleWhen::Always,
            targets: vec![RuleTarget::Device(device("web"))],
            arrival: Arrival::Sound,
        }]);
        assert!(matches!(
            opened(&mut hub),
            Some(OutgoingMessage::Delivered(_))
        ));
    }

    #[test]
    fn a_report_that_waited_never_reaches_who_is_no_admin_any_more() {
        let household = |is_admin: bool| {
            Arc::new(
                MemoryDirectory::new()
                    .add_person(person("ian"), "Ian", is_admin)
                    // There is always an admin.
                    .add_person(person("ana"), "Ana", true)
                    .add_device(device("phone"), "Phone", Some(person("ian")), true)
                    .add_web_app(device("web"), "Browser", person("ian")),
            )
        };
        let mut count = 0;
        let mut hub = NotificationHub::new(
            household(true),
            Box::new(move || {
                count += 1;
                format!("n{count}")
            }),
        );
        let monday = at(Weekday::Monday, 12);
        // The delivery waits for the phone, and the change for the web app.
        let report = |hub: &mut NotificationHub| {
            let mut report = new_notification(NotificationOwner::Household, "Feedback");
            report.feedback_report_key = Some("r1".to_owned());
            let (id, out) = hub.post(report, Timestamp(1), monday);
            assert!(out.is_empty());
            id
        };
        report(&mut hub);
        hub.directory = household(false);
        for name in ["phone", "web"] {
            let sent = hub.device_connected(&device(name), Timestamp(2), monday);
            assert!(sent.is_empty(), "{name}");
            hub.device_disconnected(&device(name));
        }

        // A phone that a rule names gets it, without which report it is, also when its
        // person was an admin at the post. Their web app is not named: it gets nothing.
        hub.set_rules(vec![RoutingRule {
            rule_id: "to-ian".to_owned(),
            owner: NotificationOwner::Household,
            what: RuleWhat::Everything,
            when: RuleWhen::Always,
            targets: vec![RuleTarget::Device(device("phone"))],
            arrival: Arrival::Sound,
        }]);
        hub.directory = household(true);
        let id = report(&mut hub);
        hub.directory = household(false);
        let to_web = hub.device_connected(&device("web"), Timestamp(3), monday);
        assert!(to_web.is_empty());
        let sent = hub.device_connected(&device("phone"), Timestamp(3), monday);
        let [
            Outgoing {
                message: OutgoingMessage::Delivered(delivered),
                ..
            },
        ] = sent.as_slice()
        else {
            panic!("not one delivery: {sent:?}");
        };
        assert_eq!(delivered.notification.feedback_report_key, None);

        // Deleted, it goes from every device: one may have it from before.
        let removed: Vec<String> = hub
            .remove_notification(&id)
            .into_iter()
            .map(|out| out.device.0)
            .collect();
        assert_eq!(removed, ["phone", "web"]);
    }

    #[test]
    fn snooze_until_tomorrow_morning_uses_the_persons_morning() {
        let mut hub = hub();
        hub.set_person_morning(person("ian"), 7 * 60);
        let monday_night = at(Weekday::Monday, 22);
        let (id, _) = hub.post(new_notification(ian(), "email"), Timestamp(1), monday_night);
        // 16:40:40 UTC on the first day. The seconds must not reach the deadline.
        let now = Timestamp(1_000_000 + 40_000);
        hub.act(
            &device("ian-phone"),
            Some(&person("ian")),
            &id,
            NotificationAction::Snooze { until: None },
            now,
            &calendar(),
        )
        .unwrap();
        let next_morning = (24 + 7) * 60 * 60 * 1000;
        assert_eq!(
            hub.notification(&id).unwrap().snoozed_until,
            Some(Timestamp(next_morning))
        );
    }

    #[test]
    fn a_timer_rings_through_quiet_hours_but_a_notification_is_held() {
        let mut hub = hub();
        hub.set_device_quiet(device("ian-phone"), quiet_at_night());
        let mut timer = new_notification(ian(), "timers");
        timer.kind = NotificationKind::Timer;
        let (_, out) = hub.post_to_device(
            timer,
            device("ian-phone"),
            Arrival::Spoken,
            Timestamp(1),
            at(Weekday::Monday, 23),
        );
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0].message, OutgoingMessage::Delivered(_)));
        let (_, out) = hub.post_to_device(
            new_notification(ian(), "email"),
            device("ian-phone"),
            Arrival::Spoken,
            Timestamp(2),
            at(Weekday::Monday, 23),
        );
        assert!(out.is_empty());
    }

    #[test]
    fn quiet_hours_hold_a_delivery_until_they_end() {
        let mut hub = hub();
        hub.set_device_quiet(device("ian-phone"), quiet_at_night());
        let (_, out) = hub.post(
            new_notification(ian(), "email"),
            Timestamp(1),
            at(Weekday::Monday, 23),
        );
        assert!(out.is_empty());
        assert!(hub.tick(Timestamp(2), at(Weekday::Tuesday, 6)).is_empty());
        let out = hub.tick(Timestamp(3), at(Weekday::Tuesday, 8));
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0].message, OutgoingMessage::Delivered(_)));
        assert!(hub.tick(Timestamp(4), at(Weekday::Tuesday, 9)).is_empty());
    }

    #[test]
    fn a_device_that_shows_an_item_gets_it_silently_and_the_delivery_still_comes() {
        let mut hub = hub();
        hub.set_device_quiet(device("ian-phone"), quiet_at_night());
        let mut approval = new_notification(ian(), "assistant");
        approval.kind = NotificationKind::Approval;
        let (id, out) = hub.post(approval, Timestamp(1), at(Weekday::Monday, 23));
        assert!(out.is_empty());
        let out = hub.show_on_device(&id, &device("ian-phone"));
        assert!(matches!(
            &out[..],
            [Outgoing { message: OutgoingMessage::Delivered(sent), .. }]
                if sent.arrival == Arrival::Silent
        ));
        // Another person's device gets nothing of it.
        assert!(hub.show_on_device(&id, &device("sam-laptop")).is_empty());
        assert_eq!(hub.tick(Timestamp(2), at(Weekday::Tuesday, 8)).len(), 1);
    }

    #[test]
    fn a_notification_handed_to_a_person_waits_for_their_quiet_hours() {
        let mut hub = hub();
        hub.device_connected(&device("sam-laptop"), Timestamp(0), at(Weekday::Monday, 12));
        hub.set_person_quiet(person("sam"), quiet_at_night());
        let mut to_sam = rule(RuleWhat::Everything, &[], Arrival::Sound);
        to_sam.targets = vec![RuleTarget::Person(person("sam"))];
        let mut sams = rule(RuleWhat::Everything, &["sam-laptop"], Arrival::Sound);
        sams.owner = NotificationOwner::Person {
            person: person("sam"),
        };
        hub.set_rules(vec![to_sam, sams]);
        let (_, out) = hub.post(
            new_notification(ian(), "email"),
            Timestamp(1),
            at(Weekday::Monday, 23),
        );
        assert!(out.iter().all(|o| o.device != device("sam-laptop")));
        let out = hub.tick(Timestamp(2), at(Weekday::Tuesday, 8));
        assert!(out.iter().any(|o| o.device == device("sam-laptop")
            && matches!(o.message, OutgoingMessage::Delivered(_))));
    }

    #[test]
    fn a_household_notification_waits_for_each_admins_quiet_hours() {
        let mut hub = hub();
        hub.set_person_quiet(person("ian"), quiet_at_night());
        let (_, out) = hub.post(
            new_notification(NotificationOwner::Household, "email"),
            Timestamp(1),
            at(Weekday::Monday, 23),
        );
        assert!(out.is_empty());
        let out = hub.tick(Timestamp(2), at(Weekday::Tuesday, 8));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].device, device("ian-phone"));
        assert!(matches!(out[0].message, OutgoingMessage::Delivered(_)));
    }

    #[test]
    fn a_resend_keeps_its_delivery_id_and_a_new_ring_gets_a_new_one() {
        let mut hub = hub();
        let monday = at(Weekday::Monday, 12);
        let phone = device("ian-phone");
        let delivery_id = |out: &[Outgoing]| {
            out.iter()
                .find_map(|o| match &o.message {
                    OutgoingMessage::Delivered(delivered) if o.device == phone => {
                        Some(delivered.delivery_id.clone())
                    }
                    _ => None,
                })
                .expect("a delivery to the phone")
        };
        let mut ring = new_notification(ian(), "alarm");
        ring.kind = NotificationKind::Timer;
        let (id, out) = hub.post(ring, Timestamp(1), monday);
        let first = delivery_id(&out);

        // The receipt was lost with the socket: the same delivery comes again.
        hub.device_disconnected(&phone);
        let out = hub.device_connected(&phone, Timestamp(2), monday);
        assert_eq!(delivery_id(&out), first);

        // The snooze ends: a new ring, which the old receipt does not clear.
        hub.act(
            &phone,
            Some(&person("ian")),
            &id,
            NotificationAction::Snooze {
                until: Some(Timestamp(1000)),
            },
            Timestamp(3),
            &calendar(),
        )
        .unwrap();
        let again = delivery_id(&hub.tick(Timestamp(1000), monday));
        assert_ne!(again, first);
        assert!(
            !hub.confirm(
                &phone,
                std::slice::from_ref(&first),
                Timestamp(1000),
                monday
            )
            .0
        );
        assert!(hub.confirm(&phone, &[again], Timestamp(1000), monday).0);
        hub.device_disconnected(&phone);
        assert!(
            hub.device_connected(&phone, Timestamp(1001), monday)
                .is_empty()
        );
    }

    #[test]
    fn a_long_catch_up_sent_in_parts_loses_nothing_and_lets_a_ring_go_first() {
        let mut hub = hub();
        let monday = at(Weekday::Monday, 12);
        let phone = device("ian-phone");
        let (gone, _) = hub.post(new_notification(ian(), "email"), Timestamp(1), monday);
        let first = hub.unconfirmed[0].sent.delivery_id.clone();
        assert!(hub.confirm(&phone, &[first], Timestamp(1), monday).0);

        // Offline: more deliveries than may be unconfirmed at once, and a removal.
        hub.device_disconnected(&phone);
        let count = MAX_UNCONFIRMED_PER_DEVICE + 5;
        let mut posted: BTreeSet<NotificationId> = (0..count)
            .map(|_| {
                hub.post(new_notification(ian(), "email"), Timestamp(2), monday)
                    .0
            })
            .collect();
        hub.remove_notification(&gone);
        let sent = |out: &[Outgoing]| -> Vec<(NotificationId, Option<DeliveryId>)> {
            out.iter()
                .filter(|o| o.device == phone)
                .filter_map(|o| match &o.message {
                    OutgoingMessage::Delivered(delivered) => Some((
                        delivered.notification.notification_id.clone(),
                        Some(delivered.delivery_id.clone()),
                    )),
                    // A removal is confirmed too, and sent again until it is.
                    OutgoingMessage::Removed(removed) => Some((
                        removed.notification_id.clone(),
                        Some(removed.delivery_id.clone()),
                    )),
                    _ => None,
                })
                .collect()
        };

        // The first part is sent, and the socket drops before any receipt.
        let part = sent(&hub.device_connected(&phone, Timestamp(3), monday));
        assert_eq!(part.len(), MAX_UNCONFIRMED_PER_DEVICE);

        // An alarm rings at once, past the full window and the queue.
        let mut alarm = new_notification(ian(), "alarm");
        alarm.kind = NotificationKind::Timer;
        let (ring, out) = hub.post(alarm, Timestamp(3), monday);
        let rang = sent(&out);
        assert_eq!(rang.len(), 1);
        assert_eq!(rang[0].0, ring);

        // No receipt on the live connection (the phone could not store
        // them): sent again a minute later, the ring first, with the same ids.
        let again = sent(&hub.tick(Timestamp(3 + RETRY_FIRST_MS), monday));
        assert_eq!(again[..1], rang[..]);
        assert_eq!(again[1..], part[..]);

        // Still no receipt: sent again each time, at most an hour apart, and
        // never let go. After six tries the part no longer takes the phone's
        // places, so the rest goes out too.
        let mut now = 3 + RETRY_FIRST_MS;
        let mut again = Vec::new();
        for _ in 1..TRIES_HOLDING_A_PLACE {
            now += RETRY_LONGEST_MS;
            again = sent(&hub.tick(Timestamp(now), monday));
            assert_eq!(again[1..=part.len()], part[..]);
        }
        assert_eq!(again.len(), 1 + count + 1);
        hub.device_disconnected(&phone);

        // On the next connection all of it comes again, after the ring, and
        // is confirmed.
        let mut out = hub.device_connected(&phone, Timestamp(now + 1), monday);
        assert_eq!(sent(&out)[1..=part.len()], part[..]);
        posted.insert(ring);
        let mut arrived = BTreeSet::new();
        let mut removed = false;
        while !out.is_empty() {
            let ids: Vec<DeliveryId> = sent(&out)
                .into_iter()
                .filter_map(|(id, delivery_id)| {
                    removed |= id == gone;
                    arrived.insert(id);
                    delivery_id
                })
                .collect();
            out = hub.confirm(&phone, &ids, Timestamp(5), monday).1;
        }
        arrived.remove(&gone);
        assert_eq!(arrived, posted);
        assert!(removed, "the removal arrives too");
        assert!(
            hub.unconfirmed.iter().all(|left| left.sent.device != phone)
                && !hub.queues.contains_key(&phone)
        );
    }

    #[test]
    fn an_old_ring_held_by_a_snooze_never_replaces_the_new_ring() {
        let mut hub = hub();
        let monday = at(Weekday::Monday, 12);
        let phone = device("ian-phone");
        let delivery_ids = |out: &[Outgoing]| -> Vec<DeliveryId> {
            out.iter()
                .filter_map(|o| match &o.message {
                    OutgoingMessage::Delivered(delivered) if o.device == phone => {
                        Some(delivered.delivery_id.clone())
                    }
                    _ => None,
                })
                .collect()
        };
        let mut ring = new_notification(ian(), "alarm");
        ring.kind = NotificationKind::Timer;
        let (id, out) = hub.post(ring, Timestamp(1), monday);
        let first = delivery_ids(&out);
        hub.act(
            &phone,
            Some(&person("ian")),
            &id,
            NotificationAction::Snooze {
                until: Some(Timestamp(1000)),
            },
            Timestamp(2),
            &calendar(),
        )
        .unwrap();
        // The receipt was lost; the phone comes back during the snooze, so the
        // first ring waits for the snooze to end.
        hub.device_disconnected(&phone);
        assert!(delivery_ids(&hub.device_connected(&phone, Timestamp(3), monday)).is_empty());

        // The snooze ends: only the new ring is sent, and only it is kept.
        let second = delivery_ids(&hub.tick(Timestamp(1000), monday));
        assert_eq!(second.len(), 1);
        assert_ne!(second, first);
        hub.device_disconnected(&phone);
        let again = delivery_ids(&hub.device_connected(&phone, Timestamp(1001), monday));
        assert_eq!(again, second);

        // Offline through the end of the next snooze: on connect, only the newest.
        hub.act(
            &phone,
            Some(&person("ian")),
            &id,
            NotificationAction::Snooze {
                until: Some(Timestamp(2000)),
            },
            Timestamp(1002),
            &calendar(),
        )
        .unwrap();
        hub.device_disconnected(&phone);
        hub.tick(Timestamp(2000), monday);
        let third = delivery_ids(&hub.device_connected(&phone, Timestamp(2001), monday));
        assert_eq!(third.len(), 1);
        assert_ne!(third, second);

        // Snoozed again and back during the snooze: the third ring waits,
        // remembered. A removal replaces it, and only the removal is sent
        // again until the phone confirms it.
        hub.act(
            &phone,
            Some(&person("ian")),
            &id,
            NotificationAction::Snooze {
                until: Some(Timestamp(3000)),
            },
            Timestamp(2002),
            &calendar(),
        )
        .unwrap();
        hub.device_disconnected(&phone);
        assert!(delivery_ids(&hub.device_connected(&phone, Timestamp(2003), monday)).is_empty());
        hub.device_disconnected(&phone);
        hub.remove_notification(&id);
        let removed: Vec<DeliveryId> = hub
            .device_connected(&phone, Timestamp(2004), monday)
            .into_iter()
            .filter_map(|o| match o.message {
                OutgoingMessage::Removed(removed) if o.device == phone => Some(removed.delivery_id),
                OutgoingMessage::Delivered(_) | OutgoingMessage::Changed(_)
                    if o.device == phone =>
                {
                    panic!("only the removal is sent again")
                }
                _ => None,
            })
            .collect();
        assert_eq!(removed.len(), 1);
        assert!(hub.confirm(&phone, &removed, Timestamp(2004), monday).0);
        hub.device_disconnected(&phone);
        assert!(
            hub.device_connected(&phone, Timestamp(2005), monday)
                .iter()
                .all(|o| o.device != phone)
        );
    }

    #[test]
    fn snooze_returns_on_tick() {
        let mut hub = hub();
        let monday = at(Weekday::Monday, 12);
        let (id, _) = hub.post(new_notification(ian(), "email"), Timestamp(1), monday);
        let ian_id = person("ian");
        hub.act(
            &device("ian-phone"),
            Some(&ian_id),
            &id,
            NotificationAction::Move {
                section: Section::Settled,
            },
            Timestamp(2),
            &calendar(),
        )
        .unwrap();
        hub.act(
            &device("ian-phone"),
            Some(&ian_id),
            &id,
            NotificationAction::Snooze {
                until: Some(Timestamp(1000)),
            },
            Timestamp(3),
            &calendar(),
        )
        .unwrap();
        assert!(hub.list_for(&ian(), Some(&ian_id)).is_empty());
        // Changed goes to both of Ian's devices.
        let out = hub.tick(Timestamp(1000), monday);
        assert_eq!(out.len(), 2);
        assert!(
            out.iter()
                .all(|o| matches!(o.message, OutgoingMessage::Changed(_)))
        );
        let list = hub.list_for(&ian(), Some(&ian_id));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].section, Section::NeedsAttention);

        // Answering a snoozed notification ends the snooze for good.
        hub.act(
            &device("ian-phone"),
            Some(&ian_id),
            &id,
            NotificationAction::Snooze {
                until: Some(Timestamp(2000)),
            },
            Timestamp(1001),
            &calendar(),
        )
        .unwrap();
        hub.act(
            &device("ian-desktop"),
            Some(&ian_id),
            &id,
            NotificationAction::Reply {
                text: "done".to_owned(),
            },
            Timestamp(1002),
            &calendar(),
        )
        .unwrap();
        hub.tick(Timestamp(2000), monday);
        assert_eq!(hub.notification(&id).unwrap().section, Section::Settled);
    }

    #[test]
    fn a_follower_with_a_pending_delivery_still_learns_it_was_settled() {
        let mut hub = hub();
        hub.set_rules(vec![rule(
            RuleWhat::Everything,
            &["ian-desktop"],
            Arrival::Sound,
        )]);
        hub.device_disconnected(&device("ian-desktop"));
        let monday = at(Weekday::Monday, 12);
        let (id, out) = hub.post(new_notification(ian(), "email"), Timestamp(1), monday);
        assert!(out.is_empty());
        hub.act(
            &device("ian-phone"),
            Some(&person("ian")),
            &id,
            NotificationAction::Acknowledge,
            Timestamp(2),
            &calendar(),
        )
        .unwrap();
        let out = hub.device_connected(&device("ian-desktop"), Timestamp(3), monday);
        assert_eq!(out.len(), 1);
        let OutgoingMessage::Changed(changed) = &out[0].message else {
            panic!("expected a change");
        };
        assert_eq!(changed.notification.section, Section::Settled);
    }

    #[test]
    fn a_held_delivery_does_not_let_a_change_reach_a_household_device() {
        let mut hub = hub();
        hub.set_rules(vec![rule(
            RuleWhat::Everything,
            &["tablet"],
            Arrival::Sound,
        )]);
        hub.set_device_quiet(device("tablet"), quiet_at_night());
        hub.device_disconnected(&device("tablet"));
        let (id, _) = hub.post(
            new_notification(ian(), "email"),
            Timestamp(1),
            at(Weekday::Monday, 21),
        );
        let out = hub.device_connected(&device("tablet"), Timestamp(2), at(Weekday::Monday, 23));
        assert!(out.is_empty());
        let out = hub
            .act(
                &device("ian-phone"),
                Some(&person("ian")),
                &id,
                NotificationAction::Open,
                Timestamp(3),
                &calendar(),
            )
            .unwrap();
        assert!(out.iter().all(|o| o.device != device("tablet")));
    }

    #[test]
    fn household_device_gets_only_who_it_is_for() {
        let mut hub = hub();
        let mut forwarded = new_notification(ian(), "assistant");
        forwarded.forwarded_from = Some(ForwardOrigin {
            device: device("ian-desktop"),
            application: "chat".to_owned(),
            source_key: "k".to_owned(),
            can_reply: false,
            undelivered_reply: None,
        });
        forwarded.timer_ring = Some(TimerRingRef {
            timer_id: heem_protocol::ids::TimerId("t1".to_owned()),
            due_at: Timestamp(5),
        });
        let (id, out) = hub.post_to_device(
            forwarded,
            device("tablet"),
            Arrival::Spoken,
            Timestamp(1),
            at(Weekday::Monday, 12),
        );
        let OutgoingMessage::Delivered(delivered) = &out[0].message else {
            panic!("expected a delivery");
        };
        assert!(delivered.owner_only);
        assert!(delivered.notification.title.is_empty());
        assert!(delivered.notification.body.is_empty());
        assert!(delivered.notification.forwarded_from.is_none());
        assert!(delivered.notification.source_name.is_empty());
        assert!(delivered.notification.timer_ring.is_none());
        assert_eq!(delivered.notification.owner, ian());
        // The stored notification keeps its text.
        assert_eq!(hub.notification(&id).unwrap().title, "Title");
        // The household device may not act on a personal notification.
        assert_eq!(
            hub.act(
                &device("tablet"),
                None,
                &id,
                NotificationAction::Open,
                Timestamp(2),
                &calendar()
            ),
            Err(NotificationError::NotAllowed)
        );
        // A reply on the phone does not reach the tablet.
        let out = hub
            .act(
                &device("ian-phone"),
                Some(&person("ian")),
                &id,
                NotificationAction::Reply {
                    text: "secret".to_owned(),
                },
                Timestamp(3),
                &calendar(),
            )
            .unwrap();
        let changed: Vec<&NotificationChanged> = out
            .iter()
            .filter(|o| o.device == device("tablet"))
            .filter_map(|o| match &o.message {
                OutgoingMessage::Changed(changed) => Some(changed),
                _ => None,
            })
            .collect();
        assert_eq!(changed.len(), 1);
        assert!(changed[0].notification.answer_text.is_none());
        assert!(changed[0].notification.forwarded_from.is_none());
        assert!(changed[0].notification.seen_by.is_empty());

        // A personal approval is not sent to a household device at all.
        let mut approval = new_notification(ian(), "assistant");
        approval.kind = NotificationKind::Approval;
        let (_, out) = hub.post_to_device(
            approval,
            device("tablet"),
            Arrival::Spoken,
            Timestamp(4),
            at(Weekday::Monday, 12),
        );
        assert!(out.is_empty());
    }

    #[test]
    fn a_household_device_never_gets_a_report_also_when_a_rule_names_it() {
        let mut hub = hub();
        let monday = at(Weekday::Monday, 12);
        let tablet = device("tablet");
        let reached = |out: &[Outgoing]| {
            let mut names: Vec<String> = out.iter().map(|out| out.device.0.clone()).collect();
            names.sort();
            names
        };
        // Next to another device the rule still decides alone. With only household
        // devices it does not count for a report: the admins get it as with no rule.
        for (targets, plain_reaches, report_reaches) in [
            (
                &["ian-desktop", "tablet"][..],
                &["ian-desktop", "tablet"][..],
                &["ian-desktop"][..],
            ),
            (&["tablet"], &["tablet"], &["ian-desktop", "ian-phone"]),
        ] {
            let mut by_rule = rule(RuleWhat::Everything, targets, Arrival::Spoken);
            by_rule.owner = NotificationOwner::Household;
            hub.set_rules(vec![by_rule]);

            let plain = new_notification(NotificationOwner::Household, "email");
            let (_, out) = hub.post(plain, Timestamp(1), monday);
            assert_eq!(reached(&out), plain_reaches);

            let mut report = new_notification(NotificationOwner::Household, "Feedback");
            report.feedback_report_key = Some("r1".to_owned());
            report.also_to_desktops = true;
            let (id, out) = hub.post(report, Timestamp(2), monday);
            assert_eq!(reached(&out), report_reaches);
            assert!(hub.to_speak(&id, &tablet, Timestamp(2)).is_none());
            assert!(hub.show_on_device(&id, &tablet).is_empty());
            assert!(!reached(&hub.tell_changed(&id)).contains(&tablet.0));
        }
    }

    #[test]
    fn a_household_device_its_person_allowed_says_more_but_never_an_approval() {
        let directory = MemoryDirectory::new()
            .add_person(person("ian"), "Ian", true)
            .add_device(device("tablet"), "Tablet", None, false)
            .allow_more(device("tablet"), person("ian"));
        let mut hub = NotificationHub::new(Arc::new(directory), Box::new(|| "n".to_owned()));
        let noon = at(Weekday::Monday, 12);
        hub.device_connected(&device("tablet"), Timestamp(0), noon);
        let to_tablet = |hub: &mut NotificationHub, new| {
            hub.post_to_device(new, device("tablet"), Arrival::Spoken, Timestamp(1), noon)
        };
        let mut approval = new_notification(ian(), "assistant");
        approval.kind = NotificationKind::Approval;
        assert!(to_tablet(&mut hub, approval).1.is_empty());
        // Nor a message of an application, or an email with a login code.
        let mut message = new_notification(ian(), "chat");
        message.forwarded_from = Some(ForwardOrigin {
            device: device("ian-desktop"),
            application: "chat".to_owned(),
            source_key: "k".to_owned(),
            can_reply: false,
            undelivered_reply: None,
        });
        let mut code = new_notification(ian(), "email");
        code.has_login_code = true;
        for private in [message, code] {
            let (_, out) = to_tablet(&mut hub, private);
            assert!(matches!(&out[0].message, OutgoingMessage::Delivered(sent)
                if sent.owner_only && sent.notification.body.is_empty()));
        }

        let (id, out) = to_tablet(&mut hub, new_notification(ian(), "email"));
        let OutgoingMessage::Delivered(delivered) = &out[0].message else {
            panic!("expected a delivery");
        };
        assert!(!delivered.owner_only);
        assert_eq!(delivered.notification.title, "Title");
        assert_eq!(delivered.arrival, Arrival::Spoken);
        assert!(
            hub.to_speak(&id, &device("tablet"), Timestamp(2))
                .is_some_and(|spoken| spoken.on_household_device && !spoken.owner_only)
        );

        // Sent again, because the device was away: it sounds and is not spoken twice.
        hub.device_disconnected(&device("tablet"));
        let out = hub.device_connected(&device("tablet"), Timestamp(3), noon);
        assert!(matches!(&out[0].message, OutgoingMessage::Delivered(again)
            if again.arrival == Arrival::Sound));

        // One whose text may hold a login code only says who it is for.
        hub.note_may_hold_code(&id);
        let said = hub.to_speak(&id, &device("tablet"), Timestamp(4)).unwrap();
        assert!(said.owner_only && said.copy.title.is_empty());
    }

    #[test]
    fn a_household_device_that_may_not_say_more_any_longer_loses_the_text_it_has() {
        let household = || {
            MemoryDirectory::new()
                .add_person(person("ian"), "Ian", true)
                .add_person(person("sam"), "Sam", false)
                .add_device(device("ian-phone"), "Phone", Some(person("ian")), true)
                .add_device(device("tablet"), "Tablet", None, false)
        };
        let allowed = household().allow_more(device("tablet"), person("ian"));
        let mut hub = NotificationHub::new(Arc::new(allowed), Box::new(|| "n".to_owned()));
        let noon = at(Weekday::Monday, 12);
        for name in ["tablet", "ian-phone"] {
            hub.device_connected(&device(name), Timestamp(0), noon);
        }
        let new = new_notification(ian(), "email");
        hub.post_to_device(new, device("tablet"), Arrival::Sound, Timestamp(1), noon);

        // The same hub, now that Ian no longer allows it.
        let mut hub = NotificationHub::restore(
            Arc::new(household()),
            Box::new(|| "m".to_owned()),
            hub.export(),
        );
        for name in ["tablet", "ian-phone"] {
            hub.device_connected(&device(name), Timestamp(2), noon);
        }
        assert!(
            hub.say_more_changed(&person("sam"), Timestamp(3))
                .is_empty()
        );
        let out = hub.say_more_changed(&person("ian"), Timestamp(3));
        assert_eq!(out.len(), 1, "only the household device: {out:?}");
        assert_eq!(out[0].device, device("tablet"));
        assert!(matches!(&out[0].message, OutgoingMessage::Changed(changed)
            if changed.notification.title.is_empty() && changed.notification.body.is_empty()));
    }

    #[test]
    fn a_household_device_that_may_say_more_never_gets_the_answer() {
        let directory = MemoryDirectory::new()
            .add_person(person("ian"), "Ian", true)
            .add_device(device("ian-phone"), "Phone", Some(person("ian")), true)
            .add_device(device("tablet"), "Tablet", None, false)
            .allow_more(device("tablet"), person("ian"));
        let mut hub = NotificationHub::new(Arc::new(directory), Box::new(|| "n".to_owned()));
        let noon = at(Weekday::Monday, 12);
        hub.device_connected(&device("tablet"), Timestamp(0), noon);
        let new = new_notification(ian(), "email");
        let (id, _) = hub.post_to_device(new, device("tablet"), Arrival::Sound, Timestamp(1), noon);
        let to_tablet = |out: Vec<Outgoing>| {
            out.into_iter()
                .find_map(|outgoing| match outgoing.message {
                    OutgoingMessage::Changed(changed) if outgoing.device == device("tablet") => {
                        Some(changed.notification)
                    }
                    _ => None,
                })
                .expect("a change for the tablet")
        };
        hub.set_reply_may_have_gone_out(&id, true);
        let shown = to_tablet(hub.tell_changed(&id));
        assert_eq!(shown.title, "Title");
        assert!(!shown.reply_may_have_gone_out);

        let answer = NotificationAction::Reply {
            text: "Mine alone".to_owned(),
        };
        let phone = device("ian-phone");
        let ian = person("ian");
        let out = hub
            .act(&phone, Some(&ian), &id, answer, Timestamp(2), &calendar())
            .unwrap();
        let shown = to_tablet(out);
        assert_eq!(shown.title, "Title");
        assert_eq!(shown.answer_text, None);
    }

    #[test]
    fn a_settled_one_is_found_by_the_time_it_was_settled() {
        let mut hub = hub();
        let noon = at(Weekday::Monday, 12);
        let (id, _) = hub.post(new_notification(ian(), "email"), Timestamp(1), noon);
        assert!(hub.settled_until(Timestamp(1_000)).is_empty());
        let mut act = |action, now| {
            let phone = device("ian-phone");
            hub.act(
                &phone,
                Some(&person("ian")),
                &id,
                action,
                Timestamp(now),
                &calendar(),
            )
            .unwrap();
        };
        act(NotificationAction::Acknowledge, 50);
        // Opened later: the time it was settled stays.
        act(NotificationAction::Open, 90);
        assert!(hub.settled_until(Timestamp(49)).is_empty());
        assert_eq!(
            hub.settled_until(Timestamp(50))[0].settled_at,
            Some(Timestamp(50))
        );
    }

    #[test]
    fn an_approval_alerts_on_a_tablet_of_their_own_when_there_is_no_phone() {
        let directory = MemoryDirectory::new()
            .add_person(person("ian"), "Ian", false)
            .add_person(person("sam"), "Sam", false)
            .add_device(device("ian-tablet"), "Tablet", Some(person("ian")), false)
            // Switched off: the tablet is the one at hand.
            .add_desktop(device("ian-desktop"), "Desktop", person("ian"))
            .add_device(device("sam-tablet"), "Tablet", Some(person("sam")), false)
            .add_device(device("sam-phone"), "Phone", Some(person("sam")), true)
            .add_device(device("hall"), "Hall", None, false);
        let mut hub = NotificationHub::new(Arc::new(directory), Box::new(|| "n".to_owned()));
        let noon = at(Weekday::Monday, 12);
        for name in ["ian-tablet", "sam-tablet", "sam-phone", "hall"] {
            hub.device_connected(&device(name), Timestamp(0), noon);
        }
        let mut alerted = |who: &str| -> Vec<DeviceId> {
            let owner = NotificationOwner::Person {
                person: person(who),
            };
            let mut approval = new_notification(owner, "assistant");
            approval.kind = NotificationKind::Approval;
            approval.needs_answer = true;
            approval.also_to_desktops = true;
            let (_, out) = hub.post(approval, Timestamp(1), noon);
            out.into_iter().map(|sent| sent.device).collect()
        };
        assert_eq!(alerted("ian"), vec![device("ian-tablet")]);
        assert_eq!(alerted("sam"), vec![device("sam-phone")]);
    }

    #[test]
    fn a_queued_delivery_is_held_when_the_device_reconnects_in_quiet_hours() {
        let mut hub = hub();
        hub.set_device_quiet(device("ian-phone"), quiet_at_night());
        hub.device_disconnected(&device("ian-phone"));
        let (_, out) = hub.post(
            new_notification(ian(), "email"),
            Timestamp(1),
            at(Weekday::Monday, 21),
        );
        assert!(out.is_empty());
        let out = hub.device_connected(&device("ian-phone"), Timestamp(2), at(Weekday::Monday, 23));
        assert!(out.is_empty());
        let out = hub.tick(Timestamp(3), at(Weekday::Tuesday, 8));
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0].message, OutgoingMessage::Delivered(_)));
    }

    #[test]
    fn a_held_delivery_waits_while_the_notification_is_snoozed() {
        let mut hub = hub();
        hub.set_device_quiet(device("ian-phone"), quiet_at_night());
        let (id, _) = hub.post(
            new_notification(ian(), "email"),
            Timestamp(1),
            at(Weekday::Monday, 23),
        );
        hub.act(
            &device("ian-desktop"),
            Some(&person("ian")),
            &id,
            NotificationAction::Snooze {
                until: Some(Timestamp(10_000)),
            },
            Timestamp(2),
            &calendar(),
        )
        .unwrap();
        // Quiet hours are over, but the snooze is not.
        assert!(
            hub.tick(Timestamp(5000), at(Weekday::Tuesday, 8))
                .is_empty()
        );
        let out = hub.tick(Timestamp(10_000), at(Weekday::Tuesday, 8));
        assert!(
            out.iter()
                .any(|o| matches!(o.message, OutgoingMessage::Delivered(_)))
        );
    }

    #[test]
    fn a_notice_of_a_list_reaches_only_its_owners_own_devices() {
        let mut hub = hub();
        let mut handing_on = rule(
            RuleWhat::Everything,
            &["tablet", "sam-laptop"],
            Arrival::Sound,
        );
        handing_on.targets.push(RuleTarget::Person(person("sam")));
        hub.set_rules(vec![handing_on]);
        let mut notice = new_notification(ian(), "assistant");
        notice.list_ref = Some(ListRef {
            list_id: heem_protocol::ids::ListId("gifts".to_owned()),
        });
        let (id, out) = hub.post(notice, Timestamp(1), at(Weekday::Monday, 12));
        let reached: Vec<_> = out.into_iter().map(|sent| sent.device).collect();
        assert_eq!(reached, [device("ian-phone")]);
        assert!(hub.show_on_device(&id, &device("tablet")).is_empty());
    }

    #[test]
    fn a_change_on_one_device_reaches_the_owners_other_devices() {
        let mut hub = hub();
        let (id, out) = hub.post(
            new_notification(ian(), "email"),
            Timestamp(1),
            at(Weekday::Monday, 12),
        );
        assert_eq!(out.len(), 1);
        let out = hub
            .act(
                &device("ian-phone"),
                Some(&person("ian")),
                &id,
                NotificationAction::Open,
                Timestamp(2),
                &calendar(),
            )
            .unwrap();
        assert!(out.iter().any(|o| o.device == device("ian-desktop")
            && matches!(o.message, OutgoingMessage::Changed(_))));
    }
}
