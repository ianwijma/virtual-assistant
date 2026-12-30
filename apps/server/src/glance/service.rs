//! The glance bars of a device: the choice from settings, the facts from the
//! timers, notifications and lists, and the bars picked from them.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::Mutex;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::settings::SettingOwner;
use heem_core::timers::{RingRecord, TimerId, TimerKind, TimerState};
use heem_protocol::glance::{GlanceBar, GlanceBarKind, GlanceBarsChanged};
use heem_protocol::ids::{DeviceId, ListId, Timestamp};
use heem_protocol::notifications::{NotificationId, NotificationKind, NotificationOwner, Section};
use heem_protocol::signin::DeviceKind;
use heem_protocol::{Envelope, MessageIds};
use serde_json::Value;

use super::pick::{
    DEFAULT_KINDS, GlanceChoice, GlanceFacts, ListFact, NotificationFact, PinnedBar, TimerFact,
    pick_bars,
};
use crate::bootstrap::AppState;
use crate::connection::ConnectionId;
use crate::identity::Identity;
use crate::lists::SqliteListStore;
use crate::notifications::NotificationService;
use crate::settings::SettingsService;
use crate::timers::TimerService;

/// Works out the glance bars of a device, and remembers what each device was last sent.
///
/// The bars are never stored. What was last sent to each device is kept in
/// memory and forgotten on restart, so a device that connects gets its bars at once.
pub struct GlanceService {
    settings: Arc<SettingsService>,
    timers: Arc<TimerService>,
    notifications: Arc<NotificationService>,
    lists: SqliteListStore,
    identity: Identity,
    clock: Arc<dyn Clock>,
    /// The bars last sent on each connection. In memory only.
    last_sent: Mutex<HashMap<ConnectionId, Vec<GlanceBar>>>,
    message_ids: Mutex<MessageIds>,
}

impl GlanceService {
    /// A service over the parts of the server it reads.
    pub fn new(state: &AppState) -> Self {
        Self {
            settings: state.settings.clone(),
            timers: state.timers.clone(),
            notifications: state.notifications.clone(),
            lists: SqliteListStore::new(state.database.clone(), state.clock.clone()),
            identity: state.identity.clone(),
            clock: state.clock.clone(),
            last_sent: Mutex::new(HashMap::new()),
            message_ids: Mutex::new(MessageIds::new()),
        }
    }

    /// Whether a device gets glance bars: a household device. The caller only
    /// passes connections that announced an idle screen.
    pub fn wants_bars(&self, device: &DeviceId) -> bool {
        matches!(
            self.identity.device_by_id(device),
            Ok(Some(found)) if found.kind == DeviceKind::Household
        )
    }

    /// The bars a device shows now.
    pub fn bars_for(&self, device: &DeviceId) -> Result<Vec<GlanceBar>, PortError> {
        let choice = self.choice_of(device)?;
        let facts = self.facts_for(device, &choice)?;
        Ok(pick_bars(&choice, &facts))
    }

    /// The envelope to send to a device when its bars differ from the ones last
    /// sent to it. `None` when they are the same.
    pub fn changed_bars(
        &self,
        connection: ConnectionId,
        device: &DeviceId,
    ) -> Result<Option<Envelope>, PortError> {
        let bars = self.bars_for(device)?;
        let mut last_sent = self.last_sent.lock().unwrap();
        if last_sent.get(&connection) == Some(&bars) {
            return Ok(None);
        }
        let id = self.message_ids.lock().unwrap().next();
        let envelope = Envelope::new(id, &GlanceBarsChanged { bars: bars.clone() })
            .map_err(|error| PortError::other(error.to_string()))?;
        last_sent.insert(connection, bars);
        Ok(Some(envelope))
    }

    /// Forget the connections that are not in `connected`, so a new connection
    /// of the same device is sent its bars at once.
    pub fn forget_except(&self, connected: &[(ConnectionId, DeviceId)]) {
        self.last_sent
            .lock()
            .unwrap()
            .retain(|connection, _| connected.iter().any(|(live, _)| live == connection));
    }

