//! The alarms and timers that ring on a phone or tablet, from its own copy.
//!
//! The runner is the desktop's ([`DesktopTimers`]). Here it is followed by one
//! list for Kotlin: what rings now, and what waits to ring. Kotlin makes the
//! sound and the screen, and sets an exact alarm of the system for what waits,
//! so it also rings when this process does not run. What the person did with a
//! ring meanwhile, Stop or Snooze, comes back as an [`AlarmAct`].

use std::sync::{Arc, Mutex};

use heem_core::notifications::schedule::LocalCalendar;
use heem_core::ports::PortError;
use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
use heem_core::timers::{SNOOZE_MS, TimerId, TimerKind, TimerState, next_repeat};
use heem_device_copy::{snooze_timer, stop_timer};
use heem_protocol::ids::{DeviceId, Timestamp};
use heem_protocol::sync::LogEvent;
use heem_protocol::timers::{
    TIMER_CHANGED, TIMER_EXTENDED, TIMER_RESTARTED, TIMER_RESUMED, TIMER_STOPPED, TimerChanged,
    TimerExtended, TimerRestarted, TimerResumed, TimerStopped,
};

use crate::lock;
use crate::storage::DeviceStore;
use crate::timers::{DesktopTimers, RefusedSignIn};

/// One occurrence of an alarm or a timer that rings on this phone.
#[cfg_attr(target_os = "android", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneRing {
    pub timer_id: String,
    /// What the person called it. May be empty.
    pub label: String,
    /// An alarm; a timer otherwise.
    pub is_alarm: bool,
    /// The occurrence: when it was due, in milliseconds since 1970.
    pub due_at: i64,
    /// When it rings or began to ring: later than `due_at` after a snooze.
    pub rings_at: i64,
    /// When the person snoozed it, if they did.
    pub snoozed_at: Option<i64>,
}

/// Everything that rings on this phone, now and next.
#[cfg_attr(target_os = "android", derive(uniffi::Record))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhoneAlarms {
    /// What rings until somebody stops or snoozes it.
    pub ringing: Vec<PhoneRing>,
    /// The next occurrence of each one that waits, and what is snoozed. The
    /// earliest first. One that repeats is there for the next two weeks, so
    /// it goes on ringing while this process cannot run.
    pub waiting: Vec<PhoneRing>,
    /// Whether they also ring while Do Not Disturb blocks alarms.
    pub through_do_not_disturb: bool,
    /// Whether this phone is signed in. Without a sign-in nothing rings, and
    /// what Kotlin holds goes.
    pub signed_in: bool,
    /// The timers that may still ring here. What is not among them was
    /// cancelled, switched off, paused or moved to another device.
    pub timers_here: Vec<String>,
    /// What somebody ended since the last time. An occurrence that is only
    /// missing from the lists above was not: the server may have rung it, and
    /// then it still has to be heard here.
    pub ended: Vec<EndedRing>,
}

/// An occurrence that a person ended.
#[cfg_attr(target_os = "android", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndedRing {
    pub timer_id: String,
    /// The occurrence. None: every one, but for `but_due_at`.
    pub due_at: Option<i64>,
    /// The one an edit gave the timer: that still rings.
    pub but_due_at: Option<i64>,
    /// When Stop was pressed. What was snoozed after that still rings.
    pub stopped_at: Option<i64>,
}

/// What this event ends: a person's stop, or an edit of when it rings. The
/// server's own ring or stop ends nothing, nor does a new name.
fn ended_by(event: &LogEvent) -> Option<EndedRing> {
    fn body<T: serde::de::DeserializeOwned>(event: &LogEvent) -> Option<T> {
        serde_json::from_value(event.data.clone()).ok()
    }
    let edited = |timer_id: heem_protocol::ids::TimerId, next: Option<Timestamp>| EndedRing {
        timer_id: timer_id.0,
        due_at: None,
        but_due_at: next.map(|next| next.0),
        stopped_at: None,
    };
    match event.kind.as_str() {
        TIMER_STOPPED => {
            let stopped: TimerStopped = body(event)?;
            stopped.stopped_by_person.then_some(EndedRing {
                timer_id: stopped.timer_id.0,
                due_at: Some(stopped.due_at.0),
                but_due_at: None,
                stopped_at: stopped.stopped_at.map(|at| at.0),
            })
        }
        TIMER_CHANGED => {
            let changed: TimerChanged = body(event)?;
            let when = changed.duration_ms.is_some()
                || changed.minute_of_day.is_some()
                || changed.repeat_days.is_some();
            when.then(|| edited(changed.timer_id, changed.next_due_at))
        }
        TIMER_RESUMED => {
            let resumed: TimerResumed = body(event)?;
            Some(edited(resumed.timer_id, Some(resumed.next_due_at)))
        }
        TIMER_EXTENDED => {
            let extended: TimerExtended = body(event)?;
            Some(edited(extended.timer_id, extended.next_due_at))
        }
        TIMER_RESTARTED => {
            let restarted: TimerRestarted = body(event)?;
            Some(edited(restarted.timer_id, Some(restarted.next_due_at)))
        }
        _ => None,
    }
}

