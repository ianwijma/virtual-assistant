//! The changes a device makes to a timer that is set: pause, resume, one more
//! minute, restart and a hand edit.

use heem_core::notifications::LocalCalendar;
use heem_core::timers::{
    Timer, TimerBook, TimerError, TimerId, TimerState, timer_edit_from_changed,
    timer_extended_payload, timer_paused_payload, timer_restarted_payload, timer_resumed_payload,
};
use heem_protocol::ids::Timestamp;
use heem_protocol::notifications::NotificationId;
use heem_protocol::timers::{
    TIMER_CHANGED, TIMER_EXTENDED, TIMER_PAUSED, TIMER_RESTARTED, TIMER_RESUMED, TimerChanged,
    TimerExtended, TimerMadeOn, TimerPaused, TimerRestarted, TimerResumed,
};

/// A change a device pushed for a timer, parsed. The due times and the time left
/// in it are the device's own (decision 1394).
pub(super) enum Edit {
    Changed(TimerChanged),
    Paused(TimerPaused),
    Resumed(TimerResumed),
    Extended(TimerExtended),
    Restarted(TimerRestarted),
}

impl Edit {
    /// The change in an event of this kind. None when the kind is not one of
    /// these or the payload is broken.
    pub(super) fn parse(kind: &str, data: &serde_json::Value) -> Option<Edit> {
        let data = data.clone();
        match kind {
            TIMER_CHANGED => serde_json::from_value(data).ok().map(Edit::Changed),
            TIMER_PAUSED => serde_json::from_value(data).ok().map(Edit::Paused),
            TIMER_RESUMED => serde_json::from_value(data).ok().map(Edit::Resumed),
            TIMER_EXTENDED => serde_json::from_value(data).ok().map(Edit::Extended),
            TIMER_RESTARTED => serde_json::from_value(data).ok().map(Edit::Restarted),
            _ => None,
        }
    }

    /// The timer the change is about.
    pub(super) fn timer_id(&self) -> TimerId {
        let id = match self {
            Edit::Changed(changed) => &changed.timer_id,
            Edit::Paused(paused) => &paused.timer_id,
            Edit::Resumed(resumed) => &resumed.timer_id,
            Edit::Extended(extended) => &extended.timer_id,
            Edit::Restarted(restarted) => &restarted.timer_id,
        };
        TimerId(id.0.clone())
    }

    /// The device and time the change says it was made on, if it says so.
    pub(super) fn made_on(&self) -> Option<&TimerMadeOn> {
        match self {
            Edit::Changed(changed) => changed.made_on.as_ref(),
            Edit::Paused(paused) => paused.made_on.as_ref(),
            Edit::Resumed(resumed) => resumed.made_on.as_ref(),
            Edit::Extended(extended) => extended.made_on.as_ref(),
            Edit::Restarted(restarted) => restarted.made_on.as_ref(),
        }
    }

    /// Whether the change fits the timer as it stands now: the lengths and
    /// times can be stored, the state-specific values are given, and a minute
    /// added agrees with the due time or the time left it comes with.
    pub(super) fn fits(&self, timer: &Timer) -> bool {
        const MAX: u64 = i64::MAX as u64;
        match self {
            Edit::Paused(paused) => paused.remaining_ms <= MAX,
            Edit::Resumed(_) | Edit::Restarted(_) => true,
            Edit::Extended(extended) => {
                let Ok(added) = i64::try_from(extended.added_ms) else {
                    return false;
                };
                match timer.state {
                    TimerState::Running => match (extended.next_due_at, timer.next_due_at) {
                        (Some(due), Some(old)) => old.0.checked_add(added) == Some(due.0),
                        _ => false,
                    },
                    TimerState::Paused => extended.remaining_ms.is_some_and(|left| {
                        left <= MAX
                            && timer
                                .remaining_ms
                                .unwrap_or(0)
                                .checked_add(extended.added_ms)
                                == Some(left)
                    }),
                    TimerState::Ringing | TimerState::Done => extended.next_due_at.is_some(),
                }
            }
            Edit::Changed(changed) => {
                if changed.duration_ms.is_some_and(|length| length > MAX)
                    || changed.remaining_ms.is_some_and(|left| left > MAX)
                {
                    return false;
                }
                if changed.duration_ms.is_none() {
                    return true;
                }
                match timer.state {
                    TimerState::Running => changed.next_due_at.is_some(),
                    TimerState::Paused => changed.remaining_ms.is_some(),
                    TimerState::Ringing | TimerState::Done => true,
                }
            }
        }
    }

    /// The payload to log once the change is made: the due time and the time
    /// left of the timer as the server now holds it, so devices and server
    /// agree. None when it cannot be written.
    pub(super) fn effective(&self, after: &Timer) -> Option<serde_json::Value> {
        match self {
            Edit::Paused(paused) => {
                let mut payload = timer_paused_payload(after)?;
                payload.made_on = paused.made_on.clone();
                serde_json::to_value(payload).ok()
            }
            Edit::Resumed(resumed) => {
                let mut payload = timer_resumed_payload(after)?;
                payload.made_on = resumed.made_on.clone();
                serde_json::to_value(payload).ok()
            }
            Edit::Restarted(restarted) => {
                let mut payload = timer_restarted_payload(after)?;
                payload.made_on = restarted.made_on.clone();
                serde_json::to_value(payload).ok()
            }
            Edit::Extended(extended) => {
                let mut payload = timer_extended_payload(after, extended.added_ms);
                payload.made_on = extended.made_on.clone();
                serde_json::to_value(payload).ok()
            }
            Edit::Changed(changed) => {
                let mut changed = changed.clone();
                changed.due_date = after.due_date;
                match after.state {
                    TimerState::Running | TimerState::Ringing => {
                        changed.next_due_at = after.next_due_at;
                        changed.remaining_ms = None;
                    }
                    TimerState::Paused => {
                        changed.next_due_at = None;
                        changed.remaining_ms = after.remaining_ms;
                    }
                    // Over: it waits for nothing.
                    TimerState::Done => {
                        changed.next_due_at = None;
                        changed.remaining_ms = None;
                    }
                }
                serde_json::to_value(changed).ok()
            }
        }
    }

    /// Make the change in the book. Returns the notifications of the rings it
    /// settled, or why the timer's state or kind does not allow it.
    pub(super) fn apply(
        &self,
        book: &mut TimerBook,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<Vec<NotificationId>, TimerError> {
        let id = self.timer_id();
        match self {
            Edit::Paused(paused) => book
                .pause(&id, Some(paused.remaining_ms), now)
                .map(|()| Vec::new()),
            Edit::Resumed(resumed) => book
                .resume(&id, Some(resumed.next_due_at), now)
                .map(|()| Vec::new()),
            Edit::Extended(extended) => {
                book.extend(&id, extended.next_due_at, extended.remaining_ms, now)
            }
            Edit::Restarted(restarted) => book.restart(&id, Some(restarted.next_due_at), now),
            Edit::Changed(changed) => {
                let edit = timer_edit_from_changed(changed);
                book.edit(
                    &id,
                    &edit,
                    changed.next_due_at,
                    changed.remaining_ms,
                    now,
                    cal,
                )
            }
        }
    }
}
