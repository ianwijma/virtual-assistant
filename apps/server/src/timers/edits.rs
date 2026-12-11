//! The changes a device makes to a timer that is set: pause, resume, one more
//! minute, restart and a hand edit.

use heem_core::notifications::LocalCalendar;
use heem_core::timers::{TimerBook, TimerError, TimerId, timer_edit_from_changed};
use heem_protocol::ids::Timestamp;
use heem_protocol::notifications::NotificationId;
use heem_protocol::timers::{
    TIMER_CHANGED, TIMER_EXTENDED, TIMER_PAUSED, TIMER_RESTARTED, TIMER_RESUMED, TimerChanged,
    TimerExtended, TimerPaused, TimerRestarted, TimerResumed,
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
                .map(|()| Vec::new())
            }
        }
    }
}
