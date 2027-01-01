//! The notification service: the hub, joined to the clock, the directory and the devices.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use heem_core::notifications::{
    Directory, LocalCalendar, NewNotification, NotificationHub, NotificationSender, Outgoing,
    OutgoingMessage, RoutingRule, SendRequest, SendTarget, WeeklySchedule, device_meant,
    person_meant,
};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::Actor;
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{
    ApprovalView, Arrival, DeliveryId, Notification, NotificationActed, NotificationAction,
    NotificationForwarded, NotificationId, NotificationKind, NotificationOwner,
    NotificationSourceClosed, NotificationSourceStarted, NotificationsConfirmed,
    NotificationsReceived, Section, SourceActionEnded, SourceActionOutcome,
};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};

use super::speech::SpeechQueues;
use super::store::{SqliteNotificationStore, keep_in_history, remove_from_history};
use crate::db::Database;
use crate::enrolment::{WrongMatchReportId, delete_snippet};
use crate::identity::secrets::new_id;

/// After how many days a settled notification leaves Notifications, when the household has
/// not set it: a month.
pub const DEFAULT_SETTLED_KEPT_DAYS: u32 = 30;

const DAY_MS: i64 = 24 * 60 * 60_000;

/// The source of the notifications of new emails, also for the notification rules.
pub const EMAIL_SOURCE: &str = "email";

/// Whether it is the notification of an email that came to a mailbox here.
fn is_of_an_email(notification: &Notification) -> bool {
    notification.source_name == EMAIL_SOURCE && notification.forwarded_from.is_none()
}

const VOICE_MATCH_REPORT_PREFIX: &str = "voice-match-report:";

/// The id of one admin's notice of a wrong voice match:
/// `voice-match-report:<report key>:<admin>`.
fn voice_match_report_id(report_key: i64, admin: &PersonId) -> NotificationId {
    NotificationId(format!(
        "{VOICE_MATCH_REPORT_PREFIX}{report_key}:{}",
        admin.0
    ))
}

/// The report key in the id of a notice of a wrong voice match, if it is one.
fn voice_match_report_key(id: &NotificationId) -> Option<i64> {
    let (key, _admin) =
        id.0.strip_prefix(VOICE_MATCH_REPORT_PREFIX)?
            .split_once(':')?;
    key.parse().ok()
}

/// Where the service sends what it has to say to a device.
///
/// It must not block. A device that is not connected is the hub's concern: the
/// hub only hands out messages for devices that are connected.
pub trait DeviceSender: Send + Sync {
    /// Send an envelope to the device.
    fn send(&self, device: &DeviceId, envelope: Envelope);
}

/// Notifications for the server: one hub, and the glue around it.
///
/// Lock order: `send_order` -> hub, `send_order` -> registry, and registry ->
/// hub (a disconnect runs `device_disconnected` under the registry lock).
/// Every method that sends takes `send_order` first, then the hub lock, builds
/// its envelopes, drops the hub guard, sends through the registry, and only
/// then drops `send_order`. So two calls reach a device in the order they built
/// their messages. The hub lock is never held while taking the registry lock,
/// and `device_disconnected` takes only the hub lock, never `send_order`.
/// `device_connected` is called by the session, never under the registry lock.
pub struct NotificationService {
    /// Held from building to sending, so messages to one device keep their order.
    pub(super) send_order: Mutex<()>,
    pub(super) hub: Mutex<NotificationHub>,
    store: SqliteNotificationStore,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) directory: Arc<dyn Directory>,
    pub(super) calendar: Arc<dyn LocalCalendar>,
    /// What waits to be spoken on the devices. Its locks are taken after the hub's.
    pub(super) speech: SpeechQueues,
    /// After how many days a settled notification leaves for the history.
    settled_kept_days: AtomicU32,
    devices: Arc<dyn DeviceSender>,
    // One counter for every device: ids only need to be unique per connection.
    message_ids: Mutex<MessageIds>,
    /// Finds the other rings of a timer ring's occurrence. Called with the
    /// hub locked: it must never call back into this service.
    /// Weak: the timers hold this service, so a strong link would be a cycle.
    ring_siblings: OnceLock<Weak<dyn RingSiblings>>,
}

/// Finds the other open rings of the occurrence a timer ring rang for.
pub trait RingSiblings: Send + Sync {
    /// The other open rings of `ring`'s occurrence. Empty when it is no ring.
    fn open_siblings(&self, ring: &NotificationId) -> Vec<NotificationId>;
}

impl NotificationService {
    /// A service with the notifications saved in the database, and no rules.
    ///
    /// Nobody is connected yet: call `device_connected` for each device that is.
    /// The rules and quiet hours come from settings, and are set again after this.
    pub fn new(
        db: Database,
        clock: Arc<dyn Clock>,
        directory: Arc<dyn Directory>,
        calendar: Arc<dyn LocalCalendar>,
        devices: Arc<dyn DeviceSender>,
    ) -> Result<Self, PortError> {
        let store = SqliteNotificationStore::new(db);
        let mut records = store.load()?;
        // Snoozes are judged against the time now, not the start of time.
        records.latest_now = clock.now();
        // Random ids: an id is never used twice, also not after a delete and a restart.
        let next_id = Box::new(new_id);
        // The server may have stopped while a mail server took a reply: nobody was told
        // yet. Nobody is connected, so this waits for each device.
        let maybe_sent: Vec<NotificationId> = records
            .notifications
            .iter()
            .map(|record| &record.notification)
            .filter(|notification| notification.reply_may_have_gone_out)
            .map(|notification| notification.notification_id.clone())
            .collect();
        let mut hub = NotificationHub::restore(directory.clone(), next_id, records);
        for id in &maybe_sent {
            hub.tell_changed(id);
        }
        Ok(Self {
            send_order: Mutex::new(()),
            hub: Mutex::new(hub),
            store,
            clock,
            directory,
            calendar,
            speech: SpeechQueues::default(),
            settled_kept_days: AtomicU32::new(DEFAULT_SETTLED_KEPT_DAYS),
            devices,
            message_ids: Mutex::new(MessageIds::new()),
            ring_siblings: OnceLock::new(),
        })
    }

