//! What the page writes to the device's timers: set, pause, resume, extend,
//! restart, change, cancel, stop and snooze.
//!
//! Each write is worked out by the core from the device's own copy, then the
//! device's rows and the change for the server are written in one store
//! transaction. So the page sees the change at once, also with no connection,
//! and a restart before the relay sends it loses nothing. The change carries
//! absolute times, so the server's echo of it changes nothing a second time.

use std::sync::Arc;

use heem_bridge::relay::DeviceCopyReply;
use heem_core::notifications::schedule::Weekday;
use heem_core::ports::{PortError, PortErrorKind};
use heem_core::timers::device::{DeviceTimerStore, DeviceTimers, LocalEdit, NewLocalTimer};
use heem_core::timers::{NewTimer, TimerEdit, TimerId, TimerKind};
use heem_protocol::Envelope;
use heem_protocol::device_copy::{
    DeviceTimerCancel, DeviceTimerChange, DeviceTimerExtend, DeviceTimerPause, DeviceTimerRestart,
    DeviceTimerResume, DeviceTimerSaved, DeviceTimerSet, DeviceTimerSnooze, DeviceTimerStop,
};
use heem_protocol::ids::{ChangeId, PersonId, Timestamp, Version};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::device_copy::TimersNotice;
use crate::once_stored;
use crate::storage::{DeviceStore, now};
use crate::system_calendar::household_calendar;
use crate::timers::{snooze_timer, stop_timer};

/// Answer a `device_copy.timer_*` write. None: the message is not one.
pub async fn answer(
    store: &Arc<DeviceStore>,
    own_person: Option<PersonId>,
    notice: &TimersNotice,
    message: &Envelope,
) -> Option<DeviceCopyReply> {
    let (timer_id, written) = write(store, own_person, message)?;
    let saved = match once_stored(store, written).await {
        Ok(saved) => saved,
        Err(error) => {
            eprintln!("heem: could not save the timer write: {error}");
            false
        }
    };
    if saved {
        notice.fire();
    }
    DeviceCopyReply::of(&DeviceTimerSaved { saved, timer_id })
}

/// The timer a write is about, and whether it was saved.
fn write(
    store: &Arc<DeviceStore>,
    own_person: Option<PersonId>,
    message: &Envelope,
) -> Option<(heem_protocol::ids::TimerId, Result<bool, PortError>)> {
    if let Some(Ok(set)) = message.decode::<DeviceTimerSet>() {
        let timer_id = TimerId(uuid::Uuid::new_v4().to_string());
        let written = set_timer(store, own_person, &timer_id, set, None);
        return Some((wire_id(&timer_id), written));
    }
    if let Some(Ok(pause)) = message.decode::<DeviceTimerPause>() {
        let id = core_id(&pause.timer_id);
        let written = edit(store, &id, |timers, now, change| {
            timers.plan_local_pause(&id, now, change)
        });
        return Some((pause.timer_id, written));
    }
    if let Some(Ok(resume)) = message.decode::<DeviceTimerResume>() {
        let id = core_id(&resume.timer_id);
        let written = edit(store, &id, |timers, now, change| {
            timers.plan_local_resume(&id, now, change)
        });
        return Some((resume.timer_id, written));
    }
    if let Some(Ok(extend)) = message.decode::<DeviceTimerExtend>() {
        let id = core_id(&extend.timer_id);
        let written = edit(store, &id, |timers, now, change| {
            timers.plan_local_extend(&id, extend.added_ms, now, change)
        });
        return Some((extend.timer_id, written));
    }
    if let Some(Ok(restart)) = message.decode::<DeviceTimerRestart>() {
        let id = core_id(&restart.timer_id);
        let written = edit(store, &id, |timers, now, change| {
            timers.plan_local_restart(&id, now, change)
        });
        return Some((restart.timer_id, written));
    }
    if let Some(Ok(change)) = message.decode::<DeviceTimerChange>() {
        let id = core_id(&change.timer_id);
        let timer_id = change.timer_id.clone();
        let written = match timer_edit(change) {
            Some(timer_edit) => edit(store, &id, |timers, now, change_id| {
                let calendar = household_calendar(store);
                timers.plan_local_change(&id, &timer_edit, now, change_id, &calendar)
            }),
            None => Ok(false),
        };
        return Some((timer_id, written));
    }
    if let Some(Ok(cancel)) = message.decode::<DeviceTimerCancel>() {
        let written = cancel_timer(store, &core_id(&cancel.timer_id), None);
        return Some((cancel.timer_id, written));
    }
    if let Some(Ok(stop)) = message.decode::<DeviceTimerStop>() {
        let written = stop_timer(store, &core_id(&stop.timer_id), stop.due_at, now());
        return Some((stop.timer_id, written));
    }
    if let Some(Ok(snooze)) = message.decode::<DeviceTimerSnooze>() {
        // The page sends no time: the device applies its own snooze time.
        let written = snooze_timer(store, &core_id(&snooze.timer_id), snooze.due_at, now());
        return Some((snooze.timer_id, written));
    }
    None
}

