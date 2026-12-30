//! Timers as a device and a client see them: folded from log events, and the
//! changes a device sends for them.

use heem_protocol::ids::{ChangeId, LogId, Timestamp, Version};
use heem_protocol::sync::{Change, LogEvent};
use heem_protocol::timers::{
    TIMER_CANCELLED, TIMER_CHANGED, TIMER_EXTENDED, TIMER_PAUSED, TIMER_RANG,
    TIMER_RANG_AFTER_SNOOZE, TIMER_RANG_ON_DEVICE, TIMER_RESTARTED, TIMER_RESUMED, TIMER_SET,
    TIMER_SNOOZED_ON_DEVICE, TIMER_STOPPED, TimerCancelled, TimerChanged, TimerExtended, TimerKind,
    TimerPaused, TimerRang, TimerRangAfterSnooze, TimerRangOnDevice, TimerRestarted, TimerResumed,
    TimerSet, TimerSnoozedOnDevice, TimerState, TimerStopped,
};

use crate::notifications::schedule::{LocalCalendar, Weekday};

use super::events::{core_weekday, timer_key};
use super::model::TimerId;
use super::schedule::next_repeat;

/// One timer, as a client shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewTimer {
    /// The timer as it was set.
    pub set: TimerSet,
    /// The version of the timer: the position of the last event about it.
    pub version: Version,
    /// Where the timer is now.
    pub state: TimerState,
    /// The occurrence the timer waits for, as the server counts it: it moves
    /// on to the next repeat when an occurrence rings. None when there is none.
    pub next_due_at: Option<Timestamp>,
    /// The time left of a paused timer. None unless the timer is paused.
    pub remaining_ms: Option<u64>,
    /// The occurrences that rang, by the moment they were due.
    pub rang_due_at: Vec<Timestamp>,
    /// The occurrences that were stopped, by the moment they were due.
    pub stopped_due_at: Vec<Timestamp>,
    /// False for an alarm that is switched off. It has no next occurrence.
    pub switched_on: bool,
}

impl ViewTimer {
    /// The timer counts down to `due`.
    fn run_until(&mut self, due: Timestamp) {
        self.state = TimerState::Running;
        self.next_due_at = Some(due);
        self.remaining_ms = None;
    }

    /// Take a hand edit in. The next due time and the time left are the ones
    /// the editing device worked out.
    fn change(&mut self, changed: TimerChanged) {
        if let Some(label) = changed.label {
            self.set.label = label;
        }
        if let Some(length) = changed.duration_ms {
            self.set.duration_ms = Some(length);
        }
        if let Some(minute) = changed.minute_of_day {
            self.set.minute_of_day = Some(minute);
        }
        // The event always says which day it has after the edit.
        self.set.due_date = changed.due_date;
        let repeat_cleared = changed.repeat_days.as_ref().is_some_and(Vec::is_empty);
        if let Some(days) = changed.repeat_days {
            self.set.repeat_days = days;
        }
        match changed.ring_on {
            Some(heem_protocol::timers::TimerRingPlace::SetOnDevice) => {
                self.set.ring_on = Some(self.set.set_on.clone());
            }
            Some(heem_protocol::timers::TimerRingPlace::Device { device_id }) => {
                self.set.ring_on = Some(device_id);
            }
            None => {}
        }
        if let Some(on) = changed.switched_on {
            self.switched_on = on;
        }
        match self.state {
            TimerState::Paused => {
                if changed.remaining_ms.is_some() {
                    self.remaining_ms = changed.remaining_ms;
                }
            }
            TimerState::Running | TimerState::Ringing => {
                if changed.switched_on == Some(false) {
                    // An alarm that is off has no next occurrence; its ring ends as
                    // a stop ends it.
                    self.next_due_at = None;
                    if self.state == TimerState::Ringing {
                        self.state = if self.set.repeat_days.is_empty() {
                            TimerState::Done
                        } else {
                            TimerState::Running
                        };
                    }
                } else if changed.next_due_at.is_some() {
                    self.next_due_at = changed.next_due_at;
                    // A running timer restarted by the edit is running; a ringing
                    // repeat keeps ringing until it is stopped.
                    if self.state == TimerState::Running {
                        self.remaining_ms = None;
                    }
                } else if repeat_cleared && self.state == TimerState::Ringing {
                    // No repeat is left: no occurrence follows the one that rings.
                    self.next_due_at = None;
                }
            }
            TimerState::Done => {
                // A finished one-shot alarm switched on again waits for the next
                // occurrence the server counted. A finished reminder has no
                // switch: a new day or time sets it again.
                if (changed.switched_on == Some(true) || self.set.kind == TimerKind::Reminder)
                    && let Some(due) = changed.next_due_at
                {
                    self.run_until(due);
                }
            }
        }
    }