/// An occurrence that Kotlin makes a sound for.
#[cfg_attr(target_os = "android", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundingRing {
    pub timer_id: String,
    pub due_at: i64,
    /// Since when it is heard, in milliseconds since 1970.
    pub since: i64,
}

/// What Kotlin said, for the next step of the runner.
#[derive(Default)]
pub struct FromKotlin {
    pub acts: Mutex<Vec<AlarmAct>>,
    /// Everything that sounds now.
    pub sounding: Mutex<Vec<SoundingRing>>,
    /// Held while the alarms are read and told, and while a sign-in begins or
    /// ends, so that no list from before comes after it.
    pub telling: Mutex<()>,
}

/// How far ahead the repeats of an alarm are told.
const REPEATS_AHEAD_MS: i64 = 14 * 86_400_000;

/// What the person did with a ring.
#[cfg_attr(target_os = "android", derive(uniffi::Record))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlarmAct {
    pub timer_id: String,
    pub due_at: i64,
    /// Snoozed; stopped otherwise.
    pub snoozed: bool,
    /// When, in milliseconds since 1970. A snooze counts from here.
    pub acted_at: i64,
}

/// What rings on `device` and what waits to. The repeats follow `cal`.
fn alarms_of(timers: &[DeviceTimer], device: &DeviceId, cal: &dyn LocalCalendar) -> PhoneAlarms {
    let mut alarms = PhoneAlarms::default();
    for timer in timers {
        let rings_on = timer
            .ring_on_device_id
            .as_ref()
            .unwrap_or(&timer.set_on_device_id);
        if timer.timer_kind == TimerKind::Reminder
            || rings_on != device
            || !timer.switched_on
            || timer.timer_state == TimerState::Paused
        {
            continue;
        }
        alarms.timers_here.push(timer.timer_id.0.clone());
        let ring = |due_at: Timestamp, rings_at: Timestamp| PhoneRing {
            timer_id: timer.timer_id.0.clone(),
            label: timer.label.clone(),
            is_alarm: timer.timer_kind == TimerKind::Alarm,
            due_at: due_at.0,
            rings_at: rings_at.0,
            snoozed_at: None,
        };
        if let Some(snooze) = timer.snoozed {
            alarms.waiting.push(PhoneRing {
                snoozed_at: Some(snooze.snoozed_at().0),
                ..ring(snooze.due_at, snooze.snoozed_until)
            });
        } else if let Some(now) = timer.ringing {
            alarms.ringing.push(PhoneRing {
                snoozed_at: now.snoozed_at.map(|at| at.0),
                ..ring(now.due_at, now.rang_at)
            });
        }
        if let Some(due) = timer.next_due_at
            && timer.timer_state != TimerState::Done
            && timer.last_rang_due_at != Some(due)
        {
            alarms.waiting.push(ring(due, due));
            if let Some(minute) = timer.minute_of_day
                && !timer.repeat_days.is_empty()
            {
                let mut at = next_repeat(minute, &timer.repeat_days, due, cal);
                while at.0 <= due.0 + REPEATS_AHEAD_MS {
                    alarms.waiting.push(ring(at, at));
                    at = next_repeat(minute, &timer.repeat_days, at, cal);
                }
            }
        }
    }
    alarms.ringing.sort_by_key(|ring| ring.rings_at);
    alarms.waiting.sort_by_key(|ring| ring.rings_at);
    alarms
}

