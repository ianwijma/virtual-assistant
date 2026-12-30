//! A web app rings its timers from the saved copy.
//!
//! The page makes the sound, and may be kept from it by the browser. So the core
//! tells the page what is due (`device_copy.timer_rings`), the page says what
//! really sounds (`device_copy.timers_sounding`), and only that is rung: written,
//! and reported to the server. Until then the server counts this web app as
//! silent and rings the other devices.
//!
//! What fell due while the page stood still is told later: see [`held_back`].

use std::sync::Mutex;
use std::time::Duration;

use futures::channel::oneshot;
use futures::future::select;
use futures_timer::Delay;
use heem_core::notifications::schedule::LocalCalendar;
use heem_core::ports::PortError;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
use heem_core::timers::{REPORT_WAIT_MS, SNOOZE_MS, TimerId, TimerKind, TimerState, next_repeat};
use heem_protocol::Envelope;
use heem_protocol::device_copy::{
    DeviceSoundingRing, DeviceTimerRing, DeviceTimerRingState, DeviceTimerRings, DeviceTimerSnooze,
    DeviceTimerStop,
};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::ids::{DeviceId, Seq, Timestamp};

use super::{DeviceCopy, Notice, lock};
use crate::ring_due_timers::{RingSink, Ringing, last_missed_due_at, ring_due_timers};
use crate::storage::now;
use crate::system_calendar::household_calendar;

mod held_back;
use held_back::HeldBack;

/// The longest wait between two looks at the rings, for what gives no sign: the
/// clock was moved, or the computer slept.
const LONGEST_WAIT_MS: i64 = 3_000;

/// How long nothing is written after a save that failed: each failed save makes
/// the pages read everything again.
const NO_WRITES_AFTER_FAILED_SAVE_MS: i64 = 30_000;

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
    /// What is due and not told yet.
    held_back: Mutex<HeldBack>,
    /// When a save failed, if that is not long ago.
    save_failed_at: Mutex<Option<Timestamp>>,
    /// Held during a step.
    step: futures::lock::Mutex<()>,
    /// Ends the wait for the next step.
    wake: Mutex<Option<oneshot::Sender<()>>>,
}

impl TimerRings {
    /// What the page says that sounds. News is written at once, also when a save
    /// failed just now.
    pub(super) fn set_sounding(&self, sounding: Vec<DeviceSoundingRing>) {
        let mut held = lock(&self.sounding);
        if *held != sounding {
            *held = sounding;
            *lock(&self.save_failed_at) = None;
        }
    }

    /// Whether a save failed so recently that nothing is written now.
    fn writes_nothing(&self, now: Timestamp) -> bool {
        lock(&self.save_failed_at)
            .is_some_and(|at| (0..NO_WRITES_AFTER_FAILED_SAVE_MS).contains(&(now.0 - at.0)))
    }
}

/// How a step ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepEnd {
    /// The next one is after this wait at the latest.
    Next(Duration),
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

/// Whether this timer or alarm may ring on `device`.
fn may_ring_on(timer: &DeviceTimer, device: &DeviceId) -> bool {
    let rings_on = timer.ring_on_device_id.as_ref();
    timer.timer_kind != TimerKind::Reminder
        && rings_on.unwrap_or(&timer.set_on_device_id) == device
        && timer.switched_on
        && timer.timer_state != TimerState::Paused
}

