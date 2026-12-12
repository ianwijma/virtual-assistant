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
use heem_core::figures::port::{AssistantFigureStore, FigurePackageStore};
use heem_core::ports::PortError;
use heem_core::ports::storage::{OutboxStore, ReadPositionStore};
use heem_core::settings::{self, SETTING_CHANGED, SettingChanged};
use heem_core::sync::SyncClient;
use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
use heem_protocol::Envelope;
use heem_protocol::admin::SettingOwner;
use heem_protocol::device_copy::{
    DeviceFigurePackage, DeviceFigurePackageRead, DevicePeople, DevicePeopleRead, DevicePerson,
    DevicePersonPhoto, DevicePersonPhotoRead, DeviceSettingSave, DeviceSettingSaveOutcome,
    DeviceSettingSaved, DeviceSettingValue, DeviceSettings, DeviceSettingsRead, DeviceTimers,
    DeviceTimersRead,
};
use heem_protocol::ids::{AssistantId, ChangeId, LogId, PersonId, Seq, Version};
use heem_protocol::session::Welcome;
use heem_protocol::signin::Granted;
use heem_protocol::sync::{Change, LogEvent, PushResult};
use heem_protocol::timers::{HouseholdTimer, TimerSet};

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
    /// The person this device belongs to, once the server has said so.
    own_person: Mutex<Option<PersonId>>,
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
            own_person: Mutex::new(None),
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
        let signed_in = text.contains("session.welcome") || text.contains("signin.granted");
        if !signed_in && !text.contains("sync.push_result") {
            return;
        }
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        // The person of this device, for the people list (kept in memory: the
        // device store has no place for it).
        let person = match envelope.decode::<Welcome>() {
            Some(Ok(welcome)) => welcome.person,
            _ => match envelope.decode::<Granted>() {
                Some(Ok(granted)) => granted.person,
                _ => None,
            },
        };
        if person.is_some() {
            *lock(&self.own_person) = person;
        }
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
        let outcome =
            self.try_save(&save)
                .await
                .unwrap_or_else(|error| DeviceSettingSaveOutcome::Denied {
                    reason: format!("not saved: {error}"),
                });
        DeviceSettingSaved {
            owner: save.owner,
            setting_key: save.setting_key,
            outcome,
        }
    }

    async fn try_save(
        &self,
        save: &DeviceSettingSave,
    ) -> Result<DeviceSettingSaveOutcome, PortError> {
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

    /// The people the device knows: the server writes no household person
    /// events yet, so only this device's own person, with no name and a photo
    /// flag from asking the server (offline: false).
    async fn people(&self) -> DevicePeople {
        let own = lock(&self.own_person).clone();
        let Some(person_id) = own else {
            return DevicePeople { people: Vec::new() };
        };
        let has_photo = self.photo(person_id.clone()).await.photo_base64.is_some();
        // The person's own `accent` setting, as the settings fold holds it.
        let accent = self
            .folded_settings()
            .await
            .unwrap_or_default()
            .into_iter()
            .find(|(_, setting)| {
                setting.setting_key == "accent"
                    && matches!(&setting.owner, SettingOwner::Person { person } if *person == person_id)
            })
            .map(|(_, setting)| setting.value);
        DevicePeople {
            people: vec![DevicePerson {
                person_id,
                name: String::new(),
                accent,
                has_photo,
            }],
        }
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
            return DeviceCopyReply::of(&self.people().await);
        }
        if let Some(Ok(read)) = message.decode::<DevicePersonPhotoRead>() {
            return DeviceCopyReply::of(&self.photo(read.person_id).await);
        }
        if let Some(Ok(read)) = message.decode::<DeviceFigurePackageRead>() {
            return DeviceCopyReply::of(&self.figure_package(read.assistant_id));
        }
        None
    }
}

