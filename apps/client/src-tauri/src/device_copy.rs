//! What the page asks of the device's own copy of the household's data
//! (`device_copy.*`), answered from the device store, also while offline.
//!
//! - Settings are not kept in a table of their own: they are folded from the
//!   `setting.changed` events in the saved copy of the logs. The latest event of
//!   a record is the value, and its `seq` is the record's version. A save is a
//!   `setting.changed` change in the outbox; the relay pushes it, and the answer
//!   is the server's push result, seen through the server message observer.
//! - Timers are read from the device's timer tables.
//! - People: the server writes no household person events yet (it keeps no
//!   name for a person), so the list is empty until it does.
//! - A photo is fetched from the server as bytes for each request, not kept.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures::channel::oneshot;
use futures::future::{Either, select};
use futures_timer::Delay;
use heem_bridge::relay::{DeviceCopyHost, DeviceCopyReply};
use heem_core::ports::PortError;
use heem_core::ports::storage::{OutboxStore, ReadPositionStore};
use heem_core::settings::{self, SETTING_CHANGED, SettingChanged};
use heem_core::sync::SyncClient;
use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
use heem_protocol::admin::SettingOwner;
use heem_protocol::device_copy::{
    DevicePeople, DevicePeopleRead, DevicePersonPhoto, DevicePersonPhotoRead, DeviceSettingSave,
    DeviceSettingSaveOutcome, DeviceSettingSaved, DeviceSettingValue, DeviceSettings,
    DeviceSettingsRead, DeviceTimers, DeviceTimersRead,
};
use heem_protocol::ids::{ChangeId, LogId, Seq, Version};
use heem_protocol::sync::{Change, LogEvent, PushResult};
use heem_protocol::timers::{HouseholdTimer, TimerSet};
use heem_protocol::Envelope;

use crate::figures::{ConnectionSource, SnapshotFetcher};
use crate::storage::DeviceStore;

/// How long a save waits for the server's answer. After it the change leaves
/// the outbox and the page is told it was not saved.
const SAVE_WAIT: Duration = Duration::from_secs(15);

/// The reason the server gives a setting change the person may not make.
const NOT_ALLOWED: &str = "you may not change this setting";

/// Tells the page that the timers changed. The host sets what it does once the
/// page's way in exists; until then a notice goes nowhere.
#[derive(Default)]
pub struct TimersNotice(Mutex<Option<Arc<dyn Fn() + Send + Sync>>>);

impl TimersNotice {
    /// What to do on a notice.
    pub fn set(&self, tell: impl Fn() + Send + Sync + 'static) {
        *lock(&self.0) = Some(Arc::new(tell));
    }

    /// Tell the page, when it can be told.
    pub fn fire(&self) {
        let tell = lock(&self.0).clone();
        if let Some(tell) = tell {
            tell();
        }
    }
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The device's copy as the page reads it.
pub struct DeviceCopy {
    store: Arc<DeviceStore>,
    sync: SyncClient,
    connection: ConnectionSource,
    /// Saves that wait for the server's answer, by their change.
    waiting: Mutex<HashMap<ChangeId, oneshot::Sender<DeviceSettingSaveOutcome>>>,
    changes_made: AtomicU64,
    timers_notice: Arc<TimersNotice>,
}

impl DeviceCopy {
    pub fn new(store: Arc<DeviceStore>, connection: ConnectionSource) -> Self {
        Self {
            sync: SyncClient::new(store.sync_stores()),
            store,
            connection,
            waiting: Mutex::new(HashMap::new()),
            changes_made: AtomicU64::new(0),
            timers_notice: Arc::new(TimersNotice::default()),
        }
    }

    /// The notice the timers runner fires after it changed the timers.
    pub fn timers_notice(&self) -> Arc<TimersNotice> {
        self.timers_notice.clone()
    }