    /// What a device chose: its settings, and the household's pin when it has none.
    fn choice_of(&self, device: &DeviceId) -> Result<GlanceChoice, PortError> {
        let values = self.settings.values();
        let owner = SettingOwner::Device(device.clone());
        let kinds = values
            .value(&owner, "glance_bar_kinds")?
            .and_then(|value| serde_json::from_value::<Vec<GlanceBarKind>>(value).ok())
            .unwrap_or_else(|| DEFAULT_KINDS.to_vec());
        let lists = values
            .value(&owner, "glance_bar_lists")?
            .and_then(|value| serde_json::from_value::<Vec<String>>(value).ok())
            .unwrap_or_default()
            .into_iter()
            .map(ListId)
            .collect();
        let pinned = match values.value(&owner, "pinned_glance_bar")?.as_ref() {
            Some(value) => pinned_bar(value),
            None => values
                .value(&SettingOwner::Household, "pinned_glance_bar")?
                .as_ref()
                .and_then(pinned_bar),
        };
        Ok(GlanceChoice {
            kinds,
            lists,
            pinned,
        })
    }

    /// The household facts a choice needs. A person's reminders and private lists never get in.
    fn facts_for(
        &self,
        device: &DeviceId,
        choice: &GlanceChoice,
    ) -> Result<GlanceFacts, PortError> {
        let now = self.clock.now();
        let timers = self
            .timers
            .household_timers()
            .into_iter()
            .filter(|timer| timer.kind != TimerKind::Reminder)
            .filter_map(|timer| {
                let ringing = match timer.state {
                    TimerState::Running => false,
                    TimerState::Ringing => true,
                    TimerState::Paused | TimerState::Done => return None,
                };
                // A ringing timer that will not repeat has no due time left: it
                // is ordered by its creation time, which is never sent.
                let order_at = match timer.next_due_at {
                    Some(due_at) => due_at,
                    None if ringing => timer.created_at,
                    None => return None,
                };
                Some(TimerFact {
                    timer_id: heem_protocol::ids::TimerId(timer.id.0),
                    label: Some(timer.label).filter(|label| !label.is_empty()),
                    is_alarm: timer.kind == TimerKind::Alarm,
                    due_at: timer.next_due_at,
                    order_at,
                    ringing,
                })
            })
            .collect();
        let candidates: Vec<_> = self
            .notifications
            .list_for(&NotificationOwner::Household, None)
            .into_iter()
            .filter(|notification| notification.section == Section::NeedsAttention)
            // The ring of a timer is already on the alarm bar. A due household
            // reminder is an urgent item; a person's reminder is not in this list.
            .filter(|notification| is_urgent_kind(&notification.kind))
            // A feedback report is for the admins only, never for a household device.
            .filter(|notification| notification.feedback_report_key.is_none())
            .filter(|notification| !snoozed(notification.snoozed_until, now))
            .collect();
        // A due household reminder is sent once for each household device: count
        // the copies of one occurrence once, the one sent to this tablet first.
        let ids: Vec<NotificationId> = candidates
            .iter()
            .map(|notification| notification.notification_id.clone())
            .collect();
        let kept = one_copy_each(&ids, &self.timers.rings(), device);
        let notifications = candidates
            .into_iter()
            .filter(|notification| kept.contains(&notification.notification_id))
            .map(|notification| NotificationFact {
                notification_id: notification.notification_id,
                title: notification.title,
                body: Some(notification.body).filter(|body| !body.is_empty()),
                arrived_at: notification.arrived_at,
            })
            .collect();
        let mut wanted: Vec<&ListId> = choice.lists.iter().collect();
        if let Some(PinnedBar::List(list)) = &choice.pinned {
            wanted.push(list);
        }
        let mut lists: Vec<ListFact> = Vec::new();
        for list_id in wanted {
            if lists.iter().any(|fact| &fact.list_id == list_id) {
                continue;
            }
            let Some(summary) = self.lists.list(list_id)? else {
                continue;
            };
            // A person's own list is never shown on a household device.
            if summary.owner != heem_core::ports::permission::Owner::Household {
                continue;
            }
            let open = self
                .lists
                .items(list_id)?
                .iter()
                .filter(|entry| !entry.done)
                .count();
            lists.push(ListFact {
                list_id: summary.id,
                list_name: summary.name,
                open_entry_count: u32::try_from(open).unwrap_or(u32::MAX),
            });
        }
        Ok(GlanceFacts {
            timers,
            notifications,
            lists,
        })
    }
}

