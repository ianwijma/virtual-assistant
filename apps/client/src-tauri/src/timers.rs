//! The desktop app rings timers from its own copy.
//!
//! About once a second the runner takes the timer events the sync client has
//! saved into the device's own timer tables, rings what is due on this device,
//! and queues a `timer.rang_on_device` change for the server. It works while
//! the server cannot be reached: the copy and the device's id are kept in the
//! device store.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use heem_bridge::tauri::EVENT as BRIDGE_EVENT;
use heem_core::notifications::schedule::LocalCalendar;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::ports::{PortError, PortErrorKind};
use heem_core::sync::SyncClient;
use heem_core::timers::device::{DeviceRing, DeviceTimer, DeviceTimerStore};
use heem_core::timers::{DeviceTimers, TimerId};
use heem_protocol::Envelope;
use heem_protocol::ids::{ChangeId, DeviceId, LogId, Seq, Timestamp};
use heem_protocol::session::Welcome;
use heem_protocol::signin::Granted;
use heem_protocol::sync::LogEvent;
use tauri::{AppHandle, Listener};

use crate::storage::DeviceStore;
use crate::storage::signed_in_device::SignedInGeneration;
use crate::system_calendar::{household_calendar, system_calendar};

/// How often the runner looks for a timer that is due.
const STEP_EVERY: Duration = Duration::from_secs(1);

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
pub trait RingSink: Send + Sync {
    /// A timer rings.
    fn ring(&self, ringing: Ringing);
}

/// How long the alarm sounds at most, when nobody stops it. The timer rings on
/// without a sound: its card stays.
#[cfg(desktop)]
const SOUND_AT_MOST: Duration = Duration::from_secs(5 * 60);

/// Whether the server refused this device's sign-in, such as after an admin
/// removed it. The store still holds the old sign-in and its timers then, and
/// nothing of them rings until the next sign-in. In memory only: the store
/// marks a removed device too, and then tells no sign-in after a restart.
#[derive(Clone, Default)]
pub struct RefusedSignIn {
    refused: Arc<AtomicBool>,
    /// How often the server signed the device in, in this process.
    sign_ins: Arc<AtomicU64>,
}

impl RefusedSignIn {
    /// The server refused the sign-in (true), or signed the device in (false).
    pub fn set(&self, refused: bool) {
        self.refused.store(refused, Ordering::SeqCst);
        if !refused {
            self.sign_ins.fetch_add(1, Ordering::SeqCst);
        }
    }

    pub fn is_refused(&self) -> bool {
        self.refused.load(Ordering::SeqCst)
    }

    #[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
    pub fn sign_ins(&self) -> u64 {
        self.sign_ins.load(Ordering::SeqCst)
    }
}

/// The desktop's sink: the alarm sound, repeated until the ring ends. The card
/// needs nothing from here: the pages read what rings from the device's copy,
/// also after a restart.
#[cfg(desktop)]
struct AlarmRingSink {
    app: AppHandle,
    store: Arc<DeviceStore>,
    refused: RefusedSignIn,
    alarm: crate::sounds::Alarm,
}

#[cfg(desktop)]
impl AlarmRingSink {
    fn new(app: AppHandle, store: Arc<DeviceStore>, refused: RefusedSignIn) -> Self {
        let (sound_app, asked_store, asked_refused) = (app.clone(), store.clone(), refused.clone());
        let play = move || {
            // Without the state (no speaker) nothing plays.
            if let Some(sounds) =
                tauri::Manager::try_state::<Arc<crate::sounds::Sounds>>(&sound_app)
            {
                sounds.alarm();
            }
        };
        let still_sounds = move |timer_id: &str, due_at: i64| {
            let after = Timestamp(now().0 - SOUND_AT_MOST.as_millis() as i64);
            rings_now(&asked_store, &asked_refused, timer_id, due_at, Some(after))
        };
        Self {
            app,
            store,
            refused,
            alarm: crate::sounds::Alarm::new(still_sounds, play),
        }
    }
}