    /// Look at a message from the server: a push result settles a waiting save.
    pub fn on_server_text(&self, text: &str) {
        if !text.contains("sync.push_result") {
            return;
        }
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        let Some(Ok(result)) = envelope.decode::<PushResult>() else {
            return;
        };
        let mut waiting = lock(&self.waiting);
        for accepted in result.accepted {
            if let Some(sender) = waiting.remove(&accepted.change) {
                let _ = sender.send(DeviceSettingSaveOutcome::Applied {
                    version: Version(accepted.seq.0),
                });
            }
        }
        for refused in result.refused {
            let Some(sender) = waiting.remove(&refused.change) else {
                continue;
            };
            let outcome = if refused.reason.as_deref() == Some(NOT_ALLOWED) {
                DeviceSettingSaveOutcome::Denied {
                    reason: NOT_ALLOWED.to_owned(),
                }
            } else {
                DeviceSettingSaveOutcome::Refused {
                    // The server's current event: its data holds the value.
                    current_value: refused
                        .current
                        .get("value")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                    current_version: refused.version,
                    reason: refused.reason,
                }
            };
            let _ = sender.send(outcome);
        }
    }

    /// Every setting the device holds, with the log it came from.
    async fn folded_settings(&self) -> Result<Vec<(LogId, DeviceSettingValue)>, PortError> {
        let mut found = Vec::new();
        for position in ReadPositionStore::all(&*self.store).await? {
            let events = self.sync.events(&position.log, Seq(0)).await?;
            // Oldest first, so the last event of a record wins.
            let mut latest: HashMap<String, &LogEvent> = HashMap::new();
            for event in events.iter().filter(|e| e.kind == SETTING_CHANGED) {
                if let Some(key) = &event.record_key {
                    latest.insert(key.clone(), event);
                }
            }
            for event in latest.into_values() {
                let Ok(changed) = serde_json::from_value::<SettingChanged>(event.data.clone())
                else {
                    continue;
                };
                found.push((
                    position.log.clone(),
                    DeviceSettingValue {
                        owner: owner_for_page(&changed.owner),
                        setting_key: changed.setting_key,
                        value: changed.value,
                        version: Version(event.seq.0),
                    },
                ));
            }
        }
        found.sort_by(|a, b| {
            (format!("{:?}", a.1.owner), &a.1.setting_key)
                .cmp(&(format!("{:?}", b.1.owner), &b.1.setting_key))
        });
        Ok(found)
    }

    async fn settings(&self) -> Result<DeviceSettings, PortError> {
        Ok(DeviceSettings {
            settings: self
                .folded_settings()
                .await?
                .into_iter()
                .map(|(_, setting)| setting)
                .collect(),
        })
    }

    /// The log a setting of this owner is kept in. A household device's value
    /// is in the household log, a personal device's in its person's log; the
    /// device does not know which, so it takes the log that holds the owner's
    /// settings, and the household log when none is held yet.
    async fn log_of(&self, owner: &SettingOwner) -> Result<LogId, PortError> {
        Ok(match owner {
            SettingOwner::Household => LogId::Household,
            SettingOwner::Person { person } => LogId::Person(person.clone()),
            SettingOwner::Device { .. } => self
                .folded_settings()
                .await?
                .into_iter()
                .find(|(_, setting)| setting.owner == *owner)
                .map_or(LogId::Household, |(log, _)| log),
        })
    }

    async fn save(&self, save: DeviceSettingSave) -> DeviceSettingSaved {
        let outcome = self.try_save(&save).await.unwrap_or_else(|error| {
            DeviceSettingSaveOutcome::Denied {
                reason: format!("not saved: {error}"),
            }
        });
        DeviceSettingSaved {
            owner: save.owner,
            setting_key: save.setting_key,
            outcome,
        }
    }

    async fn try_save(&self, save: &DeviceSettingSave) -> Result<DeviceSettingSaveOutcome, PortError> {
        let owner = owner_for_core(&save.owner);
        let data = SettingChanged {
            owner: owner.clone(),
            setting_key: save.setting_key.clone(),
            value: save.value.clone(),
        };
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let change = ChangeId(format!(
            "setting-{nanos}-{}",
            self.changes_made.fetch_add(1, Ordering::Relaxed)
        ));
        let change_record = Change {
            change: change.clone(),
            log: self.log_of(&save.owner).await?,
            record_key: Some(settings::record_key(&owner, &save.setting_key)),
            based_on: save.based_on_version,
            kind: SETTING_CHANGED.to_owned(),
            data: serde_json::to_value(&data)
                .map_err(|e| PortError::other(format!("setting data: {e}")))?,
        };
        let (sender, answer) = oneshot::channel();
        lock(&self.waiting).insert(change.clone(), sender);
        // The relay pushes the outbox about once a second while connected.
        if let Err(error) = self.sync.change(change_record).await {
            lock(&self.waiting).remove(&change);
            return Err(error);
        }
        match select(answer, Delay::new(SAVE_WAIT)).await {
            Either::Left((Ok(outcome), _)) => Ok(outcome),
            _ => {
                // No answer: take the change back, so it is not saved later
                // after the page was told it was not.
                lock(&self.waiting).remove(&change);
                OutboxStore::remove(&*self.store, vec![change]).await?;
                Ok(DeviceSettingSaveOutcome::Denied {
                    reason: "the server could not be reached".to_owned(),
                })
            }
        }
    }