/// The notifications to show: those that are not a ring of a timer occurrence
/// are all kept; of the copies of one occurrence (the ring records tie them to
/// one timer and due time) one is kept, the one sent to `device` when there is one.
fn one_copy_each(
    ids: &[NotificationId],
    rings: &[RingRecord],
    device: &DeviceId,
) -> HashSet<NotificationId> {
    let mut kept = HashSet::new();
    let mut chosen: HashMap<(&TimerId, Timestamp), (&NotificationId, bool)> = HashMap::new();
    for id in ids {
        let Some(ring) = rings.iter().find(|ring| &ring.notification_id == id) else {
            kept.insert(id.clone());
            continue;
        };
        let mine = ring.device.as_ref() == Some(device);
        match chosen.get(&(&ring.timer_id, ring.due_at)) {
            Some((_, true)) => {}
            Some((_, false)) if !mine => {}
            _ => {
                chosen.insert((&ring.timer_id, ring.due_at), (id, mine));
            }
        }
    }
    kept.extend(chosen.into_values().map(|(id, _)| id.clone()));
    kept
}

/// Whether a household notification of this kind can be an urgent item.
fn is_urgent_kind(kind: &NotificationKind) -> bool {
    !matches!(kind, NotificationKind::Timer)
}

fn snoozed(until: Option<Timestamp>, now: Timestamp) -> bool {
    until.is_some_and(|until| until > now)
}

/// The pinned bar a `pinned_glance_bar` setting value stands for.
fn pinned_bar(value: &Value) -> Option<PinnedBar> {
    match value.get("pinned_glance_bar_kind")?.as_str()? {
        "alarms" => Some(PinnedBar::Alarms),
        "urgent_items" => Some(PinnedBar::UrgentItems),
        "list" => {
            let list = value.get("pinned_glance_bar_list_id")?.as_str()?;
            Some(PinnedBar::List(ListId(list.to_string())))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(notification: &str, device: &str, due_at: i64) -> RingRecord {
        RingRecord {
            timer_id: heem_core::timers::TimerId("r1".into()),
            notification_id: NotificationId(notification.into()),
            device: Some(DeviceId(device.into())),
            due_at: Timestamp(due_at),
            rang_at: Timestamp(due_at),
            settled_at: None,
        }
    }

    #[test]
    fn the_copies_of_one_reminder_count_once_and_the_tablets_own_wins() {
        let ids: Vec<NotificationId> = ["n1", "n2", "n3", "other"]
            .iter()
            .map(|id| NotificationId((*id).into()))
            .collect();
        let rings = [
            ring("n1", "hall", 10),
            ring("n2", "kitchen", 10),
            ring("n3", "office", 10),
        ];
        let kept = one_copy_each(&ids, &rings, &DeviceId("kitchen".into()));
        assert_eq!(kept.len(), 2);
        assert!(kept.contains(&NotificationId("n2".into())));
        assert!(kept.contains(&NotificationId("other".into())));
    }

    #[test]
    fn a_later_occurrence_of_the_same_timer_is_another_item() {
        let ids = vec![NotificationId("n1".into()), NotificationId("n2".into())];
        let rings = [ring("n1", "hall", 10), ring("n2", "hall", 20)];
        let kept = one_copy_each(&ids, &rings, &DeviceId("kitchen".into()));
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn a_household_reminder_is_urgent_and_a_timer_ring_is_not() {
        assert!(is_urgent_kind(&NotificationKind::Reminder));
        assert!(!is_urgent_kind(&NotificationKind::Timer));
    }
}