#[cfg(desktop)]
impl RingSink for AlarmRingSink {
    fn ring(&self, ringing: Ringing) {
        eprintln!(
            "heem: timer {} rings ({}), due at {}",
            ringing.timer_id, ringing.label, ringing.due_at
        );
        self.alarm.ring(ringing.timer_id.clone(), ringing.due_at);
        #[cfg(target_os = "linux")]
        {
            let (store, refused) = (self.store.clone(), self.refused.clone());
            let rung = ringing.clone();
            tauri::async_runtime::spawn(crate::card_window::notify_of_ring(
                self.app.clone(),
                ringing,
                move || rings_now(&store, &refused, &rung.timer_id, rung.due_at, None),
            ));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (&self.app, &self.store, &self.refused);
    }
}

/// What this timer rings on `device` now, if it does.
fn ring_on(timer: &DeviceTimer, device: &DeviceId) -> Option<DeviceRing> {
    let rings_on = timer.ring_on_device_id.as_ref();
    let here = rings_on.unwrap_or(&timer.set_on_device_id) == device
        && timer.snoozed.is_none()
        && timer.timer_state != heem_core::timers::TimerState::Paused;
    timer.ringing.filter(|_| here)
}

/// Whether any timer or alarm rings on this device now. A store that cannot be
/// read says so too: nothing is ended for it.
pub fn anything_rings(store: &DeviceStore) -> bool {
    let read = store.signed_in_generation().and_then(|generation| {
        let Some(generation) = generation else {
            return Ok(false);
        };
        let timers = store.load_timers()?;
        Ok(timers
            .iter()
            .any(|timer| ring_on(timer, &generation.device).is_some()))
    });
    read.unwrap_or(true)
}

/// Whether the occurrence due at `due_at` still rings on this device: nobody
/// stopped, snoozed, paused or cancelled it, here or on another device, or
/// moved it to another device, and this device is still signed in. With
/// `rang_after`, a ring that began before that moment does not count. A store
/// that cannot be read ends no ring.
#[cfg(desktop)]
fn rings_now(
    store: &DeviceStore,
    refused: &RefusedSignIn,
    timer_id: &str,
    due_at: i64,
    rang_after: Option<Timestamp>,
) -> bool {
    if refused.is_refused() {
        return false;
    }
    let read = store.signed_in_generation().and_then(|generation| {
        let Some(generation) = generation else {
            return Ok(false);
        };
        Ok(store.load_timers()?.iter().any(|timer| {
            timer.timer_id.0 == timer_id
                && ring_on(timer, &generation.device).is_some_and(|ring| {
                    ring.due_at.0 == due_at && rang_after.is_none_or(|after| ring.rang_at > after)
                })
        }))
    });
    match read {
        Ok(rings) => rings,
        Err(error) => {
            eprintln!("heem: could not read whether a timer still rings: {error}");
            true
        }
    }
}

/// The timer these events tell of, worked out from nothing, as a device that has
/// just signed in does. None: they hold no such timer.
pub fn replayed(
    device: &DeviceId,
    events: &[LogEvent],
    timer_id: &str,
    now: Timestamp,
) -> Result<Option<DeviceTimer>, PortError> {
    let batch = Arc::new(BatchTimers::new(&[]));
    let timers = DeviceTimers::new(batch.clone(), device.clone());
    for event in events {
        timers.apply(event, now, &system_calendar())?;
    }
    Ok(batch.rows().remove(timer_id))
}

/// The timer rows of one batch of events, worked out in memory before they are
/// written in one transaction.
struct BatchTimers {
    timers: Mutex<BTreeMap<String, DeviceTimer>>,
}

impl BatchTimers {
    fn new(rows: &[DeviceTimer]) -> Self {
        let timers = rows
            .iter()
            .map(|timer| (timer.timer_id.0.clone(), timer.clone()))
            .collect();
        Self {
            timers: Mutex::new(timers),
        }
    }

