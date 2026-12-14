//! Which bars a tablet shows. A pure function: no I/O.

use heem_protocol::glance::{GlanceBar, GlanceBarKind, GlanceFact};
use heem_protocol::ids::{ListId, TimerId, Timestamp};
use heem_protocol::notifications::NotificationId;

/// The most bars a tablet shows.
pub const MOST_BARS: usize = 3;

/// The kinds a device shows when it has chosen none, in this order.
pub const DEFAULT_KINDS: [GlanceBarKind; 2] = [GlanceBarKind::Alarms, GlanceBarKind::UrgentItems];

/// The bar that always shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PinnedBar {
    /// The first alarm bar.
    Alarms,
    /// The first urgent bar.
    UrgentItems,
    /// This list.
    List(ListId),
}

/// What one device chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlanceChoice {
    /// The kinds it shows, in its order.
    pub kinds: Vec<GlanceBarKind>,
    /// The lists it shows, in order. At most two.
    pub lists: Vec<ListId>,
    /// The pinned bar: the device's, else the household's, else none.
    pub pinned: Option<PinnedBar>,
}

/// An alarm or a timer that is running or ringing. Never a reminder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerFact {
    /// The timer.
    pub timer_id: TimerId,
    /// What it is called, when it has a name.
    pub label: Option<String>,
    /// An alarm, not a timer.
    pub is_alarm: bool,
    /// When it rings next. None for a ringing timer that will not ring again.
    pub due_at: Option<Timestamp>,
    /// The time the alarms are ordered by: the due time, or the creation time
    /// of a ringing timer with no next due time. Never sent.
    pub order_at: Timestamp,
    /// It is ringing now.
    pub ringing: bool,
}

/// A household notification that needs attention.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationFact {
    /// The notification.
    pub notification_id: NotificationId,
    /// Its title.
    pub title: String,
    /// Its text, when it has some.
    pub body: Option<String>,
    /// When it arrived.
    pub arrived_at: Timestamp,
}

/// A household list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListFact {
    /// The list.
    pub list_id: ListId,
    /// Its name.
    pub list_name: String,
    /// How many entries are not ticked.
    pub open_entry_count: u32,
}

/// What is true now. Household things only: no person's reminders, no private lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlanceFacts {
    /// Household alarms and timers.
    pub timers: Vec<TimerFact>,
    /// Household notifications that need attention.
    pub notifications: Vec<NotificationFact>,
    /// The household lists the device chose, and its pinned list.
    pub lists: Vec<ListFact>,
}

/// The alarm bars: ringing first, then by due time.
fn alarm_bars(facts: &GlanceFacts) -> Vec<GlanceBar> {
    let mut timers: Vec<&TimerFact> = facts.timers.iter().collect();
    timers.sort_by(|a, b| {
        (!a.ringing, a.order_at, &a.timer_id.0).cmp(&(!b.ringing, b.order_at, &b.timer_id.0))
    });
    timers
        .into_iter()
        .map(|timer| GlanceBar {
            bar_kind: GlanceBarKind::Alarms,
            fact: match timer.due_at {
                Some(due_at) if timer.is_alarm => GlanceFact::Alarm {
                    timer_id: timer.timer_id.clone(),
                    label: timer.label.clone(),
                    due_at,
                    ringing: timer.ringing,
                },
                due_at => GlanceFact::Timer {
                    timer_id: timer.timer_id.clone(),
                    label: timer.label.clone(),
                    due_at,
                    ringing: timer.ringing,
                },
            },
            applies_at: timer.due_at,
        })
        .collect()
}

/// The urgent bars: newest first.
fn urgent_bars(facts: &GlanceFacts) -> Vec<GlanceBar> {
    let mut notifications: Vec<&NotificationFact> = facts.notifications.iter().collect();
    notifications.sort_by(|a, b| {
        (b.arrived_at, &b.notification_id.0).cmp(&(a.arrived_at, &a.notification_id.0))
    });
    notifications
        .into_iter()
        .map(|notification| GlanceBar {
            bar_kind: GlanceBarKind::UrgentItems,
            fact: GlanceFact::Notification {
                notification_id: notification.notification_id.clone(),
                title: notification.title.clone(),
                body: notification.body.clone(),
            },
            applies_at: Some(notification.arrived_at),
        })
        .collect()
}

/// The bar of one list, when the facts hold it.
fn list_bar(facts: &GlanceFacts, list: &ListId) -> Option<GlanceBar> {
    facts
        .lists
        .iter()
        .find(|fact| &fact.list_id == list)
        .map(|fact| GlanceBar {
            bar_kind: GlanceBarKind::List,
            fact: GlanceFact::List {
                list_id: fact.list_id.clone(),
                list_name: fact.list_name.clone(),
                open_entry_count: fact.open_entry_count,
            },
            applies_at: None,
        })
}