    /// Save the hub. Called with the hub locked, after a change. A failure is
    /// logged: the server goes on with what it has in memory.
    pub(super) fn save(&self, hub: &NotificationHub) {
        if let Err(error) = self.save_checked(hub) {
            tracing::error!("cannot save the notifications: {error}");
        }
    }

    /// Save the hub, and say whether it worked.
    fn save_checked(&self, hub: &NotificationHub) -> Result<(), PortError> {
        self.store.save(&hub.export())
    }

    /// Handle a message from a device. Returns false when it is not one of ours.
    ///
    /// A refused action is logged and answered with `permission.denied`.
    pub fn handle(&self, actor: &Actor, envelope: &Envelope) -> bool {
        if let Some(decoded) = envelope.decode::<NotificationsReceived>() {
            match decoded {
                Ok(message) => {
                    let now = self.clock.now();
                    let at = self.calendar.local_time(now);
                    let _order = self.send_order.lock().unwrap();
                    let mut hub = self.hub.lock().unwrap();
                    // What waited for room goes out now.
                    let (_, out) = hub.confirm(&actor.device, &message.delivery_ids, now, at);
                    let mut sends = self.envelopes(out);
                    // Saved also when nothing changed: an earlier save may have
                    // failed. Only a saved receipt is answered, and the device
                    // forgets a shown delivery only then: until it is saved,
                    // a restart may send it again. A receipt for a delivery
                    // the server no longer has is answered too: the device
                    // sends its receipts again when it connects, so a lost
                    // confirmation does not keep a shown id there for ever.
                    sends.extend(self.save_and_confirm(&hub, &actor.device, message.delivery_ids));
                    drop(hub);
                    self.send_envelopes(sends);
                }
                Err(error) => tracing::warn!("bad notifications.received: {error}"),
            }
            return true;
        }
        if let Some(decoded) = envelope.decode::<NotificationForwarded>() {
            match decoded {
                Ok(message) => {
                    let now = self.clock.now();
                    let at = self.calendar.local_time(now);
                    let _order = self.send_order.lock().unwrap();
                    let mut hub = self.hub.lock().unwrap();
                    let (_, out) = hub.forward(&actor.device, message, now, at);
                    let sends = self.envelopes(out);
                    self.save(&hub);
                    drop(hub);
                    self.send_envelopes(sends);
                }
                Err(error) => tracing::warn!("bad notifications.forwarded: {error}"),
            }
            return true;
        }
        if let Some(decoded) = envelope.decode::<NotificationSourceStarted>() {
            match decoded {
                Ok(message) => self.take_in(|hub, now| {
                    hub.source_started(&actor.device, &message.key_prefix, now)
                }),
                Err(error) => tracing::warn!("bad notifications.source_started: {error}"),
            }
            return true;
        }
        if let Some(decoded) = envelope.decode::<NotificationSourceClosed>() {
            match decoded {
                Ok(message) => self.take_in(|hub, now| {
                    hub.source_closed(
                        &actor.device,
                        &message.source_key,
                        message.was_replaced,
                        now,
                    )
                }),
                Err(error) => tracing::warn!("bad notifications.source_closed: {error}"),
            }
            return true;
        }
        if let Some(decoded) = envelope.decode::<SourceActionEnded>() {
            match decoded {
                Ok(message) => {
                    if message.outcome != SourceActionOutcome::CarriedOut {
                        tracing::info!("a request to a source failed: {:?}", message.outcome);
                    }
                    let now = self.clock.now();
                    let _order = self.send_order.lock().unwrap();
                    let mut hub = self.hub.lock().unwrap();
                    let before = hub.state();
                    let out = hub.source_action_ended(
                        &actor.device,
                        &message.delivery_id,
                        message.outcome,
                        now,
                    );
                    // The end of the request and what came of it are one save. When it
                    // fails the request stays, and nobody is told: it is sent again in its
                    // time, and the device then says again how it ended.
                    let Some(confirmed) =
                        self.save_and_confirm(&hub, &actor.device, vec![message.delivery_id])
                    else {
                        hub.put_back(before);
                        return true;
                    };
                    let mut sends = self.envelopes(out);
                    sends.push(confirmed);
                    drop(hub);
                    self.send_envelopes(sends);
                }
                Err(error) => tracing::warn!("bad notifications.source_action_ended: {error}"),
            }
            return true;
        }
        if let Some(decoded) = envelope.decode::<NotificationActed>() {
            match decoded {
                Ok(message) => {
                    let now = self.clock.now();
                    let _order = self.send_order.lock().unwrap();
                    let mut hub = self.hub.lock().unwrap();
                    // Words for an email go out with `email.reply_send`. Taken here they
                    // would count as an answer that nobody gets.
                    if matches!(message.action, NotificationAction::Reply { .. })
                        && hub
                            .notification(&message.notification_id)
                            .is_some_and(is_of_an_email)
                    {
                        drop(hub);
                        self.deny(
                            &actor.device,
                            envelope.id,
                            "an email is replied to by email",
                        );
                        return true;
                    }
                    let snoozes = matches!(message.action, NotificationAction::Snooze { .. });
                    // An act may have waited on a device without a connection.
                    let acted_at = message.acted_at.map_or(now, |at| at.min(now));
                    // It was about the ring before the snooze: that snooze stays.
                    if matches!(message.action, NotificationAction::Acknowledge)
                        && hub
                            .snoozed_at(&message.notification_id)
                            .is_some_and(|snoozed_at| snoozed_at > acted_at)
                    {
                        let out = hub.tell_again(&message.notification_id);
                        let sends = self.envelopes(out);
                        self.save(&hub);
                        drop(hub);
                        self.send_envelopes(sends);
                        return true;
                    }
                    // The snippet goes only with the notice of someone who is
                    // an admin now; a former admin removes only the notice.
                    let removed_report = matches!(message.action, NotificationAction::Delete)
                        .then(|| voice_match_report_key(&message.notification_id))
                        .flatten()
                        .filter(|_| {
                            actor
                                .person
                                .as_ref()
                                .is_some_and(|who| self.directory.admins().contains(who))
                        });
                    if let Some(report_key) = removed_report {
                        let removed = self.remove_with_snippet(
                            &hub,
                            actor,
                            &message.notification_id,
                            report_key,
                            now,
                        );
                        if let Err(error) = removed {
                            // Both stay, so the admin can try again.
                            tracing::error!(
                                "cannot remove the notice and snippet of report {report_key}: {error}"
                            );
                            drop(hub);
                            self.deny(&actor.device, envelope.id, "it could not be removed");
                            return true;
                        }
                    }
                    let before = matches!(
                        message.action,
                        NotificationAction::Reply { .. } | NotificationAction::OpenOnSource
                    )
                    .then(|| hub.state());
                    let result = hub.act(
                        &actor.device,
                        actor.person.as_ref(),
                        &message.notification_id,
                        message.action,
                        now,
                        self.calendar.as_ref(),
                    );
                    // A request to the source is stored before it is sent. One that cannot
                    // be stored could not be sent again, so it is not sent at all.
                    if result.is_ok()
                        && let Some(before) = before
                        && let Err(error) = self.save_checked(&hub)
                    {
                        tracing::error!("cannot save the notifications: {error}");
                        hub.put_back(before);
                        drop(hub);
                        self.deny(
                            &actor.device,
                            envelope.id,
                            "it could not be saved, so it was not sent",
                        );
                        return true;
                    }
                    match result {
                        Ok(mut out) => {
                            if snoozes {
                                hub.note_snoozed_at(&message.notification_id, acted_at);
                                // One step with the snooze: the rings end at one time.
                                out.extend(self.snooze_siblings_in(
                                    &mut hub,
                                    &message.notification_id,
                                    now,
                                ));
                            }
                            let sends = self.envelopes(out);
                            self.save(&hub);
                            drop(hub);
                            self.send_envelopes(sends);
                        }
                        Err(error) => {
                            drop(hub);
                            tracing::warn!("notification action refused: {error}");
                            self.deny(&actor.device, envelope.id, &error.to_string());
                        }
                    }
                }
                Err(error) => tracing::warn!("bad notifications.acted: {error}"),
            }
            return true;
        }
        false
    }