    fn rows(&self) -> BTreeMap<String, DeviceTimer> {
        self.timers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl DeviceTimerStore for BatchTimers {
    fn load_timers(&self) -> Result<Vec<DeviceTimer>, PortError> {
        Ok(self.rows().into_values().collect())
    }

    fn save_timer(&self, timer: &DeviceTimer) -> Result<(), PortError> {
        // The store holds a number up to i64::MAX. An event with a larger one is
        // skipped, so one bad event cannot hold back the events after it.
        let storable = |value: Option<u64>| value.is_none_or(|value| i64::try_from(value).is_ok());
        if !storable(timer.duration_ms) || !storable(timer.remaining_ms) {
            eprintln!(
                "heem: timer {} skipped: a length the store cannot hold",
                timer.timer_id.0
            );
            return Ok(());
        }
        self.timers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(timer.timer_id.0.clone(), timer.clone());
        Ok(())
    }

    fn remove_timer(&self, timer_id: &TimerId) -> Result<(), PortError> {
        self.timers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&timer_id.0);
        Ok(())
    }
}

/// Keeps the timer copy up to date from the saved events and rings what is due.
pub struct DesktopTimers {
    store: Arc<DeviceStore>,
    sync: SyncClient,
    sink: Arc<dyn RingSink>,
    /// Told after a step changed the timer copy.
    on_changed: Option<Arc<crate::device_copy::TimersNotice>>,
    /// While the server refuses the sign-in, a step does nothing.
    refused: RefusedSignIn,
    /// Whether an occurrence is really heard, where something else makes the
    /// sound. Until then it is not rung: nothing is written or reported.
    heard: Option<Arc<Heard>>,
    /// Told of each event once it is in the timer copy.
    on_event: Option<Arc<OnEvent>>,
}

/// Hears of an event of a log.
pub type OnEvent = dyn Fn(&LogEvent) + Send + Sync;

/// Whether the occurrence of a timer that was due at the first moment is heard
/// since the second.
pub type Heard = dyn Fn(&TimerId, Timestamp, Timestamp) -> bool + Send + Sync;

impl DesktopTimers {
    pub fn new(store: Arc<DeviceStore>, sink: Arc<dyn RingSink>) -> Self {
        let sync = SyncClient::new(store.sync_stores());
        Self {
            store,
            sync,
            sink,
            on_changed: None,
            refused: RefusedSignIn::default(),
            heard: None,
            on_event: None,
        }
    }

    /// Tell `on_event` of each event that was taken in.
    #[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
    pub fn with_events(mut self, on_event: Arc<OnEvent>) -> Self {
        self.on_event = Some(on_event);
        self
    }

    /// Ring only what `heard` says is heard.
    #[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
    pub fn with_heard(mut self, heard: Arc<Heard>) -> Self {
        self.heard = Some(heard);
        self
    }

    fn is_heard(&self, timer_id: &TimerId, due_at: Timestamp, since: Timestamp) -> bool {
        self.heard
            .as_ref()
            .is_none_or(|heard| heard(timer_id, due_at, since))
    }

    /// Do nothing while the server refuses this device's sign-in.
    pub fn with_refused_sign_in(mut self, refused: RefusedSignIn) -> Self {
        self.refused = refused;
        self
    }

    /// Fire this notice after a step that changed the timers.
    pub fn with_notice(mut self, notice: Arc<crate::device_copy::TimersNotice>) -> Self {
        self.on_changed = Some(notice);
        self
    }

    /// One step: apply new timer events, then ring what is due. Does nothing
    /// until the device knows its own id. Every write checks that the store is
    /// still signed in as the device read here; when it is not, the step stops
    /// without writing. When the step changed the timers, the notice fires.
    pub async fn step(&self, now: Timestamp, cal: &dyn LocalCalendar) -> Result<(), PortError> {
        if self.refused.is_refused() {
            return Ok(());
        }
        let Some(notice) = &self.on_changed else {
            return self.step_timers(now, cal).await;
        };
        let before = self.store.load_timers()?;
        let done = self.step_timers(now, cal).await;
        if self.store.load_timers()? != before {
            notice.fire();
        }
        done
    }

