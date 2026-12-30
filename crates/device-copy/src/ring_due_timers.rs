//! Rings what is due on this device, from its own copy: the desktop, the phone
//! and the web app all do it here.

use std::sync::Arc;

use heem_core::notifications::schedule::LocalCalendar;
use heem_core::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};
use heem_core::timers::{DeviceTimer, DeviceTimers, TimerId, next_repeat};
use heem_protocol::ids::{ChangeId, Timestamp};

use crate::storage::DeviceStore;
use crate::storage::signed_in_device::SignedInGeneration;

/// A timer that rings now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ringing {
    /// The timer's id.
    pub timer_id: String,
    /// What the person called it.
    pub label: String,
    /// The moment this occurrence was due, in milliseconds since 1970.
    pub due_at: i64,
}

/// Where a ringing timer goes.
pub trait RingSink: SendOutsideWasm + SyncOutsideWasm {
    /// A timer rings.
    fn ring(&self, ringing: Ringing);
}

/// The occurrence of this timer that is due and did not ring yet. It goes before
/// an older one that was snoozed.
pub(crate) fn first_ring_due_at(timer: &DeviceTimer, now: Timestamp) -> Option<Timestamp> {
    timer
        .next_due_at
        .filter(|due| *due <= now && timer.last_rang_due_at != Some(*due))
}

/// The last occurrence of this timer that is due and did not ring yet. Of one that
/// repeats and was missed, a later one takes the place of the one before.
pub(crate) fn last_missed_due_at(
    timer: &DeviceTimer,
    now: Timestamp,
    cal: &dyn LocalCalendar,
) -> Option<Timestamp> {
    /// A repeat comes at least once in this time.
    const LONGEST_REPEAT_MS: i64 = 8 * 86_400_000;
    let mut last = first_ring_due_at(timer, now)?;
    let Some(minute) = timer
        .minute_of_day
        .filter(|_| !timer.repeat_days.is_empty())
    else {
        return Some(last);
    };
    let after = |at| next_repeat(minute, &timer.repeat_days, at, cal);
    let mut next = after(last.max(Timestamp(now.0 - LONGEST_REPEAT_MS)));
    while next <= now {
        last = next;
        next = after(last);
    }
    Some(last)
}

/// Ring what is due on the device of `generation`: write each ring and tell
/// `sink`. `is_heard` says whether the occurrence that was due at the first
/// moment is heard since the second. One that is not heard is left as it is:
/// nothing is written or reported. Every write checks that the store still holds
/// that sign-in.
///
/// Two things are only `for_web_app`, which may stay silent for days. It reports
/// the end of a snooze: without that the server rings the other devices. And it
/// rings the last occurrence that was missed, not the first.
///
/// It waits for nothing, so in a browser nothing comes in between its writes. In
/// a browser they count once the store says that they are saved.
pub fn ring_due_timers(
    store: &Arc<DeviceStore>,
    generation: &SignedInGeneration,
    now: Timestamp,
    cal: &dyn LocalCalendar,
    is_heard: &dyn Fn(&TimerId, Timestamp, Timestamp) -> bool,
    sink: &dyn RingSink,
    for_web_app: bool,
) -> Result<(), PortError> {
    let timers = DeviceTimers::new(store.clone(), generation.device.clone());
    for timer in timers.due(now)? {
        let Some(waits_for) = first_ring_due_at(&timer, now) else {
            // A snoozed occurrence rings again, once. The server knows the
            // snooze already.
            let Some(snooze) = timer.snoozed else {
                continue;
            };
            let (timer_id, until) = (&timer.timer_id, snooze.snoozed_until);
            if !is_heard(timer_id, snooze.due_at, until) {
                continue;
            }
            let ended = if for_web_app {
                // Each snooze has its own change, and a resend is the same one.
                let change_id = ChangeId(format!(
                    "rang-{}-{}-{}",
                    timer_id.0, snooze.due_at.0, until.0
                ));
                let ring = timers.plan_reported_snooze_return(timer_id, now, change_id)?;
                store.end_snooze_with_report(timer_id, until, now, &ring.change, generation)?
            } else {
                store.end_snooze(timer_id, until, now, generation)?
            };
            if ended {
                sink.ring(Ringing {
                    timer_id: timer.timer_id.0,
                    label: timer.label,
                    due_at: snooze.due_at.0,
                });
            }
            continue;
        };
        let last_missed = for_web_app.then(|| last_missed_due_at(&timer, now, cal));
        let due_at = last_missed.flatten().unwrap_or(waits_for);
        if !is_heard(&timer.timer_id, due_at, due_at) {
            continue;
        }
        // The same occurrence always has the same change id, so a resend is harmless.
        let change_id = ChangeId(format!("rang-{}-{}", timer.timer_id.0, due_at.0));
        let ring =
            timers.plan_later_ring(&timer.timer_id, waits_for, due_at, now, change_id, cal)?;
        // The outbox row is the queue: the relay sends it to the server.
        if !store.ring_locally(waits_for, &ring.timer_after, &ring.change, generation)? {
            continue;
        }
        sink.ring(Ringing {
            timer_id: timer.timer_id.0,
            label: timer.label,
            due_at: due_at.0,
        });
    }
    Ok(())
}