    fn finish_occurrence(&mut self) {
        self.state = if self.next_due_at.is_none() {
            TimerState::Done
        } else {
            TimerState::Running
        };
    }

    /// The server rang the occurrence due at `due_at` and says which one
    /// follows. The server's value is adopted, not computed. A ring of an
    /// older occurrence than the latest one leaves the timer alone.
    ///
    /// A desktop whose fixed-offset calendar differs from the household's can
    /// still compute a different repeat while it is offline, until the
    /// server's event arrives.
    fn adopt_server_next(
        &mut self,
        due_at: Timestamp,
        next_due_at: Option<Timestamp>,
        ringing: bool,
    ) {
        if self.next_due_at == Some(due_at) {
            self.next_due_at = next_due_at;
            self.state = if ringing {
                TimerState::Ringing
            } else if next_due_at.is_some() {
                TimerState::Running
            } else {
                TimerState::Done
            };
        } else if self.is_latest_ring(due_at) && self.occurrence_is_current() {
            self.next_due_at = next_due_at;
            // It rang on a device before, and rings elsewhere after a snooze there.
            if ringing {
                self.state = TimerState::Ringing;
            }
        }
    }

    /// Whether a report about the latest occurrence that rang may still change
    /// the timer. Not after a pause, nor after a restart of a timer, which
    /// waits for its own due time now.
    fn occurrence_is_current(&self) -> bool {
        match self.state {
            TimerState::Paused => false,
            TimerState::Running => self.set.kind != TimerKind::Timer,
            TimerState::Ringing | TimerState::Done => true,
        }
    }

    /// Whether `due_at` is the latest occurrence that rang.
    fn is_latest_ring(&self, due_at: Timestamp) -> bool {
        self.rang_due_at.iter().max() == Some(&due_at)
    }

    /// The occurrence due at `due_at` rang, which the timer was waiting for.
    /// Moves on to the next repeat after it, counted as the server does.
    /// `ringing` is false when the occurrence needs no stopping.
    fn move_past(&mut self, due_at: Timestamp, ringing: bool, cal: &dyn LocalCalendar) {
        let repeat_days: Vec<Weekday> = self
            .set
            .repeat_days
            .iter()
            .map(|day| core_weekday(*day))
            .collect();
        match self.set.minute_of_day {
            Some(minute) if !repeat_days.is_empty() => {
                self.next_due_at = Some(next_repeat(minute, &repeat_days, due_at, cal));
                self.state = if ringing {
                    TimerState::Ringing
                } else {
                    TimerState::Running
                };
            }
            _ => {
                self.next_due_at = None;
                self.state = if ringing {
                    TimerState::Ringing
                } else {
                    TimerState::Done
                };
            }
        }
    }
}

/// The timers of the logs, folded from their events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimerView {
    timers: Vec<ViewTimer>,
}

impl TimerView {
    /// The view of these events, which are in log order.
    pub fn from_events(
        events: impl IntoIterator<Item = LogEvent>,
        cal: &dyn LocalCalendar,
    ) -> Self {
        let mut view = Self::default();
        for event in events {
            view.apply(&event, cal);
        }
        view
    }