    async fn step_timers(&self, now: Timestamp, cal: &dyn LocalCalendar) -> Result<(), PortError> {
        let Some(generation) = self.store.signed_in_generation()? else {
            return Ok(());
        };

        for position in ReadPositionStore::all(&*self.store).await? {
            if !self.apply_log(&generation, &position.log, now, cal).await? {
                return Ok(());
            }
        }

        let timers = DeviceTimers::new(self.store.clone(), generation.device.clone());
        for timer in timers.due(now)? {
            let first_ring = timer
                .next_due_at
                .filter(|due| *due <= now && timer.last_rang_due_at != Some(*due));
            let Some(due_at) = first_ring else {
                // A snoozed occurrence rings again, once. The server knows the
                // snooze already, so nothing goes to the outbox.
                if let Some(snooze) = timer.snoozed
                    && self.is_heard(&timer.timer_id, snooze.due_at, snooze.snoozed_until)
                    && self.store.end_snooze(
                        &timer.timer_id,
                        snooze.snoozed_until,
                        now,
                        &generation,
                    )?
                {
                    self.sink.ring(Ringing {
                        timer_id: timer.timer_id.0,
                        label: timer.label,
                        due_at: snooze.due_at.0,
                    });
                }
                continue;
            };
            if !self.is_heard(&timer.timer_id, due_at, due_at) {
                continue;
            }
            // The same occurrence always has the same change id, so a resend is harmless.
            let change_id = ChangeId(format!("rang-{}-{}", timer.timer_id.0, due_at.0));
            let ring = timers.plan_local_ring(&timer.timer_id, due_at, now, change_id, cal)?;
            // The outbox row is the queue: the relay sends it to the server.
            if !self
                .store
                .ring_locally(due_at, &ring.timer_after, &ring.change, &generation)?
            {
                continue;
            }
            self.sink.ring(Ringing {
                timer_id: timer.timer_id.0,
                label: timer.label,
                due_at: due_at.0,
            });
        }
        Ok(())
    }