    /// Save the hub, and build the confirmation of these ids for the device. Nothing is
    /// confirmed when the save fails: the device then says it again.
    fn save_and_confirm(
        &self,
        hub: &NotificationHub,
        device: &DeviceId,
        delivery_ids: Vec<DeliveryId>,
    ) -> Option<(DeviceId, Envelope)> {
        if let Err(error) = self.save_checked(hub) {
            tracing::error!("cannot save the notifications: {error}");
            return None;
        }
        let id = self.message_ids.lock().unwrap().next();
        match wrap(id, &NotificationsConfirmed { delivery_ids }) {
            Ok(envelope) => Some((device.clone(), envelope)),
            Err(error) => {
                tracing::error!("cannot build notifications.confirmed: {error}");
                None
            }
        }
    }

    /// Take in what a source device said of what it forwarded. Nothing is saved when
    /// `change` says with `None` that nothing changed.
    fn take_in(
        &self,
        change: impl FnOnce(&mut NotificationHub, Timestamp) -> Option<Vec<Outgoing>>,
    ) {
        let now = self.clock.now();
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let Some(out) = change(&mut hub, now) else {
            return;
        };
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
    }

    /// Save the removal of a wrong-match notice and of its report's snippet in
    /// one transaction. The log entry stays. The removal is made on a copy of
    /// the hub, so a failed save leaves the notice where it was. Called with
    /// the hub locked. A removal the hub refuses saves nothing.
    fn remove_with_snippet(
        &self,
        hub: &NotificationHub,
        actor: &Actor,
        notice: &NotificationId,
        report_key: i64,
        now: Timestamp,
    ) -> Result<(), PortError> {
        let mut after =
            NotificationHub::restore(self.directory.clone(), Box::new(new_id), hub.export());
        let removed = after.act(
            &actor.device,
            actor.person.as_ref(),
            notice,
            NotificationAction::Delete,
            now,
            self.calendar.as_ref(),
        );
        if removed.is_err() {
            return Ok(());
        }
        self.store.save_with(&after.export(), |transaction| {
            delete_snippet(transaction, WrongMatchReportId(report_key))
        })
    }

