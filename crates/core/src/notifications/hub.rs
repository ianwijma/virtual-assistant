//! The notification hub: the state machine behind every notification.
//!
//! One hub lives in the server, in memory. It never sends anything itself.
//! Each method returns the messages to send ([`Outgoing`]), only for devices
//! that are connected. A message for an offline device is queued, and
//! returned by [`NotificationHub::device_connected`].

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{
    Arrival, ForwardOrigin, Notification, NotificationAction, NotificationChanged,
    NotificationDelivered, NotificationForwarded, NotificationId, NotificationKind,
    NotificationOwner, NotificationRemoved, Section, SourceActionRequested, SourceRequest,
};

use super::directory::Directory;
use super::routing::{RoutingRule, route};
use super::schedule::{LocalTime, WeeklySchedule};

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

impl OutgoingMessage {
    fn notification_id(&self) -> &NotificationId {
        match self {
            OutgoingMessage::Delivered(message) => &message.notification.notification_id,
            OutgoingMessage::Changed(message) => &message.notification.notification_id,
            OutgoingMessage::Removed(message) => &message.notification_id,
            OutgoingMessage::SourceAction(message) => &message.notification_id,
        }
    }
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
    /// The notification was not forwarded, so it has no source.
    NoSource,
}

impl std::fmt::Display for NotificationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            NotificationError::NotFound => "no such notification",
            NotificationError::NotAllowed => "not allowed to act on this notification",
            NotificationError::NeedsAnswer => "this notification needs an answer",
            NotificationError::NoSource => "this notification has no source device",
        })
    }
}

impl std::error::Error for NotificationError {}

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
}

struct Stored {
    notification: Notification,
    delivered_to: BTreeSet<DeviceId>,
}

struct Held {
    notification_id: NotificationId,
    device: DeviceId,
    arrival: Arrival,
}

/// The state machine behind every notification.
pub struct NotificationHub {
    directory: Arc<dyn Directory>,
    next_id: Box<dyn FnMut() -> String + Send>,
    notifications: BTreeMap<NotificationId, Stored>,
    connected: BTreeSet<DeviceId>,
    queues: BTreeMap<DeviceId, Vec<OutgoingMessage>>,
    held: Vec<Held>,
    rules: Vec<RoutingRule>,
    person_quiet: BTreeMap<PersonId, WeeklySchedule>,
    device_quiet: BTreeMap<DeviceId, WeeklySchedule>,
    morning_minutes: BTreeMap<PersonId, u16>,
    latest_now: Timestamp,
}

/// The morning time of a person who has not set one: 08:00.
const DEFAULT_MORNING_MINUTE: u16 = 8 * 60;

/// The moment of the next morning, for "snooze until tomorrow morning".
///
/// That is the next calendar day at `morning_minute`, local time. It works in
/// whole minutes (`at` has no seconds, so the seconds into the minute are
/// ignored), and daylight saving time is not handled: a day is always 24 hours.
fn tomorrow_morning(now: Timestamp, at: LocalTime, morning_minute: u16) -> Timestamp {
    let minutes = i64::from(1440 - at.minute_of_day) + i64::from(morning_minute);
    Timestamp(now.0 + minutes * 60_000)
}

impl NotificationHub {
    /// A hub with no notifications. `next_id` makes the id of each new one.
    pub fn new(directory: Arc<dyn Directory>, next_id: Box<dyn FnMut() -> String + Send>) -> Self {
        Self {
            directory,
            next_id,
            notifications: BTreeMap::new(),
            connected: BTreeSet::new(),
            queues: BTreeMap::new(),
            held: Vec::new(),
            rules: Vec::new(),
            person_quiet: BTreeMap::new(),
            device_quiet: BTreeMap::new(),
            morning_minutes: BTreeMap::new(),
            latest_now: Timestamp(0),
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
        self.latest_now = now;
        let arrival_override = new.arrival_override;
        let origin_device = new
            .forwarded_from
            .as_ref()
            .map(|origin| origin.device.clone());
        let id = self.create(new, now);
        let notification = self.notifications[&id].notification.clone();
        let routes = route(&notification, &self.rules, self.directory.as_ref(), at);
        let mut out = Vec::new();
        for (device, arrival) in routes {
            // The device it came from already showed it.
            if origin_device.as_ref() == Some(&device) {
                continue;
            }
            self.deliver(
                &id,
                device,
                arrival_override.unwrap_or(arrival),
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
        self.deliver(&id, device, arrival, at, &mut out);
        (id, out)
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
            }),
            arrival_override: None,
        };
        self.post(new, now, at)
    }