    /// Take one more event into the view. Unknown kinds and broken payloads are
    /// ignored. A report about an older occurrence changes no state.
    pub fn apply(&mut self, event: &LogEvent, cal: &dyn LocalCalendar) {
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
                    next_due_at: set.next_due_at,
                    set,
                    version,
                    state: TimerState::Running,
                    remaining_ms: None,
                    rang_due_at: Vec::new(),
                    stopped_due_at: Vec::new(),
                    switched_on: true,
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
                    let ringing = timer.set.kind != TimerKind::Reminder;
                    timer.adopt_server_next(rang.due_at, rang.next_due_at, ringing);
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
                    if timer.next_due_at == Some(rang.due_at) {
                        timer.move_past(rang.due_at, false, cal);
                    } else if timer.state == TimerState::Ringing
                        && timer.is_latest_ring(rang.due_at)
                    {
                        timer.finish_occurrence();
                    }
                }
            }
            TIMER_RANG_AFTER_SNOOZE => {
                let Ok(rang) = serde_json::from_value::<TimerRangAfterSnooze>(event.data.clone())
                else {
                    return;
                };
                if let Some(timer) = self.timer_mut(&rang.timer_id.0) {
                    timer.version = version;
                    if timer.state == TimerState::Ringing && timer.is_latest_ring(rang.due_at) {
                        timer.finish_occurrence();
                    }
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
                    if (timer.is_latest_ring(stopped.due_at) && timer.occurrence_is_current())
                        || timer.next_due_at == Some(stopped.due_at)
                    {
                        timer.next_due_at = stopped.next_due_at;
                        timer.finish_occurrence();
                    }
                }
            }
            TIMER_PAUSED => {
                let Ok(paused) = serde_json::from_value::<TimerPaused>(event.data.clone()) else {
                    return;
                };
                if let Some(timer) = self.timer_mut(&paused.timer_id.0) {
                    timer.version = version;
                    timer.state = TimerState::Paused;
                    timer.next_due_at = None;
                    timer.remaining_ms = Some(paused.remaining_ms);
                }
            }
            TIMER_RESUMED => {
                let Ok(resumed) = serde_json::from_value::<TimerResumed>(event.data.clone()) else {
                    return;
                };
                if let Some(timer) = self.timer_mut(&resumed.timer_id.0) {
                    timer.version = version;
                    timer.run_until(resumed.next_due_at);
                }
            }
            TIMER_RESTARTED => {
                let Ok(restarted) = serde_json::from_value::<TimerRestarted>(event.data.clone())
                else {
                    return;
                };
                if let Some(timer) = self.timer_mut(&restarted.timer_id.0) {
                    timer.version = version;
                    timer.run_until(restarted.next_due_at);
                }
            }
            TIMER_EXTENDED => {
                let Ok(extended) = serde_json::from_value::<TimerExtended>(event.data.clone())
                else {
                    return;
                };
                if let Some(timer) = self.timer_mut(&extended.timer_id.0) {
                    timer.version = version;
                    match (extended.next_due_at, extended.remaining_ms) {
                        (Some(due), _) => timer.run_until(due),
                        (None, Some(left)) => timer.remaining_ms = Some(left),
                        (None, None) => {}
                    }
                }
            }
            TIMER_CHANGED => {
                let Ok(changed) = serde_json::from_value::<TimerChanged>(event.data.clone()) else {
                    return;
                };
                if let Some(timer) = self.timer_mut(&changed.timer_id.0) {
                    timer.version = version;
                    timer.change(changed);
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
        creates_record: true,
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
        creates_record: false,
        kind: TIMER_CANCELLED.to_string(),
        data: serde_json::to_value(cancelled).unwrap_or_default(),
    }
}

/// A change to a timer that was already set. It must be based on the version the
/// device holds.
fn edit_change(
    change: ChangeId,
    log: LogId,
    id: &heem_protocol::ids::TimerId,
    based_on: Version,
    kind: &str,
    data: serde_json::Value,
) -> Change {
    Change {
        change,
        log,
        record_key: Some(timer_key(&TimerId(id.0.clone()))),
        based_on: Some(based_on),
        creates_record: false,
        kind: kind.to_string(),
        data,
    }
}

/// The change that edits a timer by hand.
pub fn change_timer_change(
    change: ChangeId,
    log: LogId,
    based_on: Version,
    changed: &TimerChanged,
) -> Change {
    let data = serde_json::to_value(changed).unwrap_or_default();
    edit_change(
        change,
        log,
        &changed.timer_id,
        based_on,
        TIMER_CHANGED,
        data,
    )
}