/// Who hears of the alarms.
pub trait AlarmsTold: Send + Sync {
    /// The list changed.
    fn alarms(&self, alarms: PhoneAlarms);
    /// These were taken into the timers, or were about a ring that is over:
    /// they need not be handed in again.
    fn acts_settled(&self, acts: Vec<AlarmAct>);
}

/// Rings this phone's timers and keeps Kotlin's list in step.
pub struct PhoneAlarmRunner {
    store: Arc<DeviceStore>,
    timers: DesktopTimers,
    refused: RefusedSignIn,
    from_kotlin: Arc<FromKotlin>,
    /// What counts as heard at this point of the step.
    heard: Arc<Mutex<Vec<SoundingRing>>>,
    /// What was ended and not told yet.
    ended: Arc<Mutex<Vec<EndedRing>>>,
    told: Option<PhoneAlarms>,
    /// How often home had signed the phone in when that was told.
    told_at_sign_in: u64,
}

impl PhoneAlarmRunner {
    /// `timers` ring only what Kotlin says that is heard: a ring that is
    /// reported is one the server does not deliver any more.
    pub fn new(
        store: Arc<DeviceStore>,
        timers: DesktopTimers,
        refused: RefusedSignIn,
        from_kotlin: Arc<FromKotlin>,
    ) -> Self {
        let heard: Arc<Mutex<Vec<SoundingRing>>> = Arc::default();
        let known = heard.clone();
        let is_heard = move |timer_id: &TimerId, due_at: Timestamp, since: Timestamp| {
            lock(&known).iter().any(|ring| {
                ring.timer_id == timer_id.0 && ring.due_at == due_at.0 && ring.since >= since.0
            })
        };
        let ended: Arc<Mutex<Vec<EndedRing>>> = Arc::default();
        let to_tell = ended.clone();
        let on_event = move |event: &LogEvent| lock(&to_tell).extend(ended_by(event));
        Self {
            timers: timers
                .with_refused_sign_in(refused.clone())
                .with_heard(Arc::new(is_heard))
                .with_events(Arc::new(on_event)),
            store,
            refused,
            from_kotlin,
            heard,
            ended,
            told: None,
            told_at_sign_in: 0,
        }
    }

    /// One step: take in the new events, then what the person did, then ring
    /// what is heard, and only then tell. So a ring that Kotlin made and the
    /// person stopped before this process ran is never told as ringing.
    pub async fn step(
        &mut self,
        now: Timestamp,
        cal: &dyn LocalCalendar,
        listener: &dyn AlarmsTold,
    ) -> Result<(), PortError> {
        // Read once: an act that comes during the step waits for the next, when
        // its ring is known too.
        let mut acts = lock(&self.from_kotlin.acts).clone();
        if !acts.is_empty() {
            lock(&self.heard).clear();
            self.timers.step(now, cal).await?;
            // One after the other, each at the moment it was done: a stop on
            // Monday moves the alarm on to Tuesday, which was snoozed.
            acts.sort_by_key(|act| (act.acted_at, act.due_at));
            let mut settled = Vec::new();
            for act in &acts {
                // What was stopped or snoozed had been heard, or was seen.
                *lock(&self.heard) = vec![SoundingRing {
                    timer_id: act.timer_id.clone(),
                    due_at: act.due_at,
                    since: act.acted_at,
                }];
                self.timers.step(Timestamp(act.acted_at), cal).await?;
                if self.take_in(act)? || self.is_over(act, &acts, now) {
                    settled.push(act.clone());
                }
            }
            if !settled.is_empty() {
                lock(&self.from_kotlin.acts).retain(|act| !settled.contains(act));
                listener.acts_settled(settled);
            }
        }
        *lock(&self.heard) = lock(&self.from_kotlin.sounding).clone();
        self.timers.step(now, cal).await?;
        self.tell(cal, listener)
    }

