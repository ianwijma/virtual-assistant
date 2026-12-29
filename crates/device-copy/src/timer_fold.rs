//! The device's copy of the timers: the timer events that sync has saved are
//! folded into the device's timer tables. Nothing here rings.

use std::sync::Arc;

use heem_core::notifications::schedule::LocalCalendar;
use heem_core::ports::PortError;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::sync::SyncClient;
use heem_core::timers::device::DeviceTimer;
use heem_core::timers::{DeviceTimers, TimerId};
use heem_protocol::ids::{LogId, Seq, Timestamp};
use heem_protocol::sync::LogEvent;

use crate::storage::DeviceStore;
use crate::storage::batch_timers::BatchTimers;
use crate::storage::signed_in_device::SignedInGeneration;

/// Hears of an event of a log.
pub type OnTimerEvent = dyn Fn(&LogEvent) + Send + Sync;

/// Take the saved events that are not in the timer copy yet into it, log by
/// log. `on_event` is told of each event once it is taken in. Returns false,
/// and stops, when the store no longer holds the sign-in `generation`. In a
/// browser it counts once the store says that it is saved.
///
/// One at a time for each store: two at once would take the same events in.
pub async fn fold_timer_events(
    store: &DeviceStore,
    sync: &SyncClient,
    generation: &SignedInGeneration,
    now: Timestamp,
    cal: &dyn LocalCalendar,
    on_event: Option<&OnTimerEvent>,
) -> Result<bool, PortError> {
    for position in ReadPositionStore::all(store).await? {
        if !fold_log(store, sync, generation, &position.log, now, cal, on_event).await? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Takes one log's new events into the timer copy: works out the rows in
/// memory, then writes them and the log's apply position in one
/// transaction. False when the store no longer holds the sign-in `generation`.
async fn fold_log(
    store: &DeviceStore,
    sync: &SyncClient,
    generation: &SignedInGeneration,
    log: &LogId,
    now: Timestamp,
    cal: &dyn LocalCalendar,
    on_event: Option<&OnTimerEvent>,
) -> Result<bool, PortError> {
    let after = store.timer_applied_seq(log)?.unwrap_or(Seq(0));
    let events = sync.events(log, after).await?;
    let Some(last) = events.iter().map(|event| event.seq).max() else {
        return Ok(true);
    };
    // From here to the write no refused change is taken off a row.
    let _fold = store.timer_fold();
    // A timer the person cancelled here, and the server has not settled,
    // still takes the server's events: if the cancel is refused it comes back
    // as the server has it.
    let batch = Arc::new(BatchTimers::new(&store.load_timers_with_pending_cancels()?));
    let before = batch.rows();
    let timers = DeviceTimers::new(batch.clone(), generation.device.clone());
    for event in &events {
        if event.kind.starts_with("timer.") {
            timers.apply(event, now, cal)?;
        }
    }
    let after_rows = batch.rows();
    let saved: Vec<DeviceTimer> = after_rows
        .values()
        .filter(|timer| before.get(&timer.timer_id.0) != Some(*timer))
        .cloned()
        .collect();
    let removed: Vec<TimerId> = before
        .keys()
        .filter(|timer_id| !after_rows.contains_key(*timer_id))
        .map(|timer_id| TimerId(timer_id.clone()))
        .collect();
    let applied = store.apply_timer_batch(generation, log, &saved, &removed, last.max(after))?;
    if applied && let Some(on_event) = on_event {
        events.iter().for_each(on_event);
    }
    Ok(applied)
}
