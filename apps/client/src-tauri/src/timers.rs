//! The desktop app rings timers from its own copy.
//!
//! About once a second the runner takes the timer events the sync client has
//! saved into the device's own timer tables, rings what is due on this device,
//! and queues a `timer.rang_on_device` change for the server. It works while
//! the server cannot be reached: the copy and the device's id are kept in the
//! device store.

use std::collections::HashMap;
use std::error::Error;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use heem_bridge::tauri::EVENT as BRIDGE_EVENT;
use heem_core::notifications::schedule::{FixedOffsetCalendar, LocalCalendar};
use heem_core::ports::PortError;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::sync::SyncClient;
use heem_core::timers::{DeviceTimers, TimerId};
use heem_protocol::Envelope;
use heem_protocol::ids::{ChangeId, LogId, Seq, Timestamp};
use heem_protocol::session::Welcome;
use heem_protocol::signin::Granted;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Listener};

use crate::storage::DeviceStore;

/// The event the webview gets when a timer rings on this device.
pub const RINGING_EVENT: &str = "heem-timers:ringing";

/// How often the runner looks for a timer that is due.
const STEP_EVERY: Duration = Duration::from_secs(1);

/// A timer that rings now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ringing {
    /// The timer's id.
    pub timer_id: String,
    /// What the person called it.
    pub label: String,
    /// The moment this occurrence was due, in milliseconds since 1970.
    pub due_at: i64,
}

/// Where a ringing timer goes.
///
/// How a ring reaches the person (sound, an OS notification, a screen) is an
/// open question: nothing listens to the app's sink yet.
pub trait RingSink: Send + Sync {
    /// A timer rings.
    fn ring(&self, ringing: Ringing);
}

/// The app's sink: logs the ring and emits `heem-timers:ringing` to the webview.
pub struct TauriRingSink {
    app: AppHandle,
}

impl TauriRingSink {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl RingSink for TauriRingSink {
    fn ring(&self, ringing: Ringing) {
        eprintln!(
            "heem: timer {} rings ({}), due at {}",
            ringing.timer_id, ringing.label, ringing.due_at
        );
        if let Err(error) = self.app.emit(RINGING_EVENT, ringing) {
            eprintln!("heem: could not emit {RINGING_EVENT}: {error}");
        }
    }
}

/// Keeps the timer copy up to date from the saved events and rings what is due.
pub struct DesktopTimers {
    store: Arc<DeviceStore>,
    sync: SyncClient,
    sink: Arc<dyn RingSink>,
    /// The last event applied per log. Lost on a restart: applying again is harmless.
    applied: Mutex<HashMap<LogId, Seq>>,
}

impl DesktopTimers {
    pub fn new(store: Arc<DeviceStore>, sink: Arc<dyn RingSink>) -> Self {
        let sync = SyncClient::new(store.sync_stores());
        Self {
            store,
            sync,
            sink,
            applied: Mutex::new(HashMap::new()),
        }
    }

    /// One step: apply new timer events, then ring what is due. Does nothing
    /// until the device knows its own id.
    pub async fn step(&self, now: Timestamp, cal: &dyn LocalCalendar) -> Result<(), PortError> {
        let Some(device) = self.store.signed_in_device()? else {
            return Ok(());
        };
        let timers = DeviceTimers::new(self.store.clone(), device);

        for position in ReadPositionStore::all(&*self.store).await? {
            let after = self
                .applied
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&position.log)
                .copied()
                .unwrap_or(Seq(0));
            let mut last = after;
            for event in self.sync.events(&position.log, after).await? {
                if event.kind.starts_with("timer.") {
                    timers.apply(&event, now, cal)?;
                }
                last = last.max(event.seq);
            }
            self.applied
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(position.log, last);
        }

        for timer in timers.due(now)? {
            let Some(due_at) = timer.next_due_at else {
                continue;
            };
            // The same occurrence always has the same change id, so a resend is harmless.
            let change_id = ChangeId(format!("rang-{}-{}", timer.timer_id.0, due_at.0));
            let change = timers.rang_locally(
                &TimerId(timer.timer_id.0.clone()),
                due_at,
                now,
                change_id,
                cal,
            )?;
            self.sync.change(change).await?;
            self.sink.ring(Ringing {
                timer_id: timer.timer_id.0,
                label: timer.label,
                due_at: due_at.0,
            });
        }
        Ok(())
    }
}

fn now() -> Timestamp {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Timestamp(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

/// The calendar of the system's current UTC offset. A proper local calendar
/// (daylight saving, the household's time zone) comes later.
fn system_calendar() -> FixedOffsetCalendar {
    use chrono::Offset;
    let seconds = chrono::Local::now().offset().fix().local_minus_utc();
    FixedOffsetCalendar {
        offset_minutes: seconds / 60,
    }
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
fn keep_device_ids(app: &AppHandle, store: Arc<DeviceStore>) {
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

/// Starts the desktop timers: keeps the device id and runs a step every second.
pub fn start(app: &AppHandle, store: Arc<DeviceStore>) -> Result<(), Box<dyn Error>> {
    keep_device_ids(app, store.clone());
    let runner = DesktopTimers::new(store, Arc::new(TauriRingSink::new(app.clone())));
    tauri::async_runtime::spawn_blocking(move || {
        loop {
            if let Err(error) = futures::executor::block_on(runner.step(now(), &system_calendar()))
            {
                eprintln!("heem: timer step failed: {error}");
            }
            std::thread::sleep(STEP_EVERY);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use heem_core::ports::storage::OutboxStore;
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

    #[test]
    fn a_due_timer_rings_once_and_queues_one_change() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
        let device = DeviceId("d1".into());
        store.keep_signed_in_device(&device, 0).unwrap();
        let sink = Arc::new(Recording::default());
        let runner = DesktopTimers::new(store.clone(), sink.clone());

        let set = TimerSet {
            timer_id: WireTimerId("a".into()),
            kind: TimerKind::Timer,
            label: "eggs".into(),
            set_by: None,
            set_on: device,
            ring_on: None,
            duration_ms: Some(60_000),
            minute_of_day: None,
            repeat_days: Vec::new(),
            started_at: Some(Timestamp(0)),
            next_due_at: None,
        };
        let event = LogEvent {
            seq: Seq(1),
            kind: TIMER_SET.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: Timestamp(0),
            data: serde_json::to_value(set).unwrap(),
        };
        futures::executor::block_on(async {
            runner
                .sync
                .on_events(Events {
                    log: LogId::Household,
                    events: vec![event],
                })
                .await
                .unwrap();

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
    fn a_welcome_and_a_grant_tell_the_device_id() {
        let body = r#""version":{"major":1,"minor":0},"server_version":"x","household_name":"h""#;
        let welcome =
            format!(r#"{{"type":"session.welcome","id":1,"body":{{{body},"device":"d9"}}}}"#);
        assert_eq!(device_in(&welcome), Some(DeviceId("d9".into())));
        let none = format!(r#"{{"type":"session.welcome","id":1,"body":{{{body}}}}}"#);
        assert_eq!(device_in(&none), None);
    }
}