    /// Tell what changed since the last time.
    fn tell(
        &mut self,
        cal: &dyn LocalCalendar,
        listener: &dyn AlarmsTold,
    ) -> Result<(), PortError> {
        let from_kotlin = self.from_kotlin.clone();
        let _telling = lock(&from_kotlin.telling);
        // Kotlin sets nothing for a phone whose removal it knows of, until home
        // signs it in: what it was told before that is told again.
        let sign_ins = self.refused.sign_ins();
        if sign_ins != self.told_at_sign_in {
            self.told_at_sign_in = sign_ins;
            self.told = None;
        }
        let alarms = self.alarms(cal)?;
        let unsaid = PhoneAlarms {
            ended: Vec::new(),
            ..alarms.clone()
        };
        if self.told.as_ref() != Some(&unsaid) || !alarms.ended.is_empty() {
            self.told = Some(unsaid);
            listener.alarms(alarms);
        }
        Ok(())
    }

    /// Carry out an act on the timers. False when that occurrence is not the
    /// one the timer rang last.
    fn take_in(&self, act: &AlarmAct) -> Result<bool, PortError> {
        let timer_id = TimerId(act.timer_id.clone());
        let due_at = Timestamp(act.due_at);
        if act.snoozed {
            snooze_timer(&self.store, &timer_id, due_at, Timestamp(act.acted_at))
        } else {
            stop_timer(&self.store, &timer_id, due_at, Timestamp(act.acted_at))
        }
    }

    /// Whether an act that could not be carried out has nothing left to do. A
    /// stop has: that ring is over. A snooze has once it ran out, when Kotlin
    /// rang it again, or when the person did something else with the ring.
    fn is_over(&self, act: &AlarmAct, acts: &[AlarmAct], now: Timestamp) -> bool {
        !act.snoozed
            || act.acted_at + SNOOZE_MS <= now.0
            || acts.iter().any(|later| {
                later.timer_id == act.timer_id
                    && later.due_at == act.due_at
                    && later.acted_at > act.acted_at
            })
    }

    fn alarms(&self, cal: &dyn LocalCalendar) -> Result<PhoneAlarms, PortError> {
        if self.refused.is_refused() {
            return Ok(PhoneAlarms::default());
        }
        let Some(generation) = self.store.signed_in_generation()? else {
            return Ok(PhoneAlarms::default());
        };
        Ok(PhoneAlarms {
            signed_in: true,
            ended: std::mem::take(&mut *lock(&self.ended)),
            through_do_not_disturb: self.store.rings_through_do_not_disturb()?,
            ..alarms_of(&self.store.load_timers()?, &generation.device, cal)
        })
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use heem_core::notifications::schedule::FixedOffsetCalendar;
    use heem_core::sync::SyncClient;
    use heem_protocol::ids::{LogId, Seq, TimerId as WireTimerId};
    use heem_protocol::sync::Events;
    use heem_protocol::timers::{TIMER_RANG, TIMER_SET, TimerSet};

    use super::*;
    use crate::timers::{RingSink, Ringing};

    const CAL: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 0 };

    struct NoSink;
    impl RingSink for NoSink {
        fn ring(&self, _ringing: Ringing) {}
    }

    #[derive(Default)]
    struct Told {
        alarms: Mutex<Vec<PhoneAlarms>>,
        settled: Mutex<Vec<AlarmAct>>,
    }

    impl AlarmsTold for Told {
        fn alarms(&self, alarms: PhoneAlarms) {
            lock(&self.alarms).push(alarms);
        }
        fn acts_settled(&self, acts: Vec<AlarmAct>) {
            lock(&self.settled).extend(acts);
        }
    }

    struct Phone {
        _dir: tempfile::TempDir,
        store: Arc<DeviceStore>,
        runner: PhoneAlarmRunner,
        from_kotlin: Arc<FromKotlin>,
        told: Told,
    }

    impl Phone {
        /// Signed in as `d1`, with the timers `a` (on this phone, due at
        /// 60 000) and `b` (on `d2`).
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
            store
                .keep_signed_in_device(&DeviceId("d1".into()), 0)
                .unwrap();
            let from_kotlin: Arc<FromKotlin> = Arc::default();
            let timers = DesktopTimers::new(store.clone(), Arc::new(NoSink));
            let runner = PhoneAlarmRunner::new(
                store.clone(),
                timers,
                RefusedSignIn::default(),
                from_kotlin.clone(),
            );
            let phone = Self {
                _dir: dir,
                store,
                runner,
                from_kotlin,
                told: Told::default(),
            };
            phone.server_says(1, TIMER_SET, set("a", "d1"));
            phone.server_says(2, TIMER_SET, set("b", "d2"));
            phone
        }