/// The change that pauses a timer.
pub fn pause_timer_change(
    change: ChangeId,
    log: LogId,
    based_on: Version,
    paused: &TimerPaused,
) -> Change {
    let data = serde_json::to_value(paused).unwrap_or_default();
    edit_change(change, log, &paused.timer_id, based_on, TIMER_PAUSED, data)
}

/// The change that resumes a paused timer.
pub fn resume_timer_change(
    change: ChangeId,
    log: LogId,
    based_on: Version,
    resumed: &TimerResumed,
) -> Change {
    let data = serde_json::to_value(resumed).unwrap_or_default();
    edit_change(
        change,
        log,
        &resumed.timer_id,
        based_on,
        TIMER_RESUMED,
        data,
    )
}

/// The change that gives a timer more time.
pub fn extend_timer_change(
    change: ChangeId,
    log: LogId,
    based_on: Version,
    extended: &TimerExtended,
) -> Change {
    let data = serde_json::to_value(extended).unwrap_or_default();
    edit_change(
        change,
        log,
        &extended.timer_id,
        based_on,
        TIMER_EXTENDED,
        data,
    )
}

/// The change that restarts a timer at its full length.
pub fn restart_timer_change(
    change: ChangeId,
    log: LogId,
    based_on: Version,
    restarted: &TimerRestarted,
) -> Change {
    let data = serde_json::to_value(restarted).unwrap_or_default();
    edit_change(
        change,
        log,
        &restarted.timer_id,
        based_on,
        TIMER_RESTARTED,
        data,
    )
}

/// The change that stops a ringing occurrence. It is based on the version the
/// device holds: `Version(0)` for a timer the device set and has not yet seen
/// back from the server.
pub fn stop_timer_change(
    change: ChangeId,
    log: LogId,
    based_on: Version,
    stopped: &TimerStopped,
) -> Change {
    let data = serde_json::to_value(stopped).unwrap_or_default();
    edit_change(
        change,
        log,
        &stopped.timer_id,
        based_on,
        TIMER_STOPPED,
        data,
    )
}

/// The change that tells the server a device rang a timer itself. A ring is a
/// fact, not an edit, so it is based on no version.
pub fn rang_on_device_change(change: ChangeId, log: LogId, rang: &TimerRangOnDevice) -> Change {
    Change {
        change,
        log,
        record_key: Some(timer_key(&TimerId(rang.timer_id.0.clone()))),
        based_on: None,
        creates_record: false,
        kind: TIMER_RANG_ON_DEVICE.to_string(),
        data: serde_json::to_value(rang).unwrap_or_default(),
    }
}

/// The change that tells the server a device snoozed a ring itself. A snooze is
/// a fact, like a ring, so it is based on no version.
pub fn snoozed_on_device_change(
    change: ChangeId,
    log: LogId,
    snoozed: &TimerSnoozedOnDevice,
) -> Change {
    Change {
        change,
        log,
        record_key: Some(timer_key(&TimerId(snoozed.timer_id.0.clone()))),
        based_on: None,
        creates_record: false,
        kind: TIMER_SNOOZED_ON_DEVICE.to_string(),
        data: serde_json::to_value(snoozed).unwrap_or_default(),
    }
}