    /// Takes one log's new events into the timer copy: works out the rows in
    /// memory, then writes them and the log's apply position in one
    /// transaction. False when the store no longer holds the sign-in `generation`.
    async fn apply_log(
        &self,
        generation: &SignedInGeneration,
        log: &LogId,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<bool, PortError> {
        let after = self.store.timer_applied_seq(log)?.unwrap_or(Seq(0));
        let events = self.sync.events(log, after).await?;
        let Some(last) = events.iter().map(|event| event.seq).max() else {
            return Ok(true);
        };
        // From here to the write no refused change is taken off a row.
        let _fold = self.store.timer_fold();
        // A timer the person cancelled here, and the server has not settled,
        // still takes the server's events: if the cancel is refused it comes back
        // as the server has it.
        let batch = Arc::new(BatchTimers::new(
            &self.store.load_timers_with_pending_cancels()?,
        ));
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
        let applied =
            self.store
                .apply_timer_batch(generation, log, &saved, &removed, last.max(after))?;
        if applied && let Some(on_event) = &self.on_event {
            events.iter().for_each(|event| on_event(event));
        }
        Ok(applied)
    }
}

/// Stops the occurrence of a timer that was due at `due_at`, the one the Stop
/// button belongs to. The timer row and the stop change are written in one
/// store transaction, so a restart before the relay sends it loses nothing.
/// Returns false and writes nothing when that occurrence is not the one rung
/// here now (the timer has not rung here, or a later ring came since), has
/// moved on, or the sign-in changed. The page's `device_copy.timer_stop` calls
/// this. `stopped_at` is when the person pressed Stop.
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
/// `device_copy.timer_snooze` calls this.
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

pub(crate) fn now() -> Timestamp {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Timestamp(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

/// The device id an envelope tells, when it is a welcome or a grant that has one.
fn device_in(text: &str) -> Option<heem_protocol::ids::DeviceId> {
    let envelope = Envelope::from_json(text).ok()?;
    if envelope.is::<Welcome>() {
        envelope.decode::<Welcome>()?.ok()?.device
    } else if envelope.is::<Granted>() {
        Some(envelope.decode::<Granted>()?.ok()?.device)
    } else {
        None
    }
}

/// Keeps the device's own id from the messages the relay sends to the page.
/// A device that signs in anew does so with a page open.
pub fn keep_device_ids(app: &AppHandle, store: Arc<DeviceStore>) {
    app.listen_any(BRIDGE_EVENT, move |event| {
        // The event payload is the message text, JSON-encoded once more.
        let Ok(text) = serde_json::from_str::<String>(event.payload()) else {
            return;
        };
        if let Some(device) = device_in(&text)
            && let Err(error) = store.keep_signed_in_device(&device, now().0)
        {
            eprintln!("heem: could not keep the device id: {error}");
        }
    });
}

/// Starts the timers runner of a desktop: keeps the device id and rings its
/// timers.
#[cfg(desktop)]
pub fn start(
    app: &AppHandle,
    store: Arc<DeviceStore>,
    notice: Arc<crate::device_copy::TimersNotice>,
    refused: RefusedSignIn,
) {
    keep_device_ids(app, store.clone());
    let sink = AlarmRingSink::new(app.clone(), store.clone(), refused.clone());
    run_every_second(
        DesktopTimers::new(store, Arc::new(sink))
            .with_notice(notice)
            .with_refused_sign_in(refused),
    );
}

/// The sink of a phone: Kotlin makes the sound, and hears what rings from the
/// list that follows each step (`phone_alarms`).
#[cfg(target_os = "android")]
struct ToldAfterTheStep;

#[cfg(target_os = "android")]
impl RingSink for ToldAfterTheStep {
    fn ring(&self, ringing: Ringing) {
        eprintln!(
            "heem: timer {} rings, due at {}",
            ringing.timer_id, ringing.due_at
        );
    }
}

/// Starts the timers runner of a phone: it rings its timers from its own copy,
/// with or without the screens, and tells `listener` what rings and what waits.
#[cfg(target_os = "android")]
pub fn start_on_a_phone(
    store: Arc<DeviceStore>,
    notice: Arc<crate::device_copy::TimersNotice>,
    refused: RefusedSignIn,
    from_kotlin: Arc<crate::phone_alarms::FromKotlin>,
    listener: Arc<dyn crate::phone_alarms::AlarmsTold>,
) {
    let timers = DesktopTimers::new(store.clone(), Arc::new(ToldAfterTheStep)).with_notice(notice);
    let mut runner =
        crate::phone_alarms::PhoneAlarmRunner::new(store.clone(), timers, refused, from_kotlin);
    tauri::async_runtime::spawn_blocking(move || {
        loop {
            let calendar = household_calendar(&store);
            let step = runner.step(now(), &calendar, &*listener);
            if let Err(error) = futures::executor::block_on(step) {
                eprintln!("heem: timer step failed: {error}");
            }
            std::thread::sleep(STEP_EVERY);
        }
    });
}

/// Runs a step of the runner every second.
#[cfg(desktop)]
fn run_every_second(runner: DesktopTimers) {
    tauri::async_runtime::spawn_blocking(move || {
        loop {
            let calendar = household_calendar(&runner.store);
            if let Err(error) = futures::executor::block_on(runner.step(now(), &calendar)) {
                eprintln!("heem: timer step failed: {error}");
            }
            std::thread::sleep(STEP_EVERY);
        }
    });
}

#[cfg(test)]
mod tests {
    use heem_core::notifications::schedule::FixedOffsetCalendar;
    use heem_core::ports::storage::{OutboxStore, SignInStore};
    use heem_protocol::ids::{DeviceId, TimerId as WireTimerId};
    use heem_protocol::sync::{Events, LogEvent};
    use heem_protocol::timers::{TIMER_RANG_ON_DEVICE, TIMER_SET, TimerKind, TimerSet};

    use super::*;

    const CAL: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 0 };

    #[derive(Default)]
    struct Recording(Mutex<Vec<Ringing>>);

    impl RingSink for Recording {
        fn ring(&self, ringing: Ringing) {
            self.0.lock().unwrap().push(ringing);
        }
    }

    fn set_event() -> LogEvent {
        let set = TimerSet {
            timer_id: WireTimerId("a".into()),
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
            next_due_at: None,
        };
        LogEvent {
            seq: Seq(1),
            kind: TIMER_SET.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: Timestamp(0),
            data: serde_json::to_value(set).unwrap(),
        }
    }

    /// A store signed in as `d1`, a runner with a recording sink, and the
    /// timer `a` saved as a household event, due at 60 000.
    fn runner_with_a_timer(
        dir: &tempfile::TempDir,
    ) -> (Arc<DeviceStore>, Arc<Recording>, DesktopTimers) {
        let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
        store
            .keep_signed_in_device(&DeviceId("d1".into()), 0)
            .unwrap();
        let sink = Arc::new(Recording::default());
        let runner = DesktopTimers::new(store.clone(), sink.clone());
        save_set_event(&runner);
        (store, sink, runner)
    }

    fn save_set_event(runner: &DesktopTimers) {
        futures::executor::block_on(runner.sync.on_events(Events {
            log: LogId::Household,
            events: vec![set_event()],
        }))
        .unwrap();
    }

    #[test]
    fn a_due_timer_rings_once_and_queues_one_change() {
        let dir = tempfile::tempdir().unwrap();
        let (store, sink, runner) = runner_with_a_timer(&dir);
        futures::executor::block_on(async {
            runner.step(Timestamp(70_000), &CAL).await.unwrap();
            assert_eq!(sink.0.lock().unwrap().len(), 1);
            let waiting = OutboxStore::waiting(&*store).await.unwrap();
            assert_eq!(waiting.len(), 1);
            assert_eq!(waiting[0].kind, TIMER_RANG_ON_DEVICE);
            assert_eq!(waiting[0].record_key.as_deref(), Some("timer:a"));

            runner.step(Timestamp(71_000), &CAL).await.unwrap();
            assert_eq!(sink.0.lock().unwrap().len(), 1);
            assert_eq!(OutboxStore::waiting(&*store).await.unwrap().len(), 1);
        });
    }

    #[test]
    fn a_stop_is_stored_with_its_outbox_change() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _sink, runner) = runner_with_a_timer(&dir);
        futures::executor::block_on(async {
            // A stop before the timer rang changes nothing.
            let due_at = Timestamp(60_000);
            let at = Timestamp(71_000);
            assert!(!stop_timer(&store, &TimerId("a".into()), due_at, at).unwrap());

            runner.step(Timestamp(70_000), &CAL).await.unwrap();
            // A stop meant for another occurrence changes nothing.
            assert!(!stop_timer(&store, &TimerId("a".into()), Timestamp(1_000), at).unwrap());
            assert!(stop_timer(&store, &TimerId("a".into()), due_at, at).unwrap());

            let timers = store.load_timers().unwrap();
            assert_eq!(timers[0].timer_state, heem_core::timers::TimerState::Done);
            let waiting = OutboxStore::waiting(&*store).await.unwrap();
            assert_eq!(waiting.len(), 2);
            assert_eq!(waiting[1].kind, heem_protocol::timers::TIMER_STOPPED);
            assert_eq!(waiting[1].record_key.as_deref(), Some("timer:a"));
        });
    }

