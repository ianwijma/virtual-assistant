//! A web app rings its timers from the saved copy.
//!
//! The page makes the sound, and may be kept from it by the browser. So the core
//! tells the page what is due (`device_copy.timer_rings`), the page says what
//! really sounds (`device_copy.timers_sounding`), and only that is rung: written,
//! and reported to the server. Until then the server counts this web app as
//! silent and rings the other devices.

use std::sync::Mutex;
use std::time::Duration;

use futures::channel::oneshot;
use futures::future::select;
use futures_timer::Delay;
use heem_core::notifications::schedule::LocalCalendar;
use heem_core::ports::PortError;
use heem_core::timers::device::{DeviceTimer, DeviceTimerStore, DeviceTimers};
use heem_core::timers::{REPORT_WAIT_MS, SNOOZE_MS, TimerId, TimerKind, TimerState};
use heem_protocol::Envelope;
use heem_protocol::device_copy::{
    DeviceSoundingRing, DeviceTimerRing, DeviceTimerRingState, DeviceTimerRings, DeviceTimerSnooze,
    DeviceTimerStop,
};
use heem_protocol::ids::{DeviceId, Timestamp};

use super::{DeviceCopy, Notice, lock};
use crate::ring_due_timers::{RingSink, Ringing, first_ring_due_at, ring_due_timers};
use crate::storage::now;
use crate::system_calendar::household_calendar;

/// How often the rings are looked at.
const STEP_EVERY: Duration = Duration::from_secs(1);

/// The same after a save that failed: each failed save makes the pages read
/// everything again.
const STEP_AFTER_FAILED_SAVE: Duration = Duration::from_secs(30);

/// How long a ring may be due before it counts as missed: the wait of the server
/// for this device, and the time its ring elsewhere needs to get here.
const MISSED_AFTER_MS: i64 = REPORT_WAIT_MS + 5_000;

/// What is known of the rings, in memory only.
#[derive(Default)]
pub(super) struct TimerRings {
    /// What the page said last that sounds.
    sounding: Mutex<Vec<DeviceSoundingRing>>,
    /// What the page was told last.
    told: Mutex<DeviceTimerRings>,
    /// Held during a step.
    step: futures::lock::Mutex<()>,
    /// Ends the wait for the next step.
    wake: Mutex<Option<oneshot::Sender<()>>>,
}

impl TimerRings {
    pub(super) fn set_sounding(&self, sounding: Vec<DeviceSoundingRing>) {
        *lock(&self.sounding) = sounding;
    }
}

/// How a step ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepEnd {
    Done,
    /// What the step wrote is not stored.
    NotSaved,
    /// The store is closed, or another tab has it: nothing rings here any more.
    Over,
}

/// Logs a ring. The page hears of it from the list that follows the step.
struct ToldAfterTheStep;

impl RingSink for ToldAfterTheStep {
    fn ring(&self, ringing: Ringing) {
        eprintln!(
            "heem: timer {} rings, due at {}",
            ringing.timer_id, ringing.due_at
        );
    }
}

