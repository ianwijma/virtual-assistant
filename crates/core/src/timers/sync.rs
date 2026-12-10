//! Timers as a device and a client see them: folded from log events, and the
//! changes a device sends for them.

use heem_protocol::ids::{ChangeId, LogId, Timestamp, Version};
use heem_protocol::sync::{Change, LogEvent};
use heem_protocol::timers::{
    TIMER_CANCELLED, TIMER_RANG, TIMER_RANG_ON_DEVICE, TIMER_SET, TIMER_STOPPED, TimerCancelled,
    TimerKind, TimerRang, TimerRangOnDevice, TimerSet, TimerState, TimerStopped,
};

use super::events::timer_key;
use super::model::TimerId;

/// One timer, as a client shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewTimer {
    /// The timer as it was set.
    pub set: TimerSet,
    /// The version of the timer: the position of the last event about it.
    pub version: Version,
    /// Where the timer is now.
    pub state: TimerState,
    /// The occurrences that rang, by the moment they were due.
    pub rang_due_at: Vec<Timestamp>,
    /// The occurrences that were stopped, by the moment they were due.
    pub stopped_due_at: Vec<Timestamp>,
}

impl ViewTimer {
    fn finish_occurrence(&mut self) {
        self.state = if self.set.repeat_days.is_empty() {
            TimerState::Done
        } else {
            TimerState::Running
        };
    }
}

/// The timers of the logs, folded from their events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimerView {
    timers: Vec<ViewTimer>,
}

impl TimerView {
    /// The view of these events, which are in log order.
    pub fn from_events(events: impl IntoIterator<Item = LogEvent>) -> Self {
        let mut view = Self::default();
        for event in events {
            view.apply(&event);
        }
        view
    }

    /// Take one more event into the view. Unknown kinds and broken payloads are ignored.
    pub fn apply(&mut self, event: &LogEvent) {
        let version = Version(event.seq.0);
        match event.kind.as_str() {
            TIMER_SET => {
                let Ok(set) = serde_json::from_value::<TimerSet>(event.data.clone()) else {
                    return;
                };
                if self.timer_mut(&set.timer_id.0).is_some() {
                    return;
                }
                self.timers.push(ViewTimer {
                    set,
                    version,
                    state: TimerState::Running,
                    rang_due_at: Vec::new(),
                    stopped_due_at: Vec::new(),
                });
            }
            TIMER_CANCELLED => {
                let Ok(cancelled) = serde_json::from_value::<TimerCancelled>(event.data.clone())
                else {
                    return;
                };
                self.timers
                    .retain(|timer| timer.set.timer_id != cancelled.timer_id);
            }
            TIMER_RANG => {
                let Ok(rang) = serde_json::from_value::<TimerRang>(event.data.clone()) else {
                    return;
                };
                if let Some(timer) = self.timer_mut(&rang.timer_id.0) {
                    timer.version = version;
                    if !timer.rang_due_at.contains(&rang.due_at) {
                        timer.rang_due_at.push(rang.due_at);
                    }
                    if timer.set.kind == TimerKind::Reminder {
                        timer.finish_occurrence();
                    } else {
                        timer.state = TimerState::Ringing;
                    }
                }
            }
            TIMER_RANG_ON_DEVICE => {
                let Ok(rang) = serde_json::from_value::<TimerRangOnDevice>(event.data.clone())
                else {
                    return;
                };
                if let Some(timer) = self.timer_mut(&rang.timer_id.0) {
                    timer.version = version;
                    if !timer.rang_due_at.contains(&rang.due_at) {
                        timer.rang_due_at.push(rang.due_at);
                    }
                    timer.finish_occurrence();
                }
            }
            TIMER_STOPPED => {
                let Ok(stopped) = serde_json::from_value::<TimerStopped>(event.data.clone()) else {
                    return;
                };
                if let Some(timer) = self.timer_mut(&stopped.timer_id.0) {
                    timer.version = version;
                    if !timer.stopped_due_at.contains(&stopped.due_at) {
                        timer.stopped_due_at.push(stopped.due_at);
                    }
                    timer.finish_occurrence();
                }
            }
            _ => {}
        }
    }

    /// Every timer, in the order they were set.
    pub fn timers(&self) -> &[ViewTimer] {
        &self.timers
    }

