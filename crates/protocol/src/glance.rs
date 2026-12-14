//! Glance bars: the few facts an idle household tablet shows.
//!
//! The server works the bars out and sends them to one device. A running timer
//! keeps counting on the tablet from its `due_at`, without asking again.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{ListId, TimerId, Timestamp};
use crate::notifications::NotificationId;

/// What kind of bar it is. The same values as the settings columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GlanceBarKind {
    /// An alarm or a running timer.
    Alarms,
    /// A notification that needs attention.
    UrgentItems,
    /// A chosen household list.
    List,
}

/// The one fact a bar shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "fact_kind", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum GlanceFact {
    /// An alarm.
    Alarm {
        /// The alarm.
        timer_id: TimerId,
        /// What it is called, when it has a name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        label: Option<String>,
        /// When it rings next. A repeating alarm that rings now already shows
        /// its next time.
        due_at: Timestamp,
        /// It is ringing now.
        ringing: bool,
    },
    /// A running or ringing timer. The tablet counts down from `due_at` itself.
    Timer {
        /// The timer.
        timer_id: TimerId,
        /// What it is called, when it has a name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        label: Option<String>,
        /// When it rings. Absent for a ringing timer with no next due time: the
        /// tablet shows it as ringing, without a clock time.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        due_at: Option<Timestamp>,
        /// It is ringing now.
        ringing: bool,
    },
    /// A household notification that needs attention.
    Notification {
        /// The notification.
        notification_id: NotificationId,
        /// Its title.
        title: String,
        /// Its text, when it has some.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        body: Option<String>,
    },
    /// A chosen household list.
    List {
        /// The list.
        list_id: ListId,
        /// Its name.
        list_name: String,
        /// How many entries are not ticked.
        open_entry_count: u32,
    },
}

/// One bar on the tablet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GlanceBar {
    /// What kind of bar it is.
    pub bar_kind: GlanceBarKind,
    /// The fact it shows.
    pub fact: GlanceFact,
    /// The time the bar applies to: the due time of an alarm or timer, the time a
    /// notification arrived. Absent for a list, and for a ringing timer with no
    /// next due time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub applies_at: Option<Timestamp>,
}

/// Server to one household device with an idle screen: the bars to show now.
/// It replaces the bars it had.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GlanceBarsChanged {
    /// At most three, in the order the tablet shows them.
    pub bars: Vec<GlanceBar>,
}

impl Message for GlanceBarsChanged {
    const TYPE: &'static str = "glance.bars";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glance_bars_round_trip() {
        let message = GlanceBarsChanged {
            bars: vec![
                GlanceBar {
                    bar_kind: GlanceBarKind::Alarms,
                    fact: GlanceFact::Alarm {
                        timer_id: TimerId("t1".into()),
                        label: None,
                        due_at: Timestamp(9),
                        ringing: true,
                    },
                    applies_at: Some(Timestamp(9)),
                },
                GlanceBar {
                    bar_kind: GlanceBarKind::UrgentItems,
                    fact: GlanceFact::Notification {
                        notification_id: NotificationId("n1".into()),
                        title: "Door".into(),
                        body: None,
                    },
                    applies_at: Some(Timestamp(5)),
                },
                GlanceBar {
                    bar_kind: GlanceBarKind::Alarms,
                    fact: GlanceFact::Timer {
                        timer_id: TimerId("t2".into()),
                        label: None,
                        due_at: None,
                        ringing: true,
                    },
                    applies_at: None,
                },
            ],
        };
        let json = serde_json::to_string(&message).unwrap();
        assert!(json.contains(r#""fact_kind":"alarm""#));
        assert!(json.contains(r#""bar_kind":"urgent_items""#));
        assert_eq!(
            serde_json::from_str::<GlanceBarsChanged>(&json).unwrap(),
            message
        );
    }
}