impl DeviceCopy {
    /// The figure package kept for an assistant: the hash the assistant is told
    /// to show, and the zip kept under it. Both are absent when the assistant
    /// shows the sound wave or its package is not kept.
    fn figure_package(&self, assistant_id: AssistantId) -> DeviceFigurePackage {
        let found = self
            .store
            .assistant_figures()
            .into_iter()
            .find(|figure| figure.assistant_id == assistant_id)
            .and_then(|figure| figure.figure)
            .and_then(|figure| {
                let bytes = self.store.stored(&figure.package_hash)?;
                Some((figure.package_hash, bytes))
            });
        let (package_hash, package_base64) = match found {
            Some((hash, bytes)) => (Some(hash), Some(STANDARD.encode(bytes))),
            None => (None, None),
        };
        DeviceFigurePackage {
            assistant_id,
            package_hash,
            package_base64,
        }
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

/// Two devices of the real server in this process, each with its own relay core
/// and device store: what one saves the other reads after sync.
#[cfg(all(test, desktop))]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use heem_core::notifications::schedule::FixedOffsetCalendar;
    use heem_protocol::Message;
    use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
    use heem_protocol::setup::SetupSaved;
    use heem_protocol::signin::Granted;
    use heem_protocol::timers::{TIMER_SET, TimerKind};
    use heem_server::{ServerConfig, start};
    use serde_json::json;

    use super::*;
    use crate::discovery::joined::{SmtpSink, Ui};
    use crate::timers::{DesktopTimers, RingSink, Ringing};

    struct Silent;

    impl RingSink for Silent {
        fn ring(&self, _ringing: Ringing) {}
    }

    fn now() -> Timestamp {
        let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        Timestamp(i64::try_from(elapsed.as_millis()).unwrap())
    }

    /// A device of the household: its core, its page, its store and its id.
    struct Device {
        ui: Ui,
        store: Arc<DeviceStore>,
        copy: Arc<DeviceCopy>,
        id: DeviceId,
        person: PersonId,
        _dir: tempfile::TempDir,
    }

    async fn pair(address: &str, key: &str, sink: &SmtpSink) -> Device {
        let dir = tempfile::tempdir().unwrap();
        let (core, store, copy) =
            crate::relay_core_with_copy(dir.path(), crate::VoiceTaps::default()).unwrap();
        let mut ui = Ui::over(Arc::new(core));
        ui.connect(address, Some(key)).await;
        ui.sign_in(sink).await;
        let granted: Granted = ui
            .ask(
                "signin.register",
                json!({
                    "kind": "personal",
                    "form": "desktop",
                    "name": "Desk",
                    "capabilities": { "screen": true, "text_input": true },
                }),
            )
            .await;
        store
            .keep_signed_in_device(&granted.device, now().0)
            .unwrap();
        Device {
            ui,
            store,
            copy,
            id: granted.device,
            person: granted.person.expect("a personal device has a person"),
            _dir: dir,
        }
    }

    #[tokio::test]
    async fn the_kept_figure_package_of_an_assistant_is_answered() {
        use heem_core::figures::port::StoredFigurePackage;
        use heem_protocol::MessageIds;
        use heem_protocol::figure_files::{AssistantFigure, FigurePackageRef};

        let dir = tempfile::tempdir().unwrap();
        let (_core, store, copy) =
            crate::relay_core_with_copy(dir.path(), crate::VoiceTaps::default()).unwrap();
        let hash = "ab12".to_owned();
        store.keep(
            StoredFigurePackage {
                package_hash: hash.clone(),
                figure_id: "axolotl".into(),
                figure_version: "1".into(),
            },
            vec![0, 1, 2],
        );
        store.replace_assistant_figures(&[
            AssistantFigure {
                assistant_id: AssistantId("a1".into()),
                figure: Some(FigurePackageRef {
                    figure_id: "axolotl".into(),
                    figure_version: "1".into(),
                    package_hash: hash.clone(),
                    choices: Default::default(),
                }),
            },
            AssistantFigure {
                assistant_id: AssistantId("a2".into()),
                figure: None,
            },
        ]);
        let mut ids = MessageIds::new();
        for (assistant, found) in [("a1", true), ("a2", false), ("a3", false)] {
            let read = DeviceFigurePackageRead {
                assistant_id: AssistantId(assistant.into()),
            };
            let envelope = Envelope::new(ids.next(), &read).unwrap();
            let reply = copy.answer(&envelope).await.unwrap();
            assert_eq!(reply.kind, "device_copy.figure_package");
            let package: DeviceFigurePackage = serde_json::from_value(reply.body).unwrap();
            assert_eq!(package.package_hash.is_some(), found);
            if found {
                assert_eq!(package.package_hash.as_deref(), Some("ab12"));
                assert_eq!(package.package_base64.as_deref(), Some("AAEC"));
            } else {
                assert_eq!(package.package_base64, None);
            }
        }
    }

    /// Ask until the answer holds what is looked for (sync is not instant).
    async fn until<M: Message>(device: &mut Device, kind: &str, found: impl Fn(&M) -> bool) -> M {
        for _ in 0..100 {
            let answer: M = device.ui.ask(kind, json!({})).await;
            if found(&answer) {
                return answer;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("{kind} never held what was looked for");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_saved_setting_and_a_timer_reach_the_other_device() {
        let data = tempfile::tempdir().unwrap();
        let mut config = ServerConfig::new(data.path());
        config.https_port = 0;
        config.http_port = 0;
        config.announce_on_mdns = false;
        let server = start(config).await.expect("the server starts");
        let sink = SmtpSink::start().await;
        let address = format!("127.0.0.1:{}", server.https_addr.port());
        let key = server.server_key_fingerprint.clone();

        // Device 1 is the first: it sets the mail account up, then pairs.
        let dir = tempfile::tempdir().unwrap();
        let (core, store, copy) =
            crate::relay_core_with_copy(dir.path(), crate::VoiceTaps::default()).unwrap();
        let mut ui = Ui::over(Arc::new(core));
        ui.connect(&address, Some(&key)).await;
        let _: SetupSaved = ui
            .ask(
                "setup.mail_account",
                json!({
                    "host": "127.0.0.1", "port": sink.port, "security": "none",
                    "username": "", "password": "", "from_address": "heem@example.org",
                }),
            )
            .await;
        ui.sign_in(&sink).await;
        let granted: Granted = ui
            .ask(
                "signin.register",
                json!({
                    "kind": "personal", "form": "desktop", "name": "Desk",
                    "capabilities": { "screen": true, "text_input": true },
                }),
            )
            .await;
        store
            .keep_signed_in_device(&granted.device, now().0)
            .unwrap();
        let mut one = Device {
            ui,
            store,
            copy,
            id: granted.device,
            person: granted.person.expect("a personal device has a person"),
            _dir: dir,
        };
        let mut two = pair(&address, &key, &sink).await;

        // Device 1 saves a household setting: the server applies it.
        let saved: DeviceSettingSaved = one
            .ui
            .ask(
                "device_copy.setting_save",
                json!({
                    "owner": { "type": "household" },
                    "setting_key": "interface_language",
                    "value": "en",
                }),
            )
            .await;
        let DeviceSettingSaveOutcome::Applied { version } = saved.outcome else {
            panic!("not applied: {:?}", saved.outcome);
        };

        // Device 2 reads it, with that version, after sync.
        let settings: DeviceSettings = until(
            &mut two,
            "device_copy.settings_read",
            |s: &DeviceSettings| !s.settings.is_empty(),
        )
        .await;
        assert_eq!(settings.settings[0].setting_key, "interface_language");
        assert_eq!(settings.settings[0].value, json!("en"));
        assert_eq!(settings.settings[0].version, version);

        // A save based on an older version is refused with the current value.
        let stale: DeviceSettingSaved = two
            .ui
            .ask(
                "device_copy.setting_save",
                json!({
                    "owner": { "type": "household" },
                    "setting_key": "interface_language",
                    "value": "nl",
                    "based_on_version": 0,
                }),
            )
            .await;
        match stale.outcome {
            DeviceSettingSaveOutcome::Refused {
                current_value,
                current_version,
                ..
            } => {
                assert_eq!(current_value, json!("en"));
                assert_eq!(current_version, version);
            }
            other => panic!("not refused: {other:?}"),
        }

        // Device 2 pushes a timer; device 1 takes it into its copy and reads it.
        let timer_id = "0f5e3a52-1c7d-4a3e-9d0e-1f6a9a7b8c01";
        let set = TimerSet {
            timer_id: heem_protocol::ids::TimerId(timer_id.into()),
            kind: TimerKind::Timer,
            label: "eggs".into(),
            set_by: Some(two.person.clone()),
            set_on: two.id.clone(),
            ring_on: None,
            duration_ms: Some(3_600_000),
            minute_of_day: None,
            repeat_days: Vec::new(),
            started_at: Some(now()),
            next_due_at: None,
        };
        SyncClient::new(two.store.sync_stores())
            .change(Change {
                change: ChangeId("set-eggs".into()),
                // Timers and alarms are the household's.
                log: LogId::Household,
                record_key: Some(format!("timer:{timer_id}")),
                based_on: None,
                kind: TIMER_SET.into(),
                data: serde_json::to_value(&set).unwrap(),
            })
            .await
            .unwrap();
        let fired = Arc::new(AtomicUsize::new(0));
        let notice = one.copy.timers_notice();
        notice.set({
            let fired = fired.clone();
            move || {
                fired.fetch_add(1, Ordering::SeqCst);
            }
        });
        let runner =
            DesktopTimers::new(one.store.clone(), Arc::new(Silent)).with_notice(notice.clone());
        let mut timers = DeviceTimers { timers: vec![] };
        for _ in 0..100 {
            runner
                .step(now(), &FixedOffsetCalendar { offset_minutes: 0 })
                .await
                .unwrap();
            timers = one.ui.ask("device_copy.timers_read", json!({})).await;
            if !timers.timers.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(timers.timers.len(), 1);
        assert_eq!(timers.timers[0].timer.label, "eggs");
        assert_eq!(timers.timers[0].timer.set_on, two.id);
        assert_eq!(fired.load(Ordering::SeqCst), 1);

        // The people list holds this device's person, with no photo yet.
        let people: DevicePeople = one.ui.ask("device_copy.people_read", json!({})).await;
        assert_eq!(people.people.len(), 1);
        assert_eq!(people.people[0].person_id, one.person);
        assert!(!people.people[0].has_photo);

        server.shutdown().await;
    }
}