/// What rings on `device` at `now`, or should.
fn rings_of(
    timers: &[DeviceTimer],
    device: &DeviceId,
    now: Timestamp,
    cal: &dyn LocalCalendar,
) -> DeviceTimerRings {
    let mut told = DeviceTimerRings::default();
    for timer in timers.iter().filter(|timer| may_ring_on(timer, device)) {
        let waits = timer.timer_state == TimerState::Running && timer.next_due_at.is_some();
        told.has_timer_to_ring |= waits || timer.snoozed.is_some();

        // Of an occurrence before the one that rang last nothing is left.
        let is_last_rung = |due_at: Timestamp| timer.last_rang_due_at == Some(due_at);
        let unheard = timer.is_due_on(device, now).then(|| {
            last_missed_due_at(timer, now, cal)
                .map(|due_at| (due_at, due_at))
                .or_else(|| {
                    let snooze = timer.snoozed.filter(|snooze| is_last_rung(snooze.due_at))?;
                    Some((snooze.due_at, snooze.snoozed_until))
                })
        });
        let (due_at, due_since, rang_at, ring_state) =
            if let Some((due_at, since)) = unheard.flatten() {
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
            timer_kind: match timer.timer_kind {
                TimerKind::Timer => heem_protocol::timers::TimerKind::Timer,
                TimerKind::Alarm => heem_protocol::timers::TimerKind::Alarm,
                TimerKind::Reminder => continue,
            },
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

/// The next moment after `now` at which time alone changes what rings on `device`:
/// a timer is due, a snooze ends, or a ring of `rings` counts as missed.
fn next_change_at(
    timers: &[DeviceTimer],
    rings: &DeviceTimerRings,
    device: &DeviceId,
    now: Timestamp,
    cal: &dyn LocalCalendar,
) -> Option<Timestamp> {
    let of_timers = timers
        .iter()
        .filter(|timer| may_ring_on(timer, device))
        .flat_map(|timer| {
            // One that repeats and was missed is due again before it rang.
            let is_missed = timer.next_due_at.is_some_and(|due| due <= now);
            let again = timer
                .minute_of_day
                .filter(|_| is_missed && !timer.repeat_days.is_empty())
                .map(|minute| next_repeat(minute, &timer.repeat_days, now, cal));
            let snooze_ends = timer.snoozed.map(|snooze| snooze.snoozed_until);
            [timer.next_due_at, again, snooze_ends]
        })
        .flatten();
    let missed = rings
        .rings
        .iter()
        .filter(|ring| ring.ring_state == DeviceTimerRingState::Due)
        .map(|ring| Timestamp(ring.due_since.0 + MISSED_AFTER_MS + 1));
    of_timers.chain(missed).filter(|at| *at > now).min()
}

impl DeviceCopy {
    /// The notice fired with everything that rings on this device, on every change.
    pub fn timer_rings_notice(&self) -> std::sync::Arc<Notice<DeviceTimerRings>> {
        self.timer_rings_notice.clone()
    }

    /// The notice fired when home is needed now, and there is no connection: the
    /// host ends the relay's pause before its next try.
    pub fn home_wanted_notice(&self) -> std::sync::Arc<Notice<()>> {
        self.home_wanted_notice.clone()
    }

    /// Ring what the page says is heard, and tell it what is due: at the next
    /// moment something changes, every [`LONGEST_WAIT_MS`] at the latest, and right
    /// after the page said something or the timers changed. Only for a host whose
    /// copy rings the timers. It ends when the store is closed or somebody else
    /// has it.
    pub async fn keep_ringing_timers(&self) {
        loop {
            // Before the step, so that what comes during it is not missed.
            let (wake, woken) = oneshot::channel();
            *lock(&self.timer_rings.wake) = Some(wake);
            let calendar = household_calendar(&self.store);
            match self.step_timer_rings(now(), &calendar).await {
                StepEnd::Next(wait) => select(woken, Delay::new(wait)).await,
                StepEnd::Over => return,
            };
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
            StepEnd::Next(Duration::from_millis(LONGEST_WAIT_MS as u64))
        })
    }

    async fn try_step_timer_rings(
        &self,
        now: Timestamp,
        calendar: &dyn LocalCalendar,
    ) -> Result<StepEnd, PortError> {
        let before = self.store.load_timers()?;
        let mut timers = before.clone();
        let writes = !self.timer_rings.writes_nothing(now);
        let mut wrote = false;
        if writes && self.has_events_to_fold().await? {
            self.fold_timers_at(now, calendar).await;
            wrote = true;
            timers = self.store.load_timers()?;
        }
        let mut rings = self.look_at_rings(&timers, now, calendar)?;
        self.ask_home(now).await;
        self.want_home_for_a_held_ring(now);

        let sounding = lock(&self.timer_rings.sounding).clone();
        let heard: Vec<_> = rings
            .rings
            .iter()
            .filter(|ring| {
                ring.rang_at.is_none()
                    && sounding.iter().any(|sounds| {
                        sounds.timer_id == ring.timer_id
                            && sounds.due_at == ring.due_at
                            && sounds.sounding_since >= ring.due_since
                    })
            })
            .map(|ring| (ring.timer_id.0.clone(), ring.due_at, ring.due_since))
            .collect();
        if writes && !heard.is_empty() {
            // Right before the rings are written: nothing comes in between.
            if !self.host.has_the_copy().await {
                return Ok(StepEnd::Over);
            }
            self.ring_heard_timers(now, calendar, &|timer_id, due_at, since| {
                heard.contains(&(timer_id.0.clone(), due_at, since))
            });
            wrote = true;
        }

        // Also a fold that changed no timer has written how far it came.
        if wrote {
            let saved = self.store.saved().await;
            timers = self.store.load_timers()?;
            rings = self.look_at_rings(&timers, now, calendar)?;
            *lock(&self.timer_rings.save_failed_at) = saved.is_err().then_some(now);
            match saved {
                Ok(()) if timers != before => self.timers_notice.fire(),
                Ok(()) => {}
                // It is undone. The observer of failed saves tells the pages.
                Err(error) => eprintln!("heem: the rings of the timers were not kept: {error}"),
            }
        }

        if rings != *lock(&self.timer_rings.told) {
            if !self.host.has_the_copy().await {
                return Ok(StepEnd::Over);
            }
            // Read again: the person may have stopped one meanwhile.
            timers = self.store.load_timers()?;
            rings = self.look_at_rings(&timers, now, calendar)?;
            *lock(&self.timer_rings.told) = rings.clone();
            self.timer_rings_notice.fire(rings.clone());
        }

        let changes_at = self
            .store
            .signed_in_generation()?
            .and_then(|own| next_change_at(&timers, &rings, &own.device, now, calendar));
        let held_told_at = lock(&self.timer_rings.held_back).next_told_at(now);
        let next = changes_at.into_iter().chain(held_told_at).min();
        let wait_ms = next.map_or(LONGEST_WAIT_MS, |at| (at.0 - now.0).min(LONGEST_WAIT_MS));
        Ok(StepEnd::Next(Duration::from_millis(wait_ms.max(1) as u64)))
    }

    /// Whether sync saved events that the timer copy has not taken in.
    async fn has_events_to_fold(&self) -> Result<bool, PortError> {
        if self.store.signed_in_generation()?.is_none() {
            return Ok(false);
        }
        for position in ReadPositionStore::all(&*self.store).await? {
            let applied = self.store.timer_applied_seq(&position.log)?;
            if position.after > applied.unwrap_or(Seq(0)) {
                return Ok(true);
            }
        }
        Ok(false)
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

    /// Everything of `timers` that rings on this device at `now`, or should,
    /// without what is held back. Nothing when it is not signed in.
    fn look_at_rings(
        &self,
        timers: &[DeviceTimer],
        now: Timestamp,
        calendar: &dyn LocalCalendar,
    ) -> Result<DeviceTimerRings, PortError> {
        let Some(own) = self.store.signed_in_generation()? else {
            return Ok(DeviceTimerRings::default());
        };
        let mut rings = rings_of(timers, &own.device, now, calendar);
        let is_connected = lock(&self.last_up_to_date).is_signed_in();
        lock(&self.timer_rings.held_back).take_out(&mut rings, now, is_connected);
        Ok(rings)
    }

    /// The same, of the timers as they are stored now.
    pub(super) fn timer_rings_at(
        &self,
        now: Timestamp,
        calendar: &dyn LocalCalendar,
    ) -> Result<DeviceTimerRings, PortError> {
        self.look_at_rings(&self.store.load_timers()?, now, calendar)
    }

    /// A connection signed in, and its follow has gone out. A question that is
    /// open is asked on it.
    pub(super) async fn ask_home_on_new_connection(&self) {
        if !self.host.copy_rings_timers() {
            return;
        }
        let session = lock(&self.session).as_ref().map(|sender| sender.session());
        if let Some(session) = session {
            lock(&self.timer_rings.held_back).follow_sent(session);
            self.ask_home(now()).await;
        }
    }

    /// Ask home whether it is there, when a ring is held back until it answers.
    async fn ask_home(&self, now: Timestamp) {
        let Some(sender) = lock(&self.session).clone() else {
            return;
        };
        let session = sender.session();
        let Some(question) = lock(&self.timer_rings.held_back).to_ask(session, now) else {
            return;
        };
        let note = |ping| lock(&self.timer_rings.held_back).asked(question, session, ping);
        sender.send_signed_in(&Ping {}, note).await;
    }

    /// Ask for a new try to reach home while a ring is held back without a
    /// connection: after a sleep the next one may be half a minute away. At each
    /// step, since the network may not be there yet at the first.
    fn want_home_for_a_held_ring(&self, now: Timestamp) {
        let is_connected = lock(&self.last_up_to_date).is_signed_in();
        if !is_connected && lock(&self.timer_rings.held_back).holds_a_ring(now) {
            self.home_wanted_notice.fire(());
        }
    }

    /// Look whether this message is home's answer.
    pub(super) fn note_pong(&self, text: &str) {
        // Looked at first, so that a large message is not read twice.
        if text.len() > 200 || !text.contains("health.pong") {
            return;
        }
        let answers = Envelope::from_json(text)
            .ok()
            .filter(|message| message.is::<Pong>())
            .and_then(|message| message.re);
        if let Some(ping) = answers
            && lock(&self.timer_rings.held_back).answer(ping)
        {
            self.look_at_timer_rings();
        }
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
        let calendar = household_calendar(&self.store);
        // Also one that is held back: the page still showed it.
        let is_unheard = self.store.signed_in_generation().and_then(|own| {
            let Some(own) = own else {
                return Ok(false);
            };
            let rings = rings_of(&self.store.load_timers()?, &own.device, now(), &calendar);
            Ok(rings.rings.iter().any(|ring| {
                ring.timer_id == pressed_timer
                    && ring.due_at == pressed_due_at
                    && ring.rang_at.is_none()
            }))
        });
        if !is_unheard.unwrap_or(false) || !self.host.has_the_copy().await {
            return;
        }
        self.ring_heard_timers(now(), &calendar, &|timer_id, due_at, _| {
            timer_id.0 == pressed_timer.0 && due_at == pressed_due_at
        });
    }
}

#[cfg(test)]
mod tests;