    /// Do what a person asked with a notification.
    ///
    /// `person` is who is signed in on `device`, if anyone. A notification of
    /// the household may be acted on by anyone, a personal one only by its owner.
    /// `at` is the local time of `now`, for a snooze until tomorrow morning.
    pub fn act(
        &mut self,
        _device: &DeviceId,
        person: Option<&PersonId>,
        id: &NotificationId,
        action: NotificationAction,
        now: Timestamp,
        at: LocalTime,
    ) -> Result<Vec<Outgoing>, NotificationError> {
        self.latest_now = now;
        let stored = self
            .notifications
            .get(id)
            .ok_or(NotificationError::NotFound)?;
        let allowed = match &stored.notification.owner {
            NotificationOwner::Household => true,
            NotificationOwner::Person { person: owner } => person == Some(owner),
        };
        if !allowed {
            return Err(NotificationError::NotAllowed);
        }
        let needs_answer = stored.notification.needs_answer;
        let forwarded = stored.notification.forwarded_from.is_some();
        let mut out = Vec::new();
        match action {
            NotificationAction::Open => self.mark_seen(id, person),
            NotificationAction::Acknowledge => {
                if needs_answer {
                    return Err(NotificationError::NeedsAnswer);
                }
                self.edit(id, |n| n.section = Section::Settled);
                self.mark_seen(id, person);
            }
            NotificationAction::Reply { text } => {
                self.mark_seen(id, person);
                self.edit(id, |n| {
                    n.answer_text = Some(text.clone());
                    n.section = Section::Settled;
                });
                if forwarded {
                    self.send_source_action(id, SourceRequest::Reply { text }, &mut out);
                }
            }
            NotificationAction::OpenOnSource => {
                if !forwarded {
                    return Err(NotificationError::NoSource);
                }
                self.mark_seen(id, person);
                self.send_source_action(id, SourceRequest::Open, &mut out);
            }
            NotificationAction::Snooze { until } => {
                let until = until.unwrap_or_else(|| {
                    let morning = person
                        .and_then(|person| self.morning_minutes.get(person))
                        .copied()
                        .unwrap_or(DEFAULT_MORNING_MINUTE);
                    tomorrow_morning(now, at, morning)
                });
                self.edit(id, |n| n.snoozed_until = Some(until));
            }
            NotificationAction::Delete => {
                self.remove(id, &mut out);
                return Ok(out);
            }
            NotificationAction::Move { section } => self.edit(id, |n| n.section = section),
        }
        self.notify_changed(id, &mut out);
        Ok(out)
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
        }
        for held in std::mem::take(&mut self.held) {
            let owner = self
                .notifications
                .get(&held.notification_id)
                .map(|stored| stored.notification.owner.clone());
            match owner {
                None => {}
                Some(owner) if self.hold_back(&held.device, &owner, at) => self.held.push(held),
                Some(_) => {
                    self.send_delivered(&held.notification_id, held.device, held.arrival, &mut out)
                }
            }
        }
        out
    }

    /// A device connected. Returns what was waiting for it.
    pub fn device_connected(&mut self, device: &DeviceId) -> Vec<Outgoing> {
        self.connected.insert(device.clone());
        let mut out = Vec::new();
        let mut sent_to_source = Vec::new();
        for message in self.queues.remove(device).unwrap_or_default() {
            if let OutgoingMessage::SourceAction(action) = &message {
                sent_to_source.push(action.notification_id.clone());
            }
            out.push(Outgoing {
                device: device.clone(),
                message,
            });
        }
        for id in sent_to_source {
            let waiting = self
                .notifications
                .get(&id)
                .is_some_and(|stored| stored.notification.waiting_for_source);
            if waiting {
                self.edit(&id, |n| n.waiting_for_source = false);
                self.notify_changed(&id, &mut out);
            }
        }
        out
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

    /// The notifications of an owner, for the list.
    ///
    /// Ordered by section, then those that need an answer, then newest first.
    /// Snoozed ones are left out until their time has come.
    pub fn list_for(&self, owner: &NotificationOwner) -> Vec<Notification> {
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
                .then(b.needs_answer.cmp(&a.needs_answer))
                .then(b.arrived_at.cmp(&a.arrived_at))
        });
        list
    }

    /// Whether a delivery waits. Quiet hours of the device or of the owner
    /// hold it back until they end. Kept in one place so it is easy to change.
    fn hold_back(&self, device: &DeviceId, owner: &NotificationOwner, at: LocalTime) -> bool {
        let device_quiet = self
            .device_quiet
            .get(device)
            .is_some_and(|schedule| schedule.contains(at));
        let owner_quiet = match owner {
            NotificationOwner::Person { person } => self
                .person_quiet
                .get(person)
                .is_some_and(|schedule| schedule.contains(at)),
            NotificationOwner::Household => false,
        };
        device_quiet || owner_quiet
    }

    fn create(&mut self, new: NewNotification, now: Timestamp) -> NotificationId {
        let id = NotificationId((self.next_id)());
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
        };
        self.notifications.insert(
            id.clone(),
            Stored {
                notification,
                delivered_to: BTreeSet::new(),
            },
        );
        id
    }

    fn edit(&mut self, id: &NotificationId, change: impl FnOnce(&mut Notification)) {
        if let Some(stored) = self.notifications.get_mut(id) {
            change(&mut stored.notification);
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

    /// The copy of a notification a device may see. A household device only
    /// learns who a personal notification is for.
    fn copy_for(&self, mut notification: Notification, device: &DeviceId) -> (Notification, bool) {
        let owner_only = matches!(notification.owner, NotificationOwner::Person { .. })
            && self.directory.is_household_device(device);
        if owner_only {
            notification.title.clear();
            notification.body.clear();
        }
        (notification, owner_only)
    }

    fn deliver(
        &mut self,
        id: &NotificationId,
        device: DeviceId,
        arrival: Arrival,
        at: LocalTime,
        out: &mut Vec<Outgoing>,
    ) {
        let Some(stored) = self.notifications.get(id) else {
            return;
        };
        if self.hold_back(&device, &stored.notification.owner, at) {
            self.held.push(Held {
                notification_id: id.clone(),
                device,
                arrival,
            });
        } else {
            self.send_delivered(id, device, arrival, out);
        }
    }

    fn send_delivered(
        &mut self,
        id: &NotificationId,
        device: DeviceId,
        arrival: Arrival,
        out: &mut Vec<Outgoing>,
    ) {
        let Some(stored) = self.notifications.get_mut(id) else {
            return;
        };
        stored.delivered_to.insert(device.clone());
        let notification = stored.notification.clone();
        let (notification, owner_only) = self.copy_for(notification, &device);
        let message = OutgoingMessage::Delivered(NotificationDelivered {
            notification,
            arrival,
            owner_only,
        });
        self.emit(device, message, out);
    }

    /// Send Changed to every device that has it, and to the device it came from.
    fn notify_changed(&mut self, id: &NotificationId, out: &mut Vec<Outgoing>) {
        let Some(stored) = self.notifications.get(id) else {
            return;
        };
        let mut devices = stored.delivered_to.clone();
        if let Some(origin) = &stored.notification.forwarded_from {
            devices.insert(origin.device.clone());
        }
        let notification = stored.notification.clone();
        for device in devices {
            let (notification, _) = self.copy_for(notification.clone(), &device);
            let message = OutgoingMessage::Changed(NotificationChanged { notification });
            self.emit(device, message, out);
        }
    }

    fn remove(&mut self, id: &NotificationId, out: &mut Vec<Outgoing>) {
        let Some(stored) = self.notifications.remove(id) else {
            return;
        };
        self.held.retain(|held| &held.notification_id != id);
        for device in stored.delivered_to {
            let message = OutgoingMessage::Removed(NotificationRemoved {
                notification_id: id.clone(),
            });
            self.emit(device, message, out);
        }
    }

    fn send_source_action(
        &mut self,
        id: &NotificationId,
        request: SourceRequest,
        out: &mut Vec<Outgoing>,
    ) {
        let Some(origin) = self
            .notifications
            .get(id)
            .and_then(|stored| stored.notification.forwarded_from.clone())
        else {
            return;
        };
        if !self.connected.contains(&origin.device) {
            self.edit(id, |n| n.waiting_for_source = true);
        }
        let message = OutgoingMessage::SourceAction(SourceActionRequested {
            notification_id: id.clone(),
            application: origin.application,
            source_key: origin.source_key,
            request,
        });
        self.emit(origin.device, message, out);
    }

    /// Hand a message out when the device is connected, queue it when not.
    /// A queued message makes older queued copies of the same notification stale.
    fn emit(&mut self, device: DeviceId, message: OutgoingMessage, out: &mut Vec<Outgoing>) {
        if self.connected.contains(&device) {
            out.push(Outgoing { device, message });
            return;
        }
        let queue = self.queues.entry(device).or_default();
        match &message {
            OutgoingMessage::Changed(_) => queue.retain(|queued| {
                !(matches!(queued, OutgoingMessage::Changed(_))
                    && queued.notification_id() == message.notification_id())
            }),
            OutgoingMessage::Removed(_) => queue.retain(|queued| {
                !(matches!(
                    queued,
                    OutgoingMessage::Changed(_) | OutgoingMessage::Delivered(_)
                ) && queued.notification_id() == message.notification_id())
            }),
            _ => {}
        }
        queue.push(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::directory::MemoryDirectory;
    use crate::notifications::routing::{RuleTarget, RuleWhat, RuleWhen};
    use crate::notifications::schedule::{Weekday, WeeklyWindow};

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
            .add_device(device("ian-desktop"), "Desktop", Some(person("ian")), false)
            .add_device(device("tablet"), "Tablet", None, false);
        let mut count = 0;
        let mut hub = NotificationHub::new(
            Arc::new(directory),
            Box::new(move || {
                count += 1;
                format!("n{count}")
            }),
        );
        for name in ["ian-phone", "ian-desktop", "tablet"] {
            hub.device_connected(&device(name));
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
    }

    #[test]
    fn snooze_until_tomorrow_morning_uses_the_persons_morning() {
        let mut hub = hub();
        hub.set_person_morning(person("ian"), 7 * 60);
        let monday_night = at(Weekday::Monday, 22);
        let (id, _) = hub.post(new_notification(ian(), "email"), Timestamp(1), monday_night);
        let now = Timestamp(1_000_000);
        hub.act(
            &device("ian-phone"),
            Some(&person("ian")),
            &id,
            NotificationAction::Snooze { until: None },
            now,
            monday_night,
        )
        .unwrap();
        let nine_hours = 9 * 60 * 60 * 1000;
        assert_eq!(
            hub.notification(&id).unwrap().snoozed_until,
            Some(Timestamp(now.0 + nine_hours))
        );
    }

    #[test]
    fn quiet_hours_hold_a_delivery_until_they_end() {
        let mut hub = hub();
        hub.set_device_quiet(
            device("ian-phone"),
            WeeklySchedule {
                windows: vec![WeeklyWindow {
                    weekdays: vec![Weekday::Monday],
                    start_minute: 22 * 60,
                    end_minute: 7 * 60,
                }],
            },
        );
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
            monday,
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
            monday,
        )
        .unwrap();
        assert!(hub.list_for(&ian()).is_empty());
        let out = hub.tick(Timestamp(1000), monday);
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0].message, OutgoingMessage::Changed(_)));
        let list = hub.list_for(&ian());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].section, Section::NeedsAttention);
    }

    #[test]
    fn household_device_gets_only_who_it_is_for() {
        let mut hub = hub();
        let (id, out) = hub.post_to_device(
            new_notification(ian(), "assistant"),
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
                at(Weekday::Monday, 12)
            ),
            Err(NotificationError::NotAllowed)
        );
    }
}