/// What rings on `device` at `now`, or should. `due` holds the timers that are
/// due there and were not heard.
fn rings_of(
    timers: &[DeviceTimer],
    due: &[DeviceTimer],
    device: &DeviceId,
    now: Timestamp,
) -> DeviceTimerRings {
    let mut told = DeviceTimerRings::default();
    for timer in timers {
        let timer_kind = match timer.timer_kind {
            TimerKind::Timer => heem_protocol::timers::TimerKind::Timer,
            TimerKind::Alarm => heem_protocol::timers::TimerKind::Alarm,
            TimerKind::Reminder => continue,
        };
        let rings_on = timer.ring_on_device_id.as_ref();
        if rings_on.unwrap_or(&timer.set_on_device_id) != device
            || !timer.switched_on
            || timer.timer_state == TimerState::Paused
        {
            continue;
        }
        let waits = timer.timer_state == TimerState::Running && timer.next_due_at.is_some();
        told.has_timer_to_ring |= waits || timer.snoozed.is_some();

        // Of an occurrence before the one that rang last nothing is left.
        let is_last_rung = |due_at: Timestamp| timer.last_rang_due_at == Some(due_at);
        let is_due = due.iter().any(|due| due.timer_id == timer.timer_id);
        let unheard = first_ring_due_at(timer, now)
            .map(|due_at| (due_at, due_at))
            .or_else(|| {
                let snooze = timer.snoozed.filter(|snooze| is_last_rung(snooze.due_at))?;
                Some((snooze.due_at, snooze.snoozed_until))
            })
            .filter(|_| is_due);
        let (due_at, due_since, rang_at, ring_state) = if let Some((due_at, since)) = unheard {
            let ring_state = if now.0 - since.0 > MISSED_AFTER_MS {
                DeviceTimerRingState::Missed
            } else {
                DeviceTimerRingState::Due
            };
            (due_at, since, None, ring_state)
        } else if let Some(ring) = timer.ringing
            && timer.snoozed.is_none()
            && is_last_rung(ring.due_at)
        {
            let since = ring
                .snoozed_at
                .map_or(ring.due_at, |at| Timestamp(at.0 + SNOOZE_MS));
            let ring_state = DeviceTimerRingState::Ringing;
            (ring.due_at, since, Some(ring.rang_at), ring_state)
        } else {
            continue;
        };
        told.rings.push(DeviceTimerRing {
            timer_id: heem_protocol::ids::TimerId(timer.timer_id.0.clone()),
            timer_kind,
            label: timer.label.clone(),
            due_at,
            minute_of_day: timer.minute_of_day,
            due_since,
            rang_at,
            ring_state,
        });
    }
    told.rings
        .sort_by(|a, b| (a.due_since, &a.timer_id.0).cmp(&(b.due_since, &b.timer_id.0)));
    told
}

impl DeviceCopy {
    /// The notice fired with everything that rings on this device, on every change.
    pub fn timer_rings_notice(&self) -> std::sync::Arc<Notice<DeviceTimerRings>> {
        self.timer_rings_notice.clone()
    }

    /// Ring what the page says is heard, and tell it what is due: once a second,
    /// and right after the page said something or the timers changed. Only for a
    /// host whose copy rings the timers. It ends when the store is closed or
    /// somebody else has it.
    pub async fn ring_timers_each_second(&self) {
        loop {
            // Before the step, so that what comes during it is not missed.
            let (wake, woken) = oneshot::channel();
            *lock(&self.timer_rings.wake) = Some(wake);
            let calendar = household_calendar(&self.store);
            let wait = match self.step_timer_rings(now(), &calendar).await {
                StepEnd::Done => STEP_EVERY,
                StepEnd::NotSaved => STEP_AFTER_FAILED_SAVE,
                StepEnd::Over => return,
            };
            select(woken, Delay::new(wait)).await;
        }
    }

    /// Do the next step now.
    pub(super) fn look_at_timer_rings(&self) {
        if let Some(wake) = lock(&self.timer_rings.wake).take() {
            let _ = wake.send(());
        }
    }

    async fn step_timer_rings(&self, now: Timestamp, calendar: &dyn LocalCalendar) -> StepEnd {
        let _one_at_a_time = self.timer_rings.step.lock().await;
        if self.store.is_closed() {
            return StepEnd::Over;
        }
        let step = self.try_step_timer_rings(now, calendar).await;
        step.unwrap_or_else(|error| {
            eprintln!("heem: could not ring the timers: {error}");
            StepEnd::Done
        })
    }