/// Make a timer, alarm or reminder on this device. With `for_choice` it takes the
/// place of that refused change.
fn set_timer(
    store: &Arc<DeviceStore>,
    own_person: Option<PersonId>,
    timer_id: &TimerId,
    set: DeviceTimerSet,
    for_choice: Option<&ChangeId>,
) -> Result<bool, PortError> {
    let Some(generation) = store.signed_in_generation()? else {
        return Ok(false);
    };
    let (Some(kind), Some(repeat_days)) = (
        core_kind(set.timer_kind),
        converted::<_, Vec<Weekday>>(&set.repeat_days),
    ) else {
        return Ok(false);
    };
    let request = NewLocalTimer {
        timer_id: timer_id.clone(),
        set_by: own_person,
        new: NewTimer {
            kind,
            label: set.label,
            duration_ms: set.duration_ms,
            minute_of_day: set.minute_of_day,
            due_date: set.due_date,
            repeat_days,
            ring_on: set.ring_on,
        },
    };
    let timers = DeviceTimers::new(store.clone(), generation.device.clone());
    let calendar = household_calendar(store);
    let planned = timers.plan_local_set(&request, now(), new_change_id(), &calendar);
    let Some(plan) = settled(planned)? else {
        return Ok(false);
    };
    store.set_locally(&plan.timer_after, &plan.change, &generation, for_choice)
}

/// Edit a timer the device holds: pause, resume, extend, restart or change.
fn edit(
    store: &Arc<DeviceStore>,
    timer_id: &TimerId,
    plan: impl FnOnce(&DeviceTimers, Timestamp, ChangeId) -> Result<LocalEdit, PortError>,
) -> Result<bool, PortError> {
    edit_for_choice(store, timer_id, plan, None)
}

/// The same. With `for_choice` it takes the place of that refused change.
fn edit_for_choice(
    store: &Arc<DeviceStore>,
    timer_id: &TimerId,
    plan: impl FnOnce(&DeviceTimers, Timestamp, ChangeId) -> Result<LocalEdit, PortError>,
    for_choice: Option<&ChangeId>,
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
    let Some(plan) = settled(plan(&timers, now(), new_change_id()))? else {
        return Ok(false);
    };
    store.edit_locally(
        &before,
        &plan.timer_after,
        &plan.change,
        &generation,
        for_choice,
    )
}

/// Cancel a timer the device holds.
fn cancel_timer(
    store: &Arc<DeviceStore>,
    timer_id: &TimerId,
    based_on: Option<Version>,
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
    let Some(mut plan) = settled(timers.plan_local_cancel(timer_id, new_change_id()))? else {
        return Ok(false);
    };
    plan.change.based_on = based_on.or(plan.change.based_on);
    store.cancel_locally(&before, &plan.change, &generation)
}

