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
use heem_core::timers::{TimerId, TimerKind, TimerState, next_repeat};
use heem_protocol::ids::{DeviceId, Timestamp};

use crate::lock;
use crate::storage::DeviceStore;
use crate::timers::{DesktopTimers, RefusedSignIn, snooze_timer, stop_timer};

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
        let ring = |due_at: Timestamp, rings_at: Timestamp| PhoneRing {
            timer_id: timer.timer_id.0.clone(),
            label: timer.label.clone(),
            is_alarm: timer.timer_kind == TimerKind::Alarm,
            due_at: due_at.0,
            rings_at: rings_at.0,
        };
        if let Some(snooze) = timer.snoozed {
            alarms
                .waiting
                .push(ring(snooze.due_at, snooze.snoozed_until));
        } else if let Some(now) = timer.ringing {
            alarms.ringing.push(ring(now.due_at, now.rang_at));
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
    /// What was heard, as of the start of this step.
    heard: Arc<Mutex<Vec<SoundingRing>>>,
    told: Option<PhoneAlarms>,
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
        Self {
            timers: timers
                .with_refused_sign_in(refused.clone())
                .with_heard(Arc::new(is_heard)),
            store,
            refused,
            from_kotlin,
            heard,
            told: None,
        }
    }

    /// One step: ring what is heard, then take in what the person did, and only
    /// then tell. So a ring that Kotlin made and the person stopped before this
    /// process ran is never told as ringing.
    pub async fn step(
        &mut self,
        now: Timestamp,
        cal: &dyn LocalCalendar,
        listener: &dyn AlarmsTold,
    ) -> Result<(), PortError> {
        // Read once: an act that comes during the step waits for the next, when
        // its ring is known too.
        let acts = lock(&self.from_kotlin.acts).clone();
        // What was stopped or snoozed had been heard.
        let acted = acts.iter().map(|act| SoundingRing {
            timer_id: act.timer_id.clone(),
            due_at: act.due_at,
            since: act.acted_at,
        });
        let sounding = lock(&self.from_kotlin.sounding).clone();
        *lock(&self.heard) = sounding.into_iter().chain(acted).collect();
        self.timers.step(now, cal).await?;
        if !acts.is_empty() {
            for act in &acts {
                self.take_in(act)?;
            }
            lock(&self.from_kotlin.acts).retain(|act| !acts.contains(act));
            listener.acts_settled(acts);
        }
        let alarms = self.alarms(cal)?;
        if self.told.as_ref() != Some(&alarms) {
            self.told = Some(alarms.clone());
            listener.alarms(alarms);
        }
        Ok(())
    }

    fn take_in(&self, act: &AlarmAct) -> Result<(), PortError> {
        let timer_id = TimerId(act.timer_id.clone());
        let due_at = Timestamp(act.due_at);
        // False: that ring is over already, here or on another device.
        let _ = if act.snoozed {
            snooze_timer(&self.store, &timer_id, due_at, Timestamp(act.acted_at))?
        } else {
            stop_timer(&self.store, &timer_id, due_at)?
        };
        Ok(())
    }

    fn alarms(&self, cal: &dyn LocalCalendar) -> Result<PhoneAlarms, PortError> {
        if self.refused.is_refused() {
            return Ok(PhoneAlarms::default());
        }
        let Some(generation) = self.store.signed_in_generation()? else {
            return Ok(PhoneAlarms::default());
        };
        Ok(PhoneAlarms {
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
    use heem_core::timers::SNOOZE_MS;
    use heem_protocol::ids::{LogId, Seq, TimerId as WireTimerId};
    use heem_protocol::sync::{Events, LogEvent};
    use heem_protocol::timers::{TIMER_SET, TIMER_STOPPED, TimerSet};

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
        assert_eq!(phone.step(62_000), PhoneAlarms::default());
    }

    #[test]
    fn a_ring_stopped_before_this_process_ran_is_not_told_as_ringing() {
        let mut phone = Phone::new();
        // Kotlin rang it by the system's alarm; it was snoozed, and then stopped.
        phone.act(true, 61_000);
        phone.act(false, 61_000 + SNOOZE_MS + 5);
        let alarms = phone.step(61_000 + SNOOZE_MS + 10);
        assert_eq!(alarms, PhoneAlarms::default());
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
        assert_eq!(alarms.waiting, [ring(61_000 + SNOOZE_MS)]);
        // The sound of before the snooze is not the one of after it.
        let back = 61_000 + SNOOZE_MS + 100;
        assert!(phone.step(back).ringing.is_empty());
        phone.sounds(back);
        assert_eq!(phone.step(back).ringing, [ring(back)]);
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
    fn nothing_rings_on_a_phone_that_was_removed() {
        let mut phone = Phone::new();
        phone.step(1_000);
        phone.runner.refused.set(true);
        assert_eq!(phone.step(2_000), PhoneAlarms::default());
    }
}