    #[test]
    fn a_snooze_is_stored_with_its_change_and_rings_again_once() {
        let dir = tempfile::tempdir().unwrap();
        let (store, sink, runner) = runner_with_a_timer(&dir);
        futures::executor::block_on(async {
            let id = TimerId("a".into());
            let due_at = Timestamp(60_000);
            runner.step(Timestamp(70_000), &CAL).await.unwrap();
            assert_eq!(sink.0.lock().unwrap().len(), 1);

            assert!(snooze_timer(&store, &id, due_at, Timestamp(71_000)).unwrap());
            let waiting = OutboxStore::waiting(&*store).await.unwrap();
            assert_eq!(waiting.len(), 2);
            assert_eq!(
                waiting[1].kind,
                heem_protocol::timers::TIMER_SNOOZED_ON_DEVICE
            );
            assert!(store.load_timers().unwrap()[0].snoozed.is_some());

            let back = Timestamp(71_000 + heem_core::timers::SNOOZE_MS);
            runner.step(Timestamp(back.0 - 1), &CAL).await.unwrap();
            assert_eq!(sink.0.lock().unwrap().len(), 1);
            runner.step(back, &CAL).await.unwrap();
            runner.step(Timestamp(back.0 + 1_000), &CAL).await.unwrap();
            assert_eq!(sink.0.lock().unwrap().len(), 2);
            assert_eq!(sink.0.lock().unwrap()[1].due_at, due_at.0);
            // The re-ring queued nothing.
            assert_eq!(OutboxStore::waiting(&*store).await.unwrap().len(), 2);

            assert!(stop_timer(&store, &id, due_at, back).unwrap());
            assert!(store.load_timers().unwrap()[0].snoozed.is_none());
        });
    }