/// The change that tells the server a device rang a timer again after its
/// snooze. It is a fact, like a ring, so it is based on no version.
pub fn rang_after_snooze_change(
    change: ChangeId,
    log: LogId,
    rang: &TimerRangAfterSnooze,
) -> Change {
    Change {
        change,
        log,
        record_key: Some(timer_key(&TimerId(rang.timer_id.0.clone()))),
        based_on: None,
        creates_record: false,
        kind: TIMER_RANG_AFTER_SNOOZE.to_string(),
        data: serde_json::to_value(rang).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::{DeviceId, Seq};
    use heem_protocol::timers::Weekday;

    use super::*;
    use crate::notifications::schedule::FixedOffsetCalendar;

    const CAL: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 0 };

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
            due_date: None,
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
        let view =
            TimerView::from_events([event(1, set_a), event(2, set_b), event(3, cancel_a)], &CAL);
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
        let view = TimerView::from_events(
            [
                event(
                    1,
                    set_timer_change(ChangeId("c1".into()), LogId::Household, &set("a")),
                ),
                event(
                    2,
                    rang_on_device_change(ChangeId("c2".into()), LogId::Household, &rang),
                ),
            ],
            &CAL,
        );
        let timer = view.timer(&TimerId("a".into())).unwrap();
        assert_eq!(timer.rang_due_at, vec![Timestamp(60_000)]);
        assert_eq!(timer.state, TimerState::Done);
    }

    #[test]
    fn view_ignores_a_late_report_for_an_older_occurrence() {
        const DAY_MS: i64 = 86_400_000;
        const EIGHT_MS: i64 = 8 * 3_600_000;
        let mut daily = set("a");
        daily.kind = TimerKind::Alarm;
        daily.duration_ms = None;
        daily.minute_of_day = Some(480);
        daily.repeat_days = vec![
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Wednesday,
            Weekday::Thursday,
            Weekday::Friday,
            Weekday::Saturday,
            Weekday::Sunday,
        ];
        let day_one = Timestamp(DAY_MS + EIGHT_MS);
        let day_two = Timestamp(2 * DAY_MS + EIGHT_MS);
        daily.next_due_at = Some(day_one);
        let rang = |due_at| TimerRang {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            due_at,
            notification_id: heem_protocol::notifications::NotificationId("n".into()),
            rang_at: due_at,
            next_due_at: Some(Timestamp(due_at.0 + DAY_MS)),
            in_place_of: None,
        };
        let stopped = TimerStopped {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            due_at: day_one,
            next_due_at: Some(day_two),
            stopped_by_person: false,
            stopped_at: None,
        };
        let log_event = |seq, kind: &str, data| LogEvent {
            seq: Seq(seq),
            kind: kind.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: Timestamp(0),
            data,
        };
        let view = TimerView::from_events(
            [
                event(
                    1,
                    set_timer_change(ChangeId("c1".into()), LogId::Household, &daily),
                ),
                log_event(2, TIMER_RANG, serde_json::to_value(rang(day_one)).unwrap()),
                log_event(3, TIMER_RANG, serde_json::to_value(rang(day_two)).unwrap()),
                // Day one's stop arrives late, while day two rings.
                log_event(4, TIMER_STOPPED, serde_json::to_value(stopped).unwrap()),
            ],
            &CAL,
        );
        let timer = view.timer(&TimerId("a".into())).unwrap();
        assert_eq!(timer.state, TimerState::Ringing);
        assert_eq!(timer.next_due_at, Some(Timestamp(3 * DAY_MS + EIGHT_MS)));
    }

    #[test]
    fn a_stop_before_any_ring_moves_the_view_on() {
        const DAY_MS: i64 = 86_400_000;
        let first = Timestamp(DAY_MS + 8 * 3_600_000);
        let mut daily = set("a");
        daily.kind = TimerKind::Alarm;
        daily.duration_ms = None;
        daily.minute_of_day = Some(480);
        daily.repeat_days = vec![Weekday::Monday];
        daily.next_due_at = Some(first);
        let view_after_stop = |next_due_at| {
            let stopped = TimerStopped {
                timer_id: heem_protocol::ids::TimerId("a".into()),
                due_at: first,
                next_due_at,
                stopped_by_person: false,
                stopped_at: None,
            };
            TimerView::from_events(
                [
                    event(
                        1,
                        set_timer_change(ChangeId("c1".into()), LogId::Household, &daily),
                    ),
                    LogEvent {
                        seq: Seq(2),
                        kind: TIMER_STOPPED.into(),
                        record_key: Some("timer:a".into()),
                        by: None,
                        at: Timestamp(0),
                        data: serde_json::to_value(stopped).unwrap(),
                    },
                ],
                &CAL,
            )
        };
        let next = Timestamp(first.0 + 7 * DAY_MS);
        let view = view_after_stop(Some(next));
        let timer = view.timer(&TimerId("a".into())).unwrap();
        assert_eq!(timer.next_due_at, Some(next));
        assert_eq!(timer.state, TimerState::Running);
        let view = view_after_stop(None);
        let timer = view.timer(&TimerId("a".into())).unwrap();
        assert_eq!(timer.next_due_at, None);
        assert_eq!(timer.state, TimerState::Done);
    }
}