    /// Say how to find the other open rings of a ring's occurrence. Set once.
    pub fn set_ring_siblings(&self, siblings: Weak<dyn RingSiblings>) {
        if self.ring_siblings.set(siblings).is_err() {
            tracing::warn!("the ring siblings were already set");
        }
    }

    /// Snooze the other open rings of `ring`'s occurrence to the time `ring`
    /// is snoozed until, as their owners would (decision 1528). Called with
    /// the hub locked, in the same step as the snooze of `ring`, so two
    /// snoozes at once end at one time. A settled ring is left alone.
    fn snooze_siblings_in(
        &self,
        hub: &mut NotificationHub,
        ring: &NotificationId,
        now: Timestamp,
    ) -> Vec<Outgoing> {
        let mut out = Vec::new();
        let Some(siblings) = self.ring_siblings.get().and_then(Weak::upgrade) else {
            return out;
        };
        let Some(until) = hub.notification(ring).and_then(|n| n.snoozed_until) else {
            return out;
        };
        let snoozed_at = hub.snoozed_at(ring).unwrap_or(now);
        for sibling in siblings.open_siblings(ring) {
            let Some(item) = hub.notification(&sibling) else {
                continue;
            };
            if item.section == Section::Settled || item.snoozed_until == Some(until) {
                continue;
            }
            let owner = match &item.owner {
                NotificationOwner::Person { person } => Some(person.clone()),
                NotificationOwner::Household => None,
            };
            match hub.act(
                &DeviceId(String::new()),
                owner.as_ref(),
                &sibling,
                NotificationAction::Snooze { until: Some(until) },
                now,
                self.calendar.as_ref(),
            ) {
                Ok(more) => {
                    hub.note_snoozed_at(&sibling, snoozed_at);
                    out.extend(more);
                }
                Err(error) => tracing::warn!("cannot snooze a ring with its sibling: {error}"),
            }
        }
        out
    }

    /// Pass the snooze of `ring` on to the other open rings of its
    /// occurrence, for a ring snoozed before the others were recorded.
    pub fn snooze_siblings_of(&self, ring: &NotificationId) {
        let now = self.clock.now();
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let out = self.snooze_siblings_in(&mut hub, ring, now);
        if out.is_empty() {
            return;
        }
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
    }

    /// A device connected: send it what waited for it.
    pub fn device_connected(&self, device: &DeviceId) {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let out = hub.device_connected(device, now, at);
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
    }

    /// A person changed which household devices may say more: those devices get what
    /// they show of this person again, with or without its text.
    pub fn say_more_changed(&self, person: &PersonId) {
        self.take_in(|hub, now| Some(hub.say_more_changed(person, now)));
    }

    /// A device was revoked for good: drop what waits for it, so nothing is
    /// kept for a device that can never connect again, and tell the others
    /// about a reply that waited for it.
    pub fn device_revoked(&self, device: &DeviceId) {
        self.take_in(|hub, now| Some(hub.forget_device(device, now)));
    }

    /// Another installation took the place of a device: it gets what waited for the device
    /// and what the old one showed. Call it before the new one connects.
    pub fn device_replaced(&self, device: &DeviceId) {
        self.take_in(|hub, now| Some(hub.replace_device(device, now)));
    }

    /// The person of these devices was removed: what still waited to be done on their
    /// sources is dropped, with the words of the replies.
    pub fn person_removed(&self, devices: &[DeviceId]) {
        self.take_in(|hub, now| {
            let ended = devices
                .iter()
                .flat_map(|device| hub.forget_source_requests(device, now))
                .collect();
            Some(ended)
        });
    }

    /// A device disconnected. Called under the registry lock: takes only the
    /// hub lock, never `send_order`.
    pub fn device_disconnected(&self, device: &DeviceId) {
        self.hub.lock().unwrap().device_disconnected(device);
    }

    /// Let time pass. The server calls this about once a minute.
    pub fn tick(&self) {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let mut out = hub.tick(now, at);
        out.extend(self.move_to_history(&mut hub, now));
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
    }

    /// Say after how many days a settled notification leaves for the history.
    pub fn set_settled_kept_days(&self, days: u32) {
        self.settled_kept_days.store(days, Ordering::Relaxed);
    }

    /// Move what was settled long enough ago to the history, in one transaction, and take it
    /// off the devices. When the save fails everything stays, and the next tick tries again.
    fn move_to_history(&self, hub: &mut NotificationHub, now: Timestamp) -> Vec<Outgoing> {
        let days = i64::from(self.settled_kept_days.load(Ordering::Relaxed));
        let past = hub.settled_until(Timestamp(now.0.saturating_sub(days * DAY_MS)));
        if past.is_empty() {
            return Vec::new();
        }
        // Made on a copy first: the hub changes only once the history is stored.
        let mut after =
            NotificationHub::restore(self.directory.clone(), Box::new(new_id), hub.export());
        for record in &past {
            after.withdraw(&record.notification.notification_id);
        }
        let saved = self.store.save_with(&after.export(), |transaction| {
            keep_in_history(transaction, &past)
        });
        if let Err(error) = saved {
            tracing::error!("cannot move settled notifications to the history: {error}");
            return Vec::new();
        }
        past.iter()
            .flat_map(|record| hub.remove_notification(&record.notification.notification_id))
            .collect()
    }

    /// Bring back the snoozes that are due. The server calls this every
    /// second: it saves only when something returned.
    pub fn return_due_snoozes(&self) {
        let now = self.clock.now();
        if !self.hub.lock().unwrap().snooze_due(now) {
            return;
        }
        self.tick();
    }