    /// A real store with the timer `a` rung at 70 000, and then this event of
    /// the server, if any.
    fn rings_after(event: Option<(&str, serde_json::Value)>) -> impl Fn(Option<i64>) -> bool {
        let dir = tempfile::tempdir().unwrap();
        let (store, _sink, runner) = runner_with_a_timer(&dir);
        futures::executor::block_on(async {
            runner.step(Timestamp(70_000), &CAL).await.unwrap();
            if let Some((kind, data)) = event {
                let event = LogEvent {
                    seq: Seq(2),
                    kind: kind.into(),
                    data,
                    ..set_event()
                };
                runner
                    .sync
                    .on_events(Events {
                        log: LogId::Household,
                        events: vec![event],
                    })
                    .await
                    .unwrap();
                runner.step(Timestamp(71_000), &CAL).await.unwrap();
            }
        });
        move |after| {
            let _kept = &dir;
            let refused = RefusedSignIn::default();
            rings_now(&store, &refused, "a", 60_000, after.map(Timestamp))
        }
    }

    #[test]
    fn a_refused_sign_in_ends_the_ring_and_nothing_rings_until_the_next() {
        let dir = tempfile::tempdir().unwrap();
        let refused = RefusedSignIn::default();
        let (store, sink, runner) = runner_with_a_timer(&dir);
        let runner = runner.with_refused_sign_in(refused.clone());
        let step = |at| futures::executor::block_on(runner.step(Timestamp(at), &CAL)).unwrap();
        // Refused before it is due: it does not ring.
        refused.set(true);
        step(70_000);
        assert!(sink.0.lock().unwrap().is_empty());
        assert!(!anything_rings(&store));
        // Signed in again: it rings, until the sign-in is refused.
        refused.set(false);
        step(71_000);
        assert_eq!(sink.0.lock().unwrap().len(), 1);
        assert!(anything_rings(&store));
        assert!(rings_now(&store, &refused, "a", 60_000, None));
        refused.set(true);
        assert!(!rings_now(&store, &refused, "a", 60_000, None));
    }

    #[test]
    fn a_ring_ends_here_when_it_is_stopped_or_moved_elsewhere_or_takes_too_long() {
        use heem_protocol::timers::{TIMER_CHANGED, TIMER_STOPPED};
        let rings = rings_after(None);
        assert!(rings(None));
        assert!(rings(Some(69_999)));
        assert!(!rings(Some(70_000)));

        let stopped = serde_json::json!({
            "timer_id": "a",
            "due_at": 60_000,
            "stopped_by_person": true,
        });
        assert!(!rings_after(Some((TIMER_STOPPED, stopped)))(None));

        let moved = serde_json::json!({
            "timer_id": "a",
            "ring_on": { "kind": "device", "device_id": "d2" },
        });
        assert!(!rings_after(Some((TIMER_CHANGED, moved)))(None));
    }

