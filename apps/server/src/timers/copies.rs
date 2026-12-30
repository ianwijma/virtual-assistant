//! Which devices keep their own copy of the timers, and how the server settles a ring.

use std::sync::Arc;

use heem_core::notifications::hub::is_timer_ring;
use heem_core::ports::permission::Actor;
use heem_core::timers::{OnSilence, SNOOZE_MS, TimerCopyHolders};
use heem_protocol::ids::{DeviceId, Timestamp};
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationId, NotificationKind, NotificationOwner,
    Section,
};
use heem_protocol::{Envelope, MessageId};
use rusqlite::OptionalExtension;

use crate::connection::Registry;
use crate::db::Database;
use crate::notifications::NotificationService;

/// The devices that hold their own copy, read from the identity tables.
///
/// A device whose form is phone, tablet or desktop (the installed apps), or a
/// household device that never said its form. An admin panel holds none, and nor
/// does a web app yet: it gets its own timers in a later slice, so until then the
/// server rings it itself. A revoked device holds nothing.
pub struct TableCopyHolders {
    db: Database,
    /// The live connections, which say whether a web app can ring now. Without
    /// them none can.
    connections: Option<Arc<Registry>>,
}

impl TableCopyHolders {
    /// Read the copy holders from this database.
    pub fn new(db: Database) -> Self {
        Self {
            db,
            connections: None,
        }
    }

    /// Ask these connections whether a web app can ring now.
    pub fn with_connections(mut self, connections: Arc<Registry>) -> Self {
        self.connections = Some(connections);
        self
    }
}

impl TimerCopyHolders for TableCopyHolders {
    fn holds_own_copy(&self, device: &DeviceId) -> bool {
        // 'web_app' is added here together with the page that rings.
        self.is_one(
            device,
            "SELECT 1 FROM devices d \
             LEFT JOIN device_forms f ON f.device_id = d.device_id \
             WHERE d.device_id = ?1 AND d.revoked_at IS NULL \
               AND (f.device_form IN ('phone', 'tablet', 'desktop') \
                    OR (d.device_kind = 'household' AND f.device_form IS NULL))",
        )
    }

    fn on_silence(&self, device: &DeviceId) -> OnSilence {
        if self.is_one(
            device,
            "SELECT 1 FROM device_forms \
             WHERE device_id = ?1 AND device_form IN ('phone', 'tablet')",
        ) {
            OnSilence::DeliverToIt
        } else if self.is_web_app(device) {
            OnSilence::TreatAsOff
        } else {
            OnSilence::Nothing
        }
    }

    fn can_ring_now(&self, device: &DeviceId) -> bool {
        // A web app that holds no copy does not say it: the server rings it itself.
        !self.is_web_app(device)
            || !self.holds_own_copy(device)
            || self
                .connections
                .as_ref()
                .is_some_and(|connections| connections.can_ring_now(device))
    }
}

impl TableCopyHolders {
    fn is_web_app(&self, device: &DeviceId) -> bool {
        self.is_one(
            device,
            "SELECT 1 FROM device_forms WHERE device_id = ?1 AND device_form = 'web_app'",
        )
    }

    /// Whether the query finds this device. False when it cannot be read: the
    /// server then rings the device itself.
    fn is_one(&self, device: &DeviceId, query: &str) -> bool {
        let found = self.db.with(|connection| {
            connection
                .query_row(query, [&device.0], |row| row.get::<_, i64>(0))
                .optional()
        });
        match found {
            Ok(found) => found.is_some(),
            Err(error) => {
                tracing::error!("cannot read which devices hold their own timers: {error}");
                false
            }
        }
    }
}

/// Settles the notification of a ring that a device already rang itself.
pub trait RingSettler: Send + Sync {
    /// Acknowledge the notification, as its owner would.
    fn acknowledge(&self, notification: &NotificationId);
    /// When the notification is snoozed until, if it is snoozed.
    fn snoozed_until(&self, notification: &NotificationId) -> Option<Timestamp>;
    /// When a person last snoozed it, also once it rings again. None when nobody
    /// did, or when the server started since it rang again.
    fn snoozed_at(&self, notification: &NotificationId) -> Option<Timestamp>;
    /// Pass the snooze of a ring on to the other open rings of its occurrence.
    fn snooze_siblings(&self, ring: &NotificationId);
    /// Snooze the notification until `until`, as its owner would, for a device
    /// that snoozed its own ring: that lasts [`SNOOZE_MS`]. The other open rings
    /// of its occurrence follow it to the same time.
    fn snooze(&self, notification: &NotificationId, until: Timestamp);
    /// Whether the notification exists and is not settled.
    fn is_open(&self, notification: &NotificationId) -> bool;
    /// Every ring notification of a timer, alarm or reminder that is not settled.
    fn open_rings(&self) -> Vec<NotificationId>;
}