    async fn try_step_timer_rings(
        &self,
        now: Timestamp,
        calendar: &dyn LocalCalendar,
    ) -> Result<StepEnd, PortError> {
        let before = self.store.load_timers()?;
        self.fold_timers_at(now, calendar).await;

        let sounding = lock(&self.timer_rings.sounding).clone();
        let is_heard = |timer_id: &str, due_at: Timestamp, since: Timestamp| {
            sounding.iter().any(|ring| {
                ring.timer_id.0 == timer_id && ring.due_at == due_at && ring.sounding_since >= since
            })
        };
        let rings = self.timer_rings_at(now)?.rings;
        if rings.iter().any(|ring| {
            ring.rang_at.is_none() && is_heard(&ring.timer_id.0, ring.due_at, ring.due_since)
        }) {
            // Right before the rings are written: nothing comes in between.
            if !self.host.has_the_copy().await {
                return Ok(StepEnd::Over);
            }
            self.ring_heard_timers(now, calendar, &|timer_id, due_at, since| {
                is_heard(&timer_id.0, due_at, since)
            });
        }

        let mut end = StepEnd::Done;
        if self.store.load_timers()? != before {
            match self.store.saved().await {
                Ok(()) => self.timers_notice.fire(),
                // It is undone. The observer of failed saves tells the pages.
                Err(error) => {
                    eprintln!("heem: the rings of the timers were not kept: {error}");
                    end = StepEnd::NotSaved;
                }
            }
        }

        if self.timer_rings_at(now)? != *lock(&self.timer_rings.told) {
            if !self.host.has_the_copy().await {
                return Ok(StepEnd::Over);
            }
            // Read again: the person may have stopped one meanwhile.
            let rings = self.timer_rings_at(now)?;
            *lock(&self.timer_rings.told) = rings.clone();
            self.timer_rings_notice.fire(rings);
        }
        Ok(end)
    }

    /// Ring what is due and heard, each with its report. A failure is logged.
    fn ring_heard_timers(
        &self,
        now: Timestamp,
        calendar: &dyn LocalCalendar,
        is_heard: &dyn Fn(&TimerId, Timestamp, Timestamp) -> bool,
    ) {
        let rung = self.store.signed_in_generation().and_then(|generation| {
            let Some(generation) = generation else {
                return Ok(());
            };
            ring_due_timers(
                &self.store,
                &generation,
                now,
                calendar,
                is_heard,
                &ToldAfterTheStep,
                true,
            )
        });
        if let Err(error) = rung {
            eprintln!("heem: could not ring a timer that is heard: {error}");
        }
    }

    /// Everything that rings on this device at `now`, or should. Nothing when it
    /// is not signed in.
    pub(super) fn timer_rings_at(&self, now: Timestamp) -> Result<DeviceTimerRings, PortError> {
        let Some(generation) = self.store.signed_in_generation()? else {
            return Ok(DeviceTimerRings::default());
        };
        let timers = DeviceTimers::new(self.store.clone(), generation.device.clone());
        let due = timers.due(now)?;
        let timers = self.store.load_timers()?;
        Ok(rings_of(&timers, &due, &generation.device, now))
    }

    /// A press on Stop or Snooze counts as heard: the person saw the ring. One
    /// that is due and was not heard is rung first, with its report, so that the
    /// stop or the snooze that follows is of a ring the server knows. Only on a
    /// host whose copy rings the timers.
    ///
    /// The outbox sends them in this order. When the page is loaded anew between
    /// the two, the occurrence rings, and the person can stop it again.
    pub(super) async fn count_press_as_heard(&self, message: &Envelope) {
        if !self.host.copy_rings_timers() {
            return;
        }
        let (pressed_timer, pressed_due_at) =
            if let Some(Ok(stop)) = message.decode::<DeviceTimerStop>() {
                (stop.timer_id, stop.due_at)
            } else if let Some(Ok(snooze)) = message.decode::<DeviceTimerSnooze>() {
                (snooze.timer_id, snooze.due_at)
            } else {
                return;
            };
        let is_unheard = self.timer_rings_at(now()).is_ok_and(|told| {
            told.rings.iter().any(|ring| {
                ring.timer_id == pressed_timer
                    && ring.due_at == pressed_due_at
                    && ring.rang_at.is_none()
            })
        });
        if !is_unheard || !self.host.has_the_copy().await {
            return;
        }
        let calendar = household_calendar(&self.store);
        self.ring_heard_timers(now(), &calendar, &|timer_id, due_at, _| {
            timer_id.0 == pressed_timer.0 && due_at == pressed_due_at
        });
    }
}

#[cfg(test)]
mod tests;