/// At most three bars: the pinned bar first, then the device's kinds in its order.
pub fn pick_bars(choice: &GlanceChoice, facts: &GlanceFacts) -> Vec<GlanceBar> {
    let mut bars: Vec<GlanceBar> = Vec::new();
    fn place(bar: GlanceBar, bars: &mut Vec<GlanceBar>) {
        if bars.len() < MOST_BARS && !bars.contains(&bar) {
            bars.push(bar);
        }
    }
    let pinned = match &choice.pinned {
        Some(PinnedBar::Alarms) => alarm_bars(facts).into_iter().next(),
        Some(PinnedBar::UrgentItems) => urgent_bars(facts).into_iter().next(),
        Some(PinnedBar::List(list)) => list_bar(facts, list),
        None => None,
    };
    if let Some(bar) = pinned {
        place(bar, &mut bars);
    }
    for kind in &choice.kinds {
        let candidates = match kind {
            GlanceBarKind::Alarms => alarm_bars(facts),
            GlanceBarKind::UrgentItems => urgent_bars(facts),
            GlanceBarKind::List => choice
                .lists
                .iter()
                .filter_map(|list| list_bar(facts, list))
                .collect(),
        };
        for bar in candidates {
            place(bar, &mut bars);
        }
    }
    // A list chosen for the tablet always gets a bar, after its kinds, when a
    // place is free.
    for list in &choice.lists {
        if let Some(bar) = list_bar(facts, list) {
            place(bar, &mut bars);
        }
    }
    bars
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_choice() -> GlanceChoice {
        GlanceChoice {
            kinds: DEFAULT_KINDS.to_vec(),
            lists: Vec::new(),
            pinned: None,
        }
    }

    fn notification(id: &str, arrived_at: i64) -> NotificationFact {
        NotificationFact {
            notification_id: NotificationId(id.into()),
            title: id.into(),
            body: None,
            arrived_at: Timestamp(arrived_at),
        }
    }

    fn alarm(id: &str, due_at: i64) -> TimerFact {
        TimerFact {
            timer_id: TimerId(id.into()),
            label: None,
            is_alarm: true,
            due_at: Some(Timestamp(due_at)),
            order_at: Timestamp(due_at),
            ringing: false,
        }
    }

    fn shopping_list() -> ListFact {
        ListFact {
            list_id: ListId("shopping".into()),
            list_name: "Shopping".into(),
            open_entry_count: 2,
        }
    }

    #[test]
    fn a_chosen_list_gets_a_free_place_after_the_kinds() {
        let facts = GlanceFacts {
            timers: vec![alarm("a1", 100)],
            lists: vec![shopping_list()],
            ..GlanceFacts::default()
        };
        let choice = GlanceChoice {
            lists: vec![ListId("shopping".into())],
            ..default_choice()
        };
        let bars = pick_bars(&choice, &facts);
        assert_eq!(bars.len(), 2);
        assert!(matches!(bars[0].fact, GlanceFact::Alarm { .. }));
        assert_eq!(bars[1].bar_kind, GlanceBarKind::List);
    }

    #[test]
    fn a_ringing_timer_without_a_due_time_sends_no_time() {
        let ringing = TimerFact {
            is_alarm: false,
            ringing: true,
            due_at: None,
            order_at: Timestamp(7),
            ..alarm("t1", 0)
        };
        let facts = GlanceFacts {
            timers: vec![ringing],
            ..GlanceFacts::default()
        };
        let bars = pick_bars(&default_choice(), &facts);
        assert_eq!(bars[0].applies_at, None);
        assert!(matches!(
            bars[0].fact,
            GlanceFact::Timer {
                due_at: None,
                ringing: true,
                ..
            }
        ));
    }

    #[test]
    fn the_default_kinds_show_the_alarm_first_and_at_most_three_bars() {
        let facts = GlanceFacts {
            timers: vec![alarm("a1", 100)],
            notifications: (1..=4).map(|n| notification(&format!("n{n}"), n)).collect(),
            lists: Vec::new(),
        };
        let bars = pick_bars(&default_choice(), &facts);
        assert_eq!(bars.len(), 3);
        assert!(matches!(bars[0].fact, GlanceFact::Alarm { .. }));
        // Newest notification first.
        assert!(matches!(
            &bars[1].fact,
            GlanceFact::Notification { notification_id, .. } if notification_id.0 == "n4"
        ));
    }

    #[test]
    fn a_pinned_list_takes_one_place_and_the_rest_fill_to_three() {
        let facts = GlanceFacts {
            timers: vec![alarm("a1", 100), alarm("a2", 200)],
            notifications: vec![notification("n1", 1)],
            lists: vec![ListFact {
                list_id: ListId("shopping".into()),
                list_name: "Shopping".into(),
                open_entry_count: 2,
            }],
        };
        let choice = GlanceChoice {
            pinned: Some(PinnedBar::List(ListId("shopping".into()))),
            ..default_choice()
        };
        let bars = pick_bars(&choice, &facts);
        assert_eq!(bars.len(), 3);
        assert_eq!(bars[0].bar_kind, GlanceBarKind::List);
        assert!(matches!(&bars[1].fact, GlanceFact::Alarm { timer_id, .. } if timer_id.0 == "a1"));
        assert!(matches!(&bars[2].fact, GlanceFact::Alarm { timer_id, .. } if timer_id.0 == "a2"));
    }

    #[test]
    fn a_ringing_timer_comes_before_an_earlier_alarm() {
        let ringing = TimerFact {
            is_alarm: false,
            ringing: true,
            ..alarm("t1", 500)
        };
        let facts = GlanceFacts {
            timers: vec![alarm("a1", 100), ringing],
            ..GlanceFacts::default()
        };
        let bars = pick_bars(&default_choice(), &facts);
        assert!(matches!(
            bars[0].fact,
            GlanceFact::Timer { ringing: true, .. }
        ));
    }
}