        fn server_says(&self, seq: u64, kind: &str, data: serde_json::Value) {
            let sync = SyncClient::new(self.store.sync_stores());
            let event = LogEvent {
                seq: Seq(seq),
                kind: kind.into(),
                record_key: Some(format!("timer:{}", data["timer_id"].as_str().unwrap())),
                by: None,
                at: Timestamp(0),
                data,
            };
            block_on(sync.on_events(Events {
                log: LogId::Household,
                events: vec![event],
            }))
            .unwrap();
        }

        fn step(&mut self, now: i64) -> PhoneAlarms {
            block_on(self.runner.step(Timestamp(now), &CAL, &self.told)).unwrap();
            lock(&self.told.alarms).last().unwrap().clone()
        }

        fn act(&self, snoozed: bool, acted_at: i64) {
            lock(&self.from_kotlin.acts).push(AlarmAct {
                timer_id: "a".into(),
                due_at: 60_000,
                snoozed,
                acted_at,
            });
        }

        /// Kotlin makes the sound of `a` since this moment.
        fn sounds(&self, since: i64) {
            *lock(&self.from_kotlin.sounding) = vec![SoundingRing {
                timer_id: "a".into(),
                due_at: 60_000,
                since,
            }];
        }

        /// How many changes wait for the server.
        fn waiting_changes(&self) -> usize {
            use heem_core::ports::storage::OutboxStore;
            block_on(OutboxStore::waiting(&*self.store)).unwrap().len()
        }
    }

    fn set(timer_id: &str, device: &str) -> serde_json::Value {
        serde_json::to_value(TimerSet {
            timer_id: WireTimerId(timer_id.into()),
            kind: heem_protocol::timers::TimerKind::Timer,
            label: "eggs".into(),
            set_by: None,
            set_on: DeviceId(device.into()),
            ring_on: None,
            duration_ms: Some(60_000),
            minute_of_day: None,
            due_date: None,
            repeat_days: Vec::new(),
            started_at: Some(Timestamp(0)),
            next_due_at: None,
        })
        .unwrap()
    }

    fn ring(rings_at: i64) -> PhoneRing {
        PhoneRing {
            timer_id: "a".into(),
            label: "eggs".into(),
            is_alarm: false,
            due_at: 60_000,
            rings_at,
            snoozed_at: None,
        }
    }

    #[test]
    fn it_waits_rings_and_ends_when_another_device_stops_it() {
        let mut phone = Phone::new();
        let waiting = phone.step(1_000);
        assert_eq!(waiting.waiting, [ring(60_000)]);
        assert!(waiting.ringing.is_empty());

        // Due, and not heard yet: it is not rung, and the server is not told.
        assert_eq!(phone.step(60_100), waiting);
        assert_eq!(phone.waiting_changes(), 0);

        phone.sounds(60_200);
        let ringing = phone.step(60_500);
        assert_eq!(ringing.ringing, [ring(60_500)]);
        assert!(ringing.waiting.is_empty());
        assert_eq!(phone.waiting_changes(), 1);
        // Nothing changed: nothing is told.
        phone.step(61_000);
        assert_eq!(lock(&phone.told.alarms).len(), 2);

        phone.server_says(
            3,
            TIMER_STOPPED,
            serde_json::json!({ "timer_id": "a", "due_at": 60_000, "stopped_by_person": true }),
        );
        let over = phone.step(62_000);
        assert!(is_quiet(&over));
        // Kotlin is told that somebody ended it, once.
        assert_eq!(over.ended.len(), 1);
        assert_eq!(over.ended[0].due_at, Some(60_000));
        phone.step(63_000);
        assert_eq!(lock(&phone.told.alarms).len(), 3);
    }

    /// Nothing rings, and nothing waits to.
    fn is_quiet(alarms: &PhoneAlarms) -> bool {
        alarms.ringing.is_empty() && alarms.waiting.is_empty()
    }

    #[test]
    fn a_ring_of_the_server_does_not_end_one_that_was_not_heard_here() {
        let mut phone = Phone::new();
        phone.step(1_000);
        // Android is late, so the server rang it after its ten seconds.
        phone.server_says(
            3,
            TIMER_RANG,
            serde_json::json!({
                "timer_id": "a", "due_at": 60_000, "notification_id": "n1", "rang_at": 70_000,
            }),
        );
        let told = phone.step(70_100);
        assert!(is_quiet(&told));
        // It may still ring here, and nobody ended it: Kotlin keeps it.
        assert_eq!(told.timers_here, ["a"]);
        assert!(told.ended.is_empty());
        // Stopped here then, the server hears of it.
        phone.act(false, 75_000);
        phone.step(75_100);
        assert_eq!(lock(&phone.told.settled).len(), 1);
        assert_eq!(phone.waiting_changes(), 1);

        // An edit of when it rings does end it, a new name does not.
        for (seq, data, ended) in [
            (4, serde_json::json!({ "timer_id": "a", "label": "x" }), 0),
            (
                5,
                serde_json::json!({ "timer_id": "a", "duration_ms": 9, "next_due_at": 90_000 }),
                1,
            ),
        ] {
            phone.server_says(seq, TIMER_CHANGED, data);
            let told = phone.step(80_000);
            assert_eq!(told.ended.len(), ended, "event {seq}");
        }
    }

    #[test]
    fn each_morning_is_settled_by_itself() {
        const DAY: i64 = 86_400_000;
        let monday = 1_796_626_800_000; // 7 December 2026, 07:00 UTC
        let mut phone = Phone::new();
        let mut work = set("a", "d1");
        work["timer_id"] = "w".into();
        work["kind"] = "alarm".into();
        work["duration_ms"] = serde_json::Value::Null;
        work["minute_of_day"] = 420.into();
        work["repeat_days"] = serde_json::json!(["monday", "tuesday", "wednesday"]);
        work["next_due_at"] = monday.into();
        phone.server_says(3, TIMER_SET, work);

        // Both done before the phone was unlocked: Rust runs on Tuesday.
        let act = |due_at: i64, snoozed| AlarmAct {
            timer_id: "w".into(),
            due_at,
            snoozed,
            acted_at: due_at + 30_000,
        };
        let tuesday = monday + DAY;
        *lock(&phone.from_kotlin.acts) = vec![act(monday, false), act(tuesday, true)];
        let told = phone.step(tuesday + 60_000);
        assert_eq!(lock(&phone.told.settled).len(), 2);
        let next: Vec<(i64, i64)> = told
            .waiting
            .iter()
            .filter(|ring| ring.timer_id == "w")
            .map(|ring| (ring.due_at, ring.rings_at))
            .take(2)
            .collect();
        let back = tuesday + 30_000 + SNOOZE_MS;
        assert_eq!(next, [(tuesday, back), (tuesday + DAY, tuesday + DAY)]);

        // A snooze that cannot be carried out is kept until it ran out.
        lock(&phone.told.settled).clear();
        *lock(&phone.from_kotlin.acts) = vec![act(monday, true)];
        phone.step(monday + 60_000);
        assert!(lock(&phone.told.settled).is_empty());
        phone.step(monday + 30_000 + SNOOZE_MS);
        assert_eq!(lock(&phone.told.settled).len(), 1);
    }

    #[test]
    fn a_ring_stopped_before_this_process_ran_is_not_told_as_ringing() {
        let mut phone = Phone::new();
        // Kotlin rang it by the system's alarm; it was snoozed, and then stopped.
        phone.act(true, 61_000);
        phone.act(false, 61_000 + SNOOZE_MS + 5);
        let alarms = phone.step(61_000 + SNOOZE_MS + 10);
        assert!(is_quiet(&alarms));
        assert_eq!(lock(&phone.told.settled).len(), 2);
        assert!(lock(&phone.from_kotlin.acts).is_empty());
    }

    #[test]
    fn a_snooze_counts_from_the_moment_the_person_pressed_it() {
        let mut phone = Phone::new();
        phone.sounds(60_200);
        phone.step(60_500);
        phone.act(true, 61_000);
        let alarms = phone.step(64_000);
        assert!(alarms.ringing.is_empty());
        let snoozed = |rings_at| PhoneRing {
            snoozed_at: Some(61_000),
            ..ring(rings_at)
        };
        assert_eq!(alarms.waiting, [snoozed(61_000 + SNOOZE_MS)]);
        // The sound of before the snooze is not the one of after it.
        let back = 61_000 + SNOOZE_MS + 100;
        assert!(phone.step(back).ringing.is_empty());
        phone.sounds(back);
        assert_eq!(phone.step(back).ringing, [snoozed(back)]);

        // Stopped on another phone before the snooze, and told only now.
        let stop = |stopped_at: i64| {
            serde_json::json!({
                "timer_id": "a", "due_at": 60_000, "stopped_by_person": true,
                "stopped_at": stopped_at,
            })
        };
        phone.server_says(3, TIMER_STOPPED, stop(60_900));
        let told = phone.step(back + 1_000);
        assert_eq!(told.ringing, [snoozed(back)]);
        assert_eq!(told.ended[0].stopped_at, Some(60_900));
        phone.server_says(4, TIMER_STOPPED, stop(back + 1_500));
        assert!(is_quiet(&phone.step(back + 2_000)));
    }

    #[test]
    fn a_daily_alarm_is_there_for_two_weeks_in_the_households_time() {
        use heem_core::settings::{SETTING_CHANGED, SettingChanged, SettingOwner};
        use heem_protocol::timers::Weekday::*;

        let phone = Phone::new();
        let zone = SettingChanged {
            owner: SettingOwner::Household,
            setting_key: "household_time_zone".into(),
            value: serde_json::json!("Europe/Amsterdam"),
        };
        let sync = SyncClient::new(phone.store.sync_stores());
        block_on(sync.on_events(Events {
            log: LogId::Household,
            events: vec![LogEvent {
                seq: Seq(3),
                kind: SETTING_CHANGED.into(),
                record_key: None,
                by: None,
                at: Timestamp(0),
                data: serde_json::to_value(zone).unwrap(),
            }],
        }))
        .unwrap();
        // 07:00 on Saturday 27 March 2027. Summer time starts that night.
        let first = 1_806_127_200_000;
        let daily = [
            Monday, Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday,
        ];
        let mut work = set("c", "d1");
        work["kind"] = "alarm".into();
        work["duration_ms"] = serde_json::Value::Null;
        work["minute_of_day"] = 420.into();
        work["repeat_days"] = serde_json::to_value(daily).unwrap();
        work["next_due_at"] = first.into();
        phone.server_says(4, TIMER_SET, work);

        let calendar = crate::system_calendar::household_calendar(&phone.store);
        let mut runner = phone.runner;
        block_on(runner.step(Timestamp(first - 1), &calendar, &phone.told)).unwrap();
        let told = lock(&phone.told.alarms).last().unwrap().clone();
        let mornings: Vec<i64> = told
            .waiting
            .iter()
            .filter(|ring| ring.timer_id == "c")
            .map(|ring| ring.rings_at - first)
            .collect();
        let day = 86_400_000;
        assert_eq!(mornings.len(), 15);
        // The clock went an hour forward: it is still 07:00 there.
        assert_eq!(&mornings[..3], [0, day - 3_600_000, 2 * day - 3_600_000]);
    }

    #[test]
    fn a_step_before_the_first_sign_in_is_kept_does_not_cost_the_alarms() {
        let mut phone = Phone::new();
        let device = phone.store.signed_in_generation().unwrap().unwrap().device;
        phone
            .store
            .lock()
            .unwrap()
            .execute("DELETE FROM signed_in_device", [])
            .unwrap();
        assert!(!phone.step(1_000).signed_in);
        phone.store.keep_signed_in_device(&device, 1).unwrap();
        phone.runner.refused.set(false);
        let told = phone.step(2_000);
        assert!(told.signed_in);
        assert_eq!(told.waiting.len(), 1);
    }

    #[test]
    fn the_alarms_are_told_again_once_home_signs_the_phone_in() {
        let mut phone = Phone::new();
        let first = phone.step(1_000);
        phone.step(2_000);
        assert_eq!(lock(&phone.told.alarms).len(), 1);
        phone.runner.refused.set(false);
        assert_eq!(phone.step(3_000), first);
        phone.step(4_000);
        assert_eq!(lock(&phone.told.alarms).len(), 2);
    }

    #[test]
    fn nothing_rings_on_a_phone_that_was_removed() {
        let mut phone = Phone::new();
        phone.step(1_000);
        phone.runner.refused.set(true);
        let told = phone.step(2_000);
        assert_eq!(told, PhoneAlarms::default());
        assert!(!told.signed_in);
    }
}