    /// Post an item to the "being worked on" section, silently. The owner's
    /// devices get it by the normal routing. Remove it with `settle_item`.
    pub fn post_being_worked_on(
        &self,
        owner: NotificationOwner,
        kind: NotificationKind,
        source_name: &str,
        title: &str,
        body: &str,
    ) -> NotificationId {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let new = NewNotification {
            owner,
            kind,
            source_name: source_name.to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            needs_answer: false,
            forwarded_from: None,
            arrival_override: Some(Arrival::Silent),
            timer_ring: None,
            has_login_code: false,
            approval_view: None,
            list_ref: None,
            feedback_report_key: None,
            also_to_desktops: false,
        };
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let (id, out) = hub.post_in_section(new, Section::BeingWorkedOn, now, at);
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
        id
    }

    /// Replace the routing rules.
    pub fn set_rules(&self, rules: Vec<RoutingRule>) {
        self.hub.lock().unwrap().set_rules(rules);
    }

    /// Set the morning time of a person, in minutes from midnight.
    pub fn set_person_morning(&self, person: PersonId, minute_of_day: u16) {
        self.hub
            .lock()
            .unwrap()
            .set_person_morning(person, minute_of_day);
    }

    /// Set the quiet hours of a person.
    pub fn set_person_quiet(&self, person: PersonId, schedule: WeeklySchedule) {
        self.hub.lock().unwrap().set_person_quiet(person, schedule);
    }

    /// Set the quiet hours of a device.
    pub fn set_device_quiet(&self, device: DeviceId, schedule: WeeklySchedule) {
        self.hub.lock().unwrap().set_device_quiet(device, schedule);
    }

    /// Post a notification of the household. With no rule it reaches every admin.
    pub fn post_to_household(&self, source_name: &str, title: &str, body: &str) -> NotificationId {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let new = household_notification(source_name, title, body, None);
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let (id, out) = hub.post(new, now, at);
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
        id
    }

    /// Post the notification of a feedback report that waits for review. It
    /// reaches every admin, and names the report to them. A report is reviewed on
    /// a desktop, so with no rule it reaches the admins' desktops as well.
    /// `keep_report` stores the report in the same transaction as the
    /// notification, and it is sent only after that: a report is never stored
    /// without it. When `keep_report` finds the report already stored, or the
    /// save fails, the notification is withdrawn and nothing is sent.
    pub fn post_feedback_report(
        &self,
        title: &str,
        body: &str,
        report_key: &str,
        keep_report: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<bool>,
    ) -> Result<(), PortError> {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let new = household_notification("Feedback", title, body, Some(report_key.to_owned()));
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let (id, out) = hub.post(new, now, at);
        let sends = self.envelopes(out);
        let mut already_kept = false;
        let saved = self.store.save_with(&hub.export(), |transaction| {
            if keep_report(transaction)? {
                return Ok(());
            }
            // Any error rolls the whole save back.
            already_kept = true;
            Err(rusqlite::Error::QueryReturnedNoRows)
        });
        if saved.is_err() {
            hub.withdraw(&id);
            return if already_kept { Ok(()) } else { saved };
        }
        drop(hub);
        self.send_envelopes(sends);
        Ok(())
    }

    /// The feedback report a notification is about. None when it is about none, or is
    /// gone. Only an admin may be told.
    pub fn feedback_report_of(
        &self,
        notification: &NotificationId,
    ) -> Result<Option<String>, PortError> {
        self.store.feedback_report(notification)
    }

    /// Post the notice that a new version of the server is ready, to one
    /// person. It is answered with the `accept` or `skip_version` action.
    pub fn post_update_notice(&self, person: PersonId, title: &str, body: &str) -> NotificationId {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let new = NewNotification {
            owner: NotificationOwner::Person { person },
            kind: NotificationKind::UpdateNotice,
            source_name: "update".to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            needs_answer: true,
            forwarded_from: None,
            arrival_override: None,
            timer_ring: None,
            has_login_code: false,
            approval_view: None,
            list_ref: None,
            feedback_report_key: None,
            also_to_desktops: false,
        };
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let (id, out) = hub.post(new, now, at);
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
        id
    }

    /// Post the notice of a wrong voice match to every admin, one each, and to
    /// no one else. The report's key is the only thing of the report it holds,
    /// in its id: see `voice_match_report_id`.
    pub fn post_voice_match_report(&self, report_key: i64) {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let mut out = Vec::new();
        for person in self.directory.admins() {
            let id = voice_match_report_id(report_key, &person);
            let new = NewNotification {
                owner: NotificationOwner::Person { person },
                kind: NotificationKind::VoiceMatchReport,
                source_name: "Voice".to_owned(),
                title: "Wrong voice match reported".to_owned(),
                body: String::new(),
                needs_answer: false,
                forwarded_from: None,
                arrival_override: None,
                timer_ring: None,
                has_login_code: false,
                approval_view: None,
                list_ref: None,
                feedback_report_key: None,
                also_to_desktops: false,
            };
            out.extend(hub.post_with_id(id, new, now, at).1);
        }
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
    }

    /// Post a plain notification to a person, with the normal routing.
    pub fn post_to_person(&self, person: PersonId, title: &str, body: &str) -> NotificationId {
        self.post_to_person_from(person, "assistant", title, body)
    }

    /// Post a plain notification to a person from a named source, with the
    /// normal routing.
    pub fn post_to_person_from(
        &self,
        person: PersonId,
        source_name: &str,
        title: &str,
        body: &str,
    ) -> NotificationId {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let new = plain_notification(person, source_name, title, body);
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let (id, out) = hub.post(new, now, at);
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
        id
    }