    /// The timer with this id.
    pub fn timer(&self, id: &TimerId) -> Option<&ViewTimer> {
        self.timers
            .iter()
            .find(|timer| timer.set.timer_id.0 == id.0)
    }

    fn timer_mut(&mut self, id: &str) -> Option<&mut ViewTimer> {
        self.timers
            .iter_mut()
            .find(|timer| timer.set.timer_id.0 == id)
    }
}

/// The change that sets a timer. It is a new record, so it is based on no version.
pub fn set_timer_change(change: ChangeId, log: LogId, set: &TimerSet) -> Change {
    Change {
        change,
        log,
        record_key: Some(timer_key(&TimerId(set.timer_id.0.clone()))),
        based_on: None,
        kind: TIMER_SET.to_string(),
        data: serde_json::to_value(set).unwrap_or_default(),
    }
}

/// The change that cancels a timer. It must be based on the version the device holds.
pub fn cancel_timer_change(
    change: ChangeId,
    log: LogId,
    id: &TimerId,
    based_on: Version,
) -> Change {
    let cancelled = TimerCancelled {
        timer_id: heem_protocol::ids::TimerId(id.0.clone()),
    };
    Change {
        change,
        log,
        record_key: Some(timer_key(id)),
        based_on: Some(based_on),
        kind: TIMER_CANCELLED.to_string(),
        data: serde_json::to_value(cancelled).unwrap_or_default(),
    }
}

/// The change that tells the server a device rang a timer itself. A ring is a
/// fact, not an edit, so it is based on no version.
pub fn rang_on_device_change(change: ChangeId, log: LogId, rang: &TimerRangOnDevice) -> Change {
    Change {
        change,
        log,
        record_key: Some(timer_key(&TimerId(rang.timer_id.0.clone()))),
        based_on: None,
        kind: TIMER_RANG_ON_DEVICE.to_string(),
        data: serde_json::to_value(rang).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::{DeviceId, Seq};

    use super::*;

    fn set(id: &str) -> TimerSet {
        TimerSet {
            timer_id: heem_protocol::ids::TimerId(id.into()),
            kind: TimerKind::Timer,
            label: "eggs".into(),
            set_by: None,
            set_on: DeviceId("d1".into()),
            ring_on: None,
            duration_ms: Some(60_000),
            minute_of_day: None,
            repeat_days: Vec::new(),
            started_at: Some(Timestamp(0)),
            next_due_at: Some(Timestamp(60_000)),
        }
    }

    fn event(seq: u64, change: Change) -> LogEvent {
        LogEvent {
            seq: Seq(seq),
            kind: change.kind,
            record_key: change.record_key,
            by: None,
            at: Timestamp(0),
            data: change.data,
        }
    }

    #[test]
    fn view_holds_a_set_timer_and_drops_a_cancelled_one() {
        let set_a = set_timer_change(ChangeId("c1".into()), LogId::Household, &set("a"));
        let set_b = set_timer_change(ChangeId("c2".into()), LogId::Household, &set("b"));
        let cancel_a = cancel_timer_change(
            ChangeId("c3".into()),
            LogId::Household,
            &TimerId("a".into()),
            Version(1),
        );
        let view = TimerView::from_events([event(1, set_a), event(2, set_b), event(3, cancel_a)]);
        assert_eq!(view.timers().len(), 1);
        let timer = view.timer(&TimerId("b".into())).unwrap();
        assert_eq!(timer.version, Version(2));
        assert_eq!(timer.state, TimerState::Running);
    }

    #[test]
    fn view_marks_a_ring_on_a_device() {
        let rang = TimerRangOnDevice {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            due_at: Timestamp(60_000),
            device: DeviceId("d1".into()),
            rang_at: Timestamp(60_100),
        };
        let view = TimerView::from_events([
            event(
                1,
                set_timer_change(ChangeId("c1".into()), LogId::Household, &set("a")),
            ),
            event(
                2,
                rang_on_device_change(ChangeId("c2".into()), LogId::Household, &rang),
            ),
        ]);
        let timer = view.timer(&TimerId("a".into())).unwrap();
        assert_eq!(timer.rang_due_at, vec![Timestamp(60_000)]);
        assert_eq!(timer.state, TimerState::Done);
    }
}