impl RingSettler for NotificationService {
    fn acknowledge(&self, notification: &NotificationId) {
        act_as_owner(self, notification, NotificationAction::Acknowledge, None);
    }

    fn snoozed_until(&self, notification: &NotificationId) -> Option<Timestamp> {
        self.notification(notification)?.snoozed_until
    }

    fn snoozed_at(&self, notification: &NotificationId) -> Option<Timestamp> {
        NotificationService::snoozed_at(self, notification)
    }

    fn snooze_siblings(&self, ring: &NotificationId) {
        self.snooze_siblings_of(ring);
    }

    fn snooze(&self, notification: &NotificationId, until: Timestamp) {
        act_as_owner(
            self,
            notification,
            NotificationAction::Snooze { until: Some(until) },
            Some(Timestamp(until.0 - SNOOZE_MS)),
        );
    }

    fn is_open(&self, notification: &NotificationId) -> bool {
        self.notification(notification)
            .is_some_and(|item| item.section != Section::Settled)
    }

    fn open_rings(&self) -> Vec<NotificationId> {
        self.ids_where(|n| {
            n.section != Section::Settled
                && (is_timer_ring(n)
                    || (n.kind == NotificationKind::Reminder && n.forwarded_from.is_none()))
        })
    }
}

/// Act on a notification as its owner would, at `acted_at` or just now.
pub(super) fn act_as_owner(
    service: &NotificationService,
    notification: &NotificationId,
    action: NotificationAction,
    acted_at: Option<Timestamp>,
) {
    let Some(item) = service.notification(notification) else {
        return;
    };
    let person = match item.owner {
        NotificationOwner::Person { person } => Some(person),
        NotificationOwner::Household => None,
    };
    let actor = Actor {
        device: DeviceId(String::new()),
        person,
        role: None,
    };
    let acted = NotificationActed {
        notification_id: notification.clone(),
        action,
        acted_at,
    };
    match Envelope::new(MessageId(0), &acted) {
        Ok(envelope) => {
            service.handle(&actor, &envelope);
        }
        Err(error) => tracing::error!("cannot act on a ring: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;
    use heem_protocol::people::Role;
    use heem_protocol::session::Capabilities;
    use heem_protocol::signin::{DeviceForm, DeviceKind};

    use super::*;
    use crate::identity::{Identity, NewDevice};

    #[test]
    fn only_the_installed_apps_hold_their_own_copy() {
        let db = Database::open_in_memory().unwrap();
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let identity = Identity::new(db.clone(), clock);
        let person = identity
            .create_first_admin("a@example.org")
            .unwrap()
            .unwrap();
        assert_eq!(person.role, Role::Admin);
        let holders = TableCopyHolders::new(db);
        for (id, kind, form, holds) in [
            ("d1", DeviceKind::Personal, DeviceForm::WebApp, false),
            ("d2", DeviceKind::Household, DeviceForm::WebApp, false),
            ("d3", DeviceKind::Personal, DeviceForm::AdminPanel, false),
            ("d4", DeviceKind::Personal, DeviceForm::Desktop, true),
            ("d5", DeviceKind::Household, DeviceForm::Tablet, true),
        ] {
            let device = DeviceId(id.to_string());
            identity
                .register_device(NewDevice {
                    id: device.clone(),
                    kind,
                    person: (kind == DeviceKind::Personal).then(|| person.id.clone()),
                    name: id.to_string(),
                    room: None,
                    capabilities: Capabilities::default(),
                })
                .unwrap();
            identity.set_device_form(&device, form).unwrap();
            assert_eq!(holders.holds_own_copy(&device), holds, "{id}");
        }
    }
}
