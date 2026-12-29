//! Stopping and snoozing a timer that rang on this device.

use std::sync::Arc;

use heem_core::ports::{PortError, PortErrorKind};
use heem_core::timers::TimerId;
use heem_core::timers::device::{DeviceTimerStore, DeviceTimers};
use heem_protocol::ids::{ChangeId, Timestamp};

use crate::storage::DeviceStore;

/// Stops the occurrence of a timer that was due at `due_at`, the one the Stop
/// button belongs to. The timer row and the stop change are written in one
/// store transaction, so a restart before the relay sends it loses nothing.
/// Returns false and writes nothing when that occurrence is not the one rung
/// here now (the timer has not rung here, or a later ring came since), has
/// moved on, or the sign-in changed. The page's `device_copy.timer_stop` calls
/// this. `stopped_at` is when the person pressed Stop. In a browser it counts
/// once the store says that it is saved.
pub fn stop_timer(
    store: &Arc<DeviceStore>,
    timer_id: &TimerId,
    due_at: Timestamp,
    stopped_at: Timestamp,
) -> Result<bool, PortError> {
    let Some(generation) = store.signed_in_generation()? else {
        return Ok(false);
    };
    let Some(before) = store
        .load_timers()?
        .into_iter()
        .find(|timer| &timer.timer_id == timer_id)
    else {
        return Ok(false);
    };
    if before.last_rang_due_at != Some(due_at) {
        return Ok(false);
    }
    let timers = DeviceTimers::new(store.clone(), generation.device.clone());
    // One change for each stop, so a resend is harmless, and one of what was
    // snoozed after an earlier stop is a new change. The server takes a second
    // stop of what is over for the first.
    let change_id = ChangeId(format!("stop-{}-{}-{}", timer_id.0, due_at.0, stopped_at.0));
    let stop = match timers.plan_local_stop(timer_id, due_at, stopped_at, change_id) {
        Ok(Some(stop)) => stop,
        // Another repeat rang, or the timer went, between the two reads:
        // that occurrence is not the one ringing here any more.
        Ok(None) => return Ok(false),
        Err(error) if matches!(error.kind, PortErrorKind::Refused | PortErrorKind::NotFound) => {
            return Ok(false);
        }
        Err(error) => return Err(error),
    };
    store.stop_locally(&before, &stop.timer_after, &stop.change, &generation)
}

/// Snoozes the occurrence of a timer that was due at `due_at`, the one the
/// Snooze button belongs to. It rings again after ten minutes, also while the
/// server cannot be reached. The snooze and its change are written in one store
/// transaction. Returns false and writes nothing when that occurrence is not
/// the one rung here now, or the sign-in changed. The page's
/// `device_copy.timer_snooze` calls this. In a browser it counts once the store
/// says that it is saved.
pub fn snooze_timer(
    store: &Arc<DeviceStore>,
    timer_id: &TimerId,
    due_at: Timestamp,
    now: Timestamp,
) -> Result<bool, PortError> {
    let Some(generation) = store.signed_in_generation()? else {
        return Ok(false);
    };
    let Some(before) = store
        .load_timers()?
        .into_iter()
        .find(|timer| &timer.timer_id == timer_id)
    else {
        return Ok(false);
    };
    let timers = DeviceTimers::new(store.clone(), generation.device.clone());
    // One change for each snooze, so a resend is harmless and a second snooze
    // of the same occurrence is a new change.
    let change_id = ChangeId(format!("snooze-{}-{}-{}", timer_id.0, due_at.0, now.0));
    let snooze = match timers.plan_local_snooze(timer_id, due_at, now, change_id) {
        Ok(snooze) => snooze,
        Err(error) if matches!(error.kind, PortErrorKind::Refused | PortErrorKind::NotFound) => {
            return Ok(false);
        }
        Err(error) => return Err(error),
    };
    store.snooze_locally(&before, &snooze.timer_after, &snooze.change, &generation)
}