/// Whether this edit can be made on the timer as it is now: a countdown that is done
/// takes none, and a time that has passed cannot be chosen.
pub(crate) fn can_change(
    store: &Arc<DeviceStore>,
    change: DeviceTimerChange,
) -> Result<bool, PortError> {
    let id = core_id(&change.timer_id);
    let (Some(generation), Some(timer_edit)) = (store.signed_in_generation()?, timer_edit(change))
    else {
        return Ok(false);
    };
    let timers = DeviceTimers::new(store.clone(), generation.device);
    let calendar = household_calendar(store);
    let planned = timers.plan_local_change(&id, &timer_edit, now(), new_change_id(), &calendar);
    Ok(settled(planned)?.is_some())
}

/// Make this refused edit again, based on this version, or on the one the device holds.
pub(crate) fn change_again(
    store: &Arc<DeviceStore>,
    change: DeviceTimerChange,
    based_on: Option<Version>,
    refused: &ChangeId,
) -> Result<bool, PortError> {
    let id = core_id(&change.timer_id);
    let Some(timer_edit) = timer_edit(change) else {
        return Ok(false);
    };
    let plan = |timers: &DeviceTimers, now, change_id| {
        let calendar = household_calendar(store);
        let mut plan = timers.plan_local_change(&id, &timer_edit, now, change_id, &calendar)?;
        plan.change.based_on = based_on.or(plan.change.based_on);
        Ok(plan)
    };
    edit_for_choice(store, &id, plan, Some(refused))
}

/// Make a refused cancel again, based on this version, or on the one the device holds.
pub(crate) fn cancel_again(
    store: &Arc<DeviceStore>,
    timer_id: &heem_protocol::ids::TimerId,
    based_on: Option<Version>,
) -> Result<bool, PortError> {
    cancel_timer(store, &core_id(timer_id), based_on)
}

/// Set a timer again that is cancelled or done, in the place of this refused change.
/// It is a new timer.
pub(crate) fn set_again(
    store: &Arc<DeviceStore>,
    own_person: Option<PersonId>,
    set: DeviceTimerSet,
    refused: &ChangeId,
) -> Result<bool, PortError> {
    let timer_id = TimerId(uuid::Uuid::new_v4().to_string());
    set_timer(store, own_person, &timer_id, set, Some(refused))
}

/// A refusal of the rules, or a timer that is not here, is a write that was not
/// saved. Any other failure is an error.
fn settled<T>(planned: Result<T, PortError>) -> Result<Option<T>, PortError> {
    match planned {
        Ok(plan) => Ok(Some(plan)),
        Err(error) if matches!(error.kind, PortErrorKind::Refused | PortErrorKind::NotFound) => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// What a hand edit of the page changes, in the core's words.
fn timer_edit(change: DeviceTimerChange) -> Option<TimerEdit> {
    Some(TimerEdit {
        label: change.label,
        ring_on: change.ring_on.map(Some),
        duration_ms: change.duration_ms,
        minute_of_day: change.minute_of_day,
        due_date: change.due_date,
        repeat_days: match change.repeat_days {
            Some(days) => Some(converted(&days)?),
            None => None,
        },
        switched_on: change.switched_on,
    })
}

/// Every edit is a change of its own, so a resend of one is the same change.
fn new_change_id() -> ChangeId {
    ChangeId(format!("timer-{}", uuid::Uuid::new_v4()))
}

fn core_id(timer_id: &heem_protocol::ids::TimerId) -> TimerId {
    TimerId(timer_id.0.clone())
}

fn wire_id(timer_id: &TimerId) -> heem_protocol::ids::TimerId {
    heem_protocol::ids::TimerId(timer_id.0.clone())
}

/// The kind the page names, in the core's words. The kinds have one spelling on
/// both sides.
fn core_kind(kind: heem_protocol::timers::TimerKind) -> Option<TimerKind> {
    TimerKind::parse(serde_json::to_value(kind).ok()?.as_str()?)
}

/// A value in the other side's type. The weekdays have one spelling on both sides.
fn converted<A: Serialize, B: DeserializeOwned>(value: &A) -> Option<B> {
    serde_json::from_value(serde_json::to_value(value).ok()?).ok()
}