    fn timers(&self) -> Result<DeviceTimers, PortError> {
        Ok(DeviceTimers {
            timers: self
                .store
                .load_timers()?
                .iter()
                .filter_map(household_timer)
                .collect(),
        })
    }

    async fn photo(&self, person_id: heem_protocol::ids::PersonId) -> DevicePersonPhoto {
        let none = DevicePersonPhoto {
            person_id: person_id.clone(),
            content_type: None,
            photo_base64: None,
        };
        let Some(connection) = (self.connection)() else {
            return none;
        };
        let Ok(fetcher) = SnapshotFetcher::new(&connection) else {
            return none;
        };
        match fetcher.person_photo(&person_id.0).await {
            Ok(Some((content_type, bytes))) => DevicePersonPhoto {
                person_id,
                content_type: Some(content_type),
                photo_base64: Some(STANDARD.encode(bytes)),
            },
            _ => none,
        }
    }
}

#[async_trait::async_trait]
impl DeviceCopyHost for DeviceCopy {
    async fn answer(&self, message: &Envelope) -> Option<DeviceCopyReply> {
        if message.is::<DeviceSettingsRead>() {
            return DeviceCopyReply::of(&self.settings().await.ok()?);
        }
        if let Some(Ok(save)) = message.decode::<DeviceSettingSave>() {
            return DeviceCopyReply::of(&self.save(save).await);
        }
        if message.is::<DeviceTimersRead>() {
            return DeviceCopyReply::of(&self.timers().ok()?);
        }
        if message.is::<DevicePeopleRead>() {
            return DeviceCopyReply::of(&DevicePeople { people: Vec::new() });
        }
        if let Some(Ok(read)) = message.decode::<DevicePersonPhotoRead>() {
            return DeviceCopyReply::of(&self.photo(read.person_id).await);
        }
        None
    }
}

fn owner_for_page(owner: &settings::SettingOwner) -> SettingOwner {
    match owner {
        settings::SettingOwner::Household => SettingOwner::Household,
        settings::SettingOwner::Person(person) => SettingOwner::Person {
            person: person.clone(),
        },
        settings::SettingOwner::Device(device) => SettingOwner::Device {
            device: device.clone(),
        },
    }
}

fn owner_for_core(owner: &SettingOwner) -> settings::SettingOwner {
    match owner {
        SettingOwner::Household => settings::SettingOwner::Household,
        SettingOwner::Person { person } => settings::SettingOwner::Person(person.clone()),
        SettingOwner::Device { device } => settings::SettingOwner::Device(device.clone()),
    }
}

/// A timer of the device's table as the page reads it. The kinds and states
/// have one spelling on both sides.
fn household_timer(timer: &DeviceTimer) -> Option<HouseholdTimer> {
    let name = |text: &str| serde_json::Value::String(text.to_owned());
    Some(HouseholdTimer {
        timer: TimerSet {
            timer_id: heem_protocol::ids::TimerId(timer.timer_id.0.clone()),
            kind: serde_json::from_value(name(timer.timer_kind.as_str())).ok()?,
            label: timer.label.clone(),
            set_by: timer.set_by_person_id.clone(),
            set_on: timer.set_on_device_id.clone(),
            ring_on: timer.ring_on_device_id.clone(),
            duration_ms: timer.duration_ms,
            minute_of_day: timer.minute_of_day,
            repeat_days: timer
                .repeat_days
                .iter()
                .filter_map(|day| serde_json::from_value(serde_json::to_value(day).ok()?).ok())
                .collect(),
            started_at: timer.started_at,
            next_due_at: timer.next_due_at,
        },
        state: serde_json::from_value(name(timer.timer_state.as_str())).ok()?,
        remaining_ms: timer.remaining_ms,
    })
}