    /// Post the same plain notification to several people, to all of them or to none.
    /// `mark_posted` notes the post in the same transaction as the notifications. When the
    /// save fails nothing is sent or noted, and the caller may try again.
    pub fn post_to_people_from(
        &self,
        people: Vec<PersonId>,
        source_name: &str,
        title: &str,
        body: &str,
        mark_posted: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<()>,
    ) -> Result<(), PortError> {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let mut posted = Vec::new();
        let mut sends = Vec::new();
        for person in people {
            let new = plain_notification(person, source_name, title, body);
            let (id, out) = hub.post(new, now, at);
            posted.push(id);
            sends.extend(self.envelopes(out));
        }
        let saved = self.store.save_with(&hub.export(), mark_posted);
        if saved.is_err() {
            for id in &posted {
                hub.withdraw(id);
            }
            return saved;
        }
        drop(hub);
        self.send_envelopes(sends);
        saved
    }

    /// Post the notification of a new email, with an id that was made before.
    /// Posting a saved id again sends nothing: what the first post sent waits
    /// for its receipts in the saved records. When the save fails, the
    /// notification is withdrawn and nothing is sent: the retry posts it fresh.
    /// `has_login_code` says that the email holds a login code, without the code.
    /// `may_hold_code` is set also when the shown text may hold one: a household
    /// device never gets that text.
    /// `mark_posted` notes the post with the email, in the same transaction as
    /// the notification: a post is never stored without its note, so one the
    /// person deleted is not posted again.
    #[allow(clippy::too_many_arguments)] // one argument per part of the post
    pub fn post_email(
        &self,
        id: NotificationId,
        owner: NotificationOwner,
        source_name: &str,
        title: &str,
        body: &str,
        has_login_code: bool,
        may_hold_code: bool,
        mark_posted: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<()>,
    ) -> Result<(), PortError> {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let new = NewNotification {
            owner,
            kind: NotificationKind::Notification,
            source_name: source_name.to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            needs_answer: false,
            forwarded_from: None,
            arrival_override: None,
            timer_ring: None,
            has_login_code,
            approval_view: None,
            list_ref: None,
            feedback_report_key: None,
            also_to_desktops: false,
        };
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let new_post = hub.notification(&id).is_none();
        if may_hold_code {
            // Before the post: the first delivery follows it.
            hub.note_may_hold_code(&id);
        }
        let (id, out) = hub.post_with_id(id, new, now, at);
        let sends = self.envelopes(out);
        let saved = self.store.save_with(&hub.export(), mark_posted);
        if saved.is_err() {
            // Only a post made now is taken back: one saved before stays, so
            // the retry finds it and does not alert again.
            if new_post {
                hub.withdraw(&id);
            }
            return saved;
        }
        drop(hub);
        self.send_envelopes(sends);
        saved
    }

    /// Post an item that needs an answer (an approval or a question). With a
    /// `device` it goes to that device only, without the rules. An approval
    /// whose tool has no read-back of its own carries `approval_view`. With
    /// `also_to_desktops`, one that no rule matches reaches the owner's desktops too,
    /// not their phone alone.
    pub fn post_answer_item(
        &self,
        owner: NotificationOwner,
        kind: NotificationKind,
        title: &str,
        device: Option<DeviceId>,
        approval_view: Option<ApprovalView>,
        also_to_desktops: bool,
    ) -> NotificationId {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let new = NewNotification {
            owner,
            kind,
            source_name: "assistant".to_owned(),
            title: title.to_owned(),
            body: String::new(),
            needs_answer: true,
            forwarded_from: None,
            arrival_override: None,
            timer_ring: None,
            has_login_code: false,
            approval_view,
            list_ref: None,
            feedback_report_key: None,
            also_to_desktops,
        };
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let (id, out) = match device {
            Some(device) => hub.post_to_device(new, device, Arrival::Sound, now, at),
            None => hub.post(new, now, at),
        };
        let sends = self.envelopes(out);
        self.save(&hub);
        drop(hub);
        self.send_envelopes(sends);
        id
    }

    /// Give a device an item silently, so it can show it now. See
    /// [`NotificationHub::show_on_device`].
    pub fn show_on_device(&self, id: &NotificationId, device: &DeviceId) {
        let _order = self.send_order.lock().unwrap();
        let out = self.hub.lock().unwrap().show_on_device(id, device);
        self.send_envelopes(self.envelopes(out));
    }

    /// Move an item to settled with `outcome_text` as its answer, or delete it
    /// when `remove` is set. An item that is gone or already settled is left
    /// alone. Returns the error of the save, so the caller keeps its owed
    /// step until the settled state is stored; a retry saves again.
    pub fn settle_item(
        &self,
        id: &NotificationId,
        outcome_text: &str,
        remove: bool,
    ) -> Result<(), PortError> {
        let now = self.clock.now();
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let Some(item) = hub.notification(id) else {
            return self.save_checked(&hub);
        };
        if item.section == Section::Settled {
            return self.save_checked(&hub);
        }
        // The owner may always act on their own item.
        let owner = match &item.owner {
            NotificationOwner::Person { person } => Some(person.clone()),
            NotificationOwner::Household => None,
        };
        let action = if remove {
            NotificationAction::Delete
        } else if item.answer_text.is_some() {
            // Answered before and back after a snooze: the first answer stands.
            NotificationAction::Move {
                section: Section::Settled,
            }
        } else {
            NotificationAction::Reply {
                text: outcome_text.to_owned(),
            }
        };
        match hub.act(
            &DeviceId(String::new()),
            owner.as_ref(),
            id,
            action,
            now,
            self.calendar.as_ref(),
        ) {
            Ok(out) => {
                let sends = self.envelopes(out);
                let saved = self.save_checked(&hub);
                drop(hub);
                // Sent also when the save failed: the devices may show the
                // settled state, and the retry stores it.
                self.send_envelopes(sends);
                saved
            }
            Err(error) => {
                tracing::warn!("cannot settle an approval item: {error}");
                Ok(())
            }
        }
    }