    #[test]
    fn a_snoozed_ring_is_not_heard_until_it_returns() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _sink, runner) = runner_with_a_timer(&dir);
        futures::executor::block_on(async {
            runner.step(Timestamp(70_000), &CAL).await.unwrap();
            let id = TimerId("a".into());
            let signed_in = RefusedSignIn::default();
            assert!(snooze_timer(&store, &id, Timestamp(60_000), Timestamp(71_000)).unwrap());
            assert!(!rings_now(&store, &signed_in, "a", 60_000, None));
            let back = Timestamp(71_000 + heem_core::timers::SNOOZE_MS);
            runner.step(back, &CAL).await.unwrap();
            assert!(rings_now(&store, &signed_in, "a", 60_000, None));
        });
    }

    #[test]
    fn a_ring_of_an_occurrence_the_timer_moved_past_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (store, sink, runner) = runner_with_a_timer(&dir);
        let device = DeviceId("d1".into());
        futures::executor::block_on(runner.step(Timestamp(10_000), &CAL)).unwrap();
        let timers = DeviceTimers::new(store.clone(), device.clone());
        let ring = timers
            .plan_local_ring(
                &TimerId("a".into()),
                Timestamp(60_000),
                Timestamp(60_010),
                ChangeId("c1".into()),
                &CAL,
            )
            .unwrap();

        // Meanwhile the timer moved on to another occurrence.
        let mut moved = store.load_timers().unwrap().remove(0);
        moved.next_due_at = Some(Timestamp(120_000));
        store.save_timer(&moved).unwrap();

        let generation = store.signed_in_generation().unwrap().unwrap();
        let written = store
            .ring_locally(
                Timestamp(60_000),
                &ring.timer_after,
                &ring.change,
                &generation,
            )
            .unwrap();
        assert!(!written);
        assert_eq!(store.load_timers().unwrap(), vec![moved]);
        assert!(
            futures::executor::block_on(OutboxStore::waiting(&*store))
                .unwrap()
                .is_empty()
        );
        futures::executor::block_on(runner.step(Timestamp(100_000), &CAL)).unwrap();
        assert!(sink.0.lock().unwrap().is_empty());
    }

    #[test]
    fn after_a_reset_and_a_new_sign_in_events_apply_from_the_start() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _sink, runner) = runner_with_a_timer(&dir);
        futures::executor::block_on(runner.step(Timestamp(10_000), &CAL)).unwrap();
        assert_eq!(store.load_timers().unwrap().len(), 1);

        futures::executor::block_on(SignInStore::forget(&*store)).unwrap();
        assert!(store.load_timers().unwrap().is_empty());
        store
            .keep_signed_in_device(&DeviceId("d1".into()), 1)
            .unwrap();
        save_set_event(&runner);
        futures::executor::block_on(runner.step(Timestamp(10_000), &CAL)).unwrap();
        assert_eq!(store.load_timers().unwrap().len(), 1);
    }

    #[test]
    fn a_write_of_an_older_sign_in_with_the_same_device_id_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (store, _sink, _runner) = runner_with_a_timer(&dir);
        let old = store.signed_in_generation().unwrap().unwrap();
        futures::executor::block_on(SignInStore::forget(&*store)).unwrap();
        store.keep_signed_in_device(&old.device, 1).unwrap();
        let new = store.signed_in_generation().unwrap().unwrap();
        assert_ne!(old, new);

        let applied = store
            .apply_timer_batch(&old, &LogId::Household, &[], &[], Seq(1))
            .unwrap();
        assert!(!applied);
        assert_eq!(store.timer_applied_seq(&LogId::Household).unwrap(), None);
    }

    #[test]
    fn a_welcome_and_a_grant_tell_the_device_id() {
        let body = r#""version":{"major":1,"minor":0},"server_version":"x","household_name":"h""#;
        let welcome =
            format!(r#"{{"type":"session.welcome","id":1,"body":{{{body},"device":"d9"}}}}"#);
        assert_eq!(device_in(&welcome), Some(DeviceId("d9".into())));
        let none = format!(r#"{{"type":"session.welcome","id":1,"body":{{{body}}}}}"#);
        assert_eq!(device_in(&none), None);
    }
}
