//! Rings what is due on this device, from its own copy: the desktop, the phone
//! and the web app all do it here.

use std::sync::Arc;

use heem_core::notifications::schedule::LocalCalendar;
use heem_core::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};
use heem_core::timers::{DeviceTimer, DeviceTimers, TimerId};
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

/// Ring what is due on the device of `generation`: write each ring and tell
/// `sink`. `is_heard` says whether the occurrence that was due at the first
/// moment is heard since the second. One that is not heard is left as it is:
/// nothing is written or reported. Every write checks that the store still holds
/// that sign-in.
///
/// The end of a snooze is reported only with `reports_snooze_return`, for a web
/// app: without that report the server rings the other devices.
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
    reports_snooze_return: bool,
) -> Result<(), PortError> {
    let timers = DeviceTimers::new(store.clone(), generation.device.clone());
    for timer in timers.due(now)? {
        let Some(due_at) = first_ring_due_at(&timer, now) else {
            // A snoozed occurrence rings again, once. The server knows the
            // snooze already.
            let Some(snooze) = timer.snoozed else {
                continue;
            };
            let (timer_id, until) = (&timer.timer_id, snooze.snoozed_until);
            if !is_heard(timer_id, snooze.due_at, until) {
                continue;
            }
            let ended = if reports_snooze_return {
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
        if !is_heard(&timer.timer_id, due_at, due_at) {
            continue;
        }
        // The same occurrence always has the same change id, so a resend is harmless.
        let change_id = ChangeId(format!("rang-{}-{}", timer.timer_id.0, due_at.0));
        let ring = timers.plan_local_ring(&timer.timer_id, due_at, now, change_id, cal)?;
        // The outbox row is the queue: the relay sends it to the server.
        if !store.ring_locally(due_at, &ring.timer_after, &ring.change, generation)? {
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