    /// A reply to the email of a notification is about to be handed to a mail server: store
    /// that it may have gone out, so that is known also when this server stops halfway. No
    /// device is told yet. Returns whether an earlier reply may have gone out already.
    /// `note_email_reply` or `set_reply_may_have_gone_out` follows.
    pub fn expect_email_reply(&self, id: &NotificationId) -> Result<bool, PortError> {
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let before = hub.set_reply_may_have_gone_out(id, true);
        if let Err(error) = self.save_checked(&hub) {
            hub.set_reply_may_have_gone_out(id, before);
            return Err(error);
        }
        Ok(before)
    }

    /// Say on every device whether a reply to the email of a notification may have gone out.
    pub fn set_reply_may_have_gone_out(&self, id: &NotificationId, may_have: bool) {
        self.take_in(|hub, _| {
            hub.set_reply_may_have_gone_out(id, may_have);
            Some(hub.tell_changed(id))
        });
    }

    /// Note that the mail server took this person's reply to the email of a notification:
    /// it is answered and settled, also when somebody settled it meanwhile. One that is gone
    /// is left alone. Without `words` it only says that they replied: for the household by
    /// name, as others see it too.
    pub fn note_email_reply(&self, actor: &Actor, id: &NotificationId, words: Option<&str>) {
        let now = self.clock.now();
        self.take_in(|hub, _| {
            // It is known now, also when an earlier reply was the first answer.
            hub.set_reply_may_have_gone_out(id, false);
            let item = hub.notification(id)?;
            let name = match &item.owner {
                NotificationOwner::Person { .. } => None,
                NotificationOwner::Household => actor
                    .person
                    .as_ref()
                    .and_then(|person| self.directory.person_name(person)),
            };
            let text = match (words, name) {
                (Some(words), _) => words.to_owned(),
                (None, Some(name)) => format!("{name} replied"),
                (None, None) => "Replied".to_owned(),
            };
            let answered = hub.act(
                &actor.device,
                actor.person.as_ref(),
                id,
                NotificationAction::Reply { text },
                now,
                self.calendar.as_ref(),
            );
            Some(match answered {
                Ok(out) => out,
                // Answered before: the first answer stands.
                Err(_) => hub.tell_changed(id),
            })
        });
    }

    /// Delete a notification, whatever its section and owner, also from the
    /// history, and tell the devices. One that is already gone is left alone. Returns the error of
    /// the save, so the caller keeps its owed removal until it is stored; a
    /// retry saves again.
    pub fn remove_notification(&self, id: &NotificationId) -> Result<(), PortError> {
        let _order = self.send_order.lock().unwrap();
        let mut hub = self.hub.lock().unwrap();
        let out = hub.remove_notification(id);
        let sends = self.envelopes(out);
        // It may have left for the history already: its text goes there too.
        let saved = self.store.save_with(&hub.export(), |transaction| {
            remove_from_history(transaction, id)
        });
        drop(hub);
        self.send_envelopes(sends);
        saved
    }

    /// The ids of the notifications that `wanted` picks, in any section.
    pub fn ids_where(&self, wanted: impl Fn(&Notification) -> bool) -> Vec<NotificationId> {
        self.hub
            .lock()
            .unwrap()
            .export()
            .notifications
            .into_iter()
            .map(|record| record.notification)
            .filter(|n| wanted(n))
            .map(|n| n.notification_id)
            .collect()
    }

    /// The notifications of an owner, for the list `viewer` sees.
    pub fn list_for(
        &self,
        owner: &NotificationOwner,
        viewer: Option<&PersonId>,
    ) -> Vec<Notification> {
        self.hub.lock().unwrap().list_for(owner, viewer)
    }

    /// Whether a device keeps to the least level of detail: it belongs to the
    /// household, by the same directory that cuts its notifications.
    pub fn keeps_to_least(&self, device: &DeviceId) -> bool {
        self.directory.is_household_device(device)
    }

    /// One notification.
    pub fn notification(&self, id: &NotificationId) -> Option<Notification> {
        self.hub.lock().unwrap().notification(id).cloned()
    }

    /// When a person last snoozed it, also once it came back, if that is known.
    pub fn snoozed_at(&self, id: &NotificationId) -> Option<Timestamp> {
        self.hub.lock().unwrap().snoozed_at(id)
    }

    /// Build the envelopes for what the hub handed out. Does not send. A delivery that arrives
    /// spoken is queued to be spoken; where that cannot be, it arrives with a sound.
    pub(super) fn envelopes(&self, out: Vec<Outgoing>) -> Vec<(DeviceId, Envelope)> {
        let mut built = Vec::with_capacity(out.len());
        for mut outgoing in out {
            if let OutgoingMessage::Delivered(delivered) = &mut outgoing.message
                && delivered.arrival == Arrival::Spoken
                && !self
                    .speech
                    .queue(&outgoing.device, &delivered.notification, self.clock.now())
            {
                delivered.arrival = Arrival::Sound;
            }
            let id = self.message_ids.lock().unwrap().next();
            let envelope = match &outgoing.message {
                OutgoingMessage::Delivered(message) => wrap(id, message),
                OutgoingMessage::Changed(message) => wrap(id, message),
                OutgoingMessage::Removed(message) => wrap(id, message),
                OutgoingMessage::SourceAction(message) => wrap(id, message),
            };
            match envelope {
                Ok(envelope) => built.push((outgoing.device, envelope)),
                Err(error) => tracing::error!("cannot build a notification message: {error}"),
            }
        }
        built
    }

    /// Send built envelopes, then speak what is to be spoken. Called with `send_order` held,
    /// and never with the hub locked.
    fn send_envelopes(&self, sends: Vec<(DeviceId, Envelope)>) {
        self.send_built(sends);
        self.speak_waiting_in_order();
    }

    /// Send built envelopes. Never call this with the hub locked.
    pub(super) fn send_built(&self, sends: Vec<(DeviceId, Envelope)>) {
        for (device, envelope) in sends {
            self.devices.send(&device, envelope);
        }
    }

    /// Send a message that is not a notification to every connected device of
    /// every admin. A device that is away does not get it later.
    pub fn send_to_admins<M: Message>(&self, message: &M) {
        for admin in self.directory.admins() {
            for device in self.directory.devices_of(&admin) {
                let id = self.message_ids.lock().unwrap().next();
                match wrap(id, message) {
                    Ok(envelope) => self.devices.send(&device, envelope),
                    Err(error) => tracing::error!("cannot build a message for admins: {error}"),
                }
            }
        }
    }

    /// Answer a refused message with `permission.denied`.
    fn deny(&self, device: &DeviceId, re: MessageId, reason: &str) {
        let id = self.message_ids.lock().unwrap().next();
        let denied = PermissionDenied {
            reason: reason.to_owned(),
        };
        match Envelope::reply(id, re, &denied) {
            Ok(envelope) => self.devices.send(device, envelope),
            Err(error) => tracing::error!("cannot build permission.denied: {error}"),
        }
    }

    fn new_notification(&self, owner: NotificationOwner, request: &SendRequest) -> NewNotification {
        NewNotification {
            owner,
            kind: request.kind,
            source_name: "assistant".to_owned(),
            title: request.title.clone(),
            body: request.body.clone(),
            needs_answer: false,
            forwarded_from: None,
            arrival_override: request.announcement.then_some(Arrival::Spoken),
            timer_ring: request.timer_ring.clone(),
            has_login_code: false,
            approval_view: None,
            list_ref: request.list_ref.clone(),
            feedback_report_key: None,
            also_to_desktops: false,
        }
    }
}

/// A notification of one person that only informs.
fn plain_notification(
    person: PersonId,
    source_name: &str,
    title: &str,
    body: &str,
) -> NewNotification {
    NewNotification {
        owner: NotificationOwner::Person { person },
        kind: NotificationKind::Notification,
        source_name: source_name.to_owned(),
        title: title.to_owned(),
        body: body.to_owned(),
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

/// A notification of the household. One that names a feedback report reaches the
/// admins' desktops too.
fn household_notification(
    source_name: &str,
    title: &str,
    body: &str,
    feedback_report_key: Option<String>,
) -> NewNotification {
    NewNotification {
        owner: NotificationOwner::Household,
        kind: NotificationKind::Notification,
        source_name: source_name.to_owned(),
        title: title.to_owned(),
        body: body.to_owned(),
        needs_answer: false,
        forwarded_from: None,
        arrival_override: None,
        timer_ring: None,
        has_login_code: false,
        approval_view: None,
        list_ref: None,
        also_to_desktops: feedback_report_key.is_some(),
        feedback_report_key,
    }
}

fn wrap<M: Message>(id: MessageId, message: &M) -> Result<Envelope, serde_json::Error> {
    Envelope::new(id, message)
}

#[async_trait::async_trait]
impl NotificationSender for NotificationService {
    async fn send(&self, actor: &Actor, request: SendRequest) -> Result<NotificationId, PortError> {
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        match &request.target {
            SendTarget::Person(name) => {
                let person = person_meant(self.directory.as_ref(), actor, name)?;
                let new = self.new_notification(NotificationOwner::Person { person }, &request);
                let _order = self.send_order.lock().unwrap();
                let mut hub = self.hub.lock().unwrap();
                let (id, out) = hub.post(new, now, at);
                if let Some(assistant) = request.sent_by_assistant {
                    hub.note_sending_assistant(&id, assistant);
                }
                let sends = self.envelopes(out);
                self.save(&hub);
                drop(hub);
                self.send_envelopes(sends);
                Ok(id)
            }
            SendTarget::Device(name) => {
                let device = device_meant(self.directory.as_ref(), actor, name)?;
                let owner = match self.directory.person_of_device(&device) {
                    Some(person) => NotificationOwner::Person { person },
                    None => NotificationOwner::Household,
                };
                let arrival = if request.announcement {
                    Arrival::Spoken
                } else {
                    Arrival::Sound
                };
                let new = self.new_notification(owner, &request);
                let _order = self.send_order.lock().unwrap();
                let mut hub = self.hub.lock().unwrap();
                let (id, out) = hub.post_to_device(new, device, arrival, now, at);
                if let Some(assistant) = request.sent_by_assistant {
                    hub.note_sending_assistant(&id, assistant);
                }
                let sends = self.envelopes(out);
                self.save(&hub);
                drop(hub);
                self.send_envelopes(sends);
                Ok(id)
            }
        }
    }
}
