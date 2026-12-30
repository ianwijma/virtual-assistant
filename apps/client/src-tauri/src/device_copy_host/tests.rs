//! Two devices of the real server in this process, each with its own relay core
//! and device store: what one saves the other reads after sync. The tests that
//! need neither the server nor the app are in `crates/device-copy`.

use std::ops::Deref;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use heem_bridge::relay::DeviceCopyHost;
use heem_core::notifications::schedule::FixedOffsetCalendar;
use heem_core::ports::storage::{OutboxStore, ReadPositionStore};
use heem_core::settings::{self, SETTING_CHANGED, SettingChanged};
use heem_core::sync::SyncClient;
use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
use heem_protocol::admin::SettingOwner;
use heem_protocol::device_copy::{
    DeviceLayout, DeviceLists, DeviceListsRead, DevicePeople, DeviceRefusedChangeDismiss,
    DeviceRefusedChangeUseMine, DeviceSettingSaveOutcome, DeviceSettings, DeviceSettingsSaved,
    DeviceSyncState, DeviceSyncStateRead, DeviceTimers,
};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Timestamp, Version};
use heem_protocol::session::Welcome;
use heem_protocol::setup::SetupSaved;
use heem_protocol::signin::Granted;
use heem_protocol::sync::{Change, Events, LogEvent, NOT_ALLOWED, PushResult, RefusedChange};
use heem_protocol::timers::{TIMER_SET, TimerKind, TimerSet};
use heem_protocol::{Message, MessageId};
use heem_server::{ServerConfig, start};
use serde_json::json;

use super::*;
use crate::device_copy::DeviceCopy;
use crate::discovery::joined::{SmtpSink, Ui};
use crate::lock;
use crate::timers::{DesktopTimers, RingSink, Ringing};

mod feedback_waits;
mod list_moves;
mod pair_again;
mod refused_changes;

struct Silent;

impl RingSink for Silent {
    fn ring(&self, _ringing: Ringing) {}
}

fn now() -> Timestamp {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    Timestamp(i64::try_from(elapsed.as_millis()).unwrap())
}

/// The copy of a device that never connects, with a sync client on its store
/// that stands for the relay's.
struct OfflineCopy {
    copy: DeviceCopy,
    sync: SyncClient,
}

impl Deref for OfflineCopy {
    type Target = DeviceCopy;

    fn deref(&self) -> &DeviceCopy {
        &self.copy
    }
}

impl OfflineCopy {
    fn new(store: Arc<DeviceStore>) -> Self {
        Self {
            sync: SyncClient::new(store.sync_stores()),
            copy: DeviceCopy::new(store, Arc::new(AppHost::new(Arc::new(|| None)))),
        }
    }

    async fn sync_state(&self) -> DeviceSyncState {
        let read = Envelope::new(MessageId(1), &DeviceSyncStateRead {}).unwrap();
        let reply = self.copy.answer(&read).await.unwrap();
        serde_json::from_value(reply.body).unwrap()
    }
}

/// A device that keeps a sign-in as "p1" and never connects.
fn offline_copy() -> (Arc<OfflineCopy>, Arc<DeviceStore>, tempfile::TempDir) {
    use heem_core::ports::storage::{KeptSignIn, SignInStore};

    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
    store.keep_person_with_sign_in(Some(&PersonId("p1".into())));
    futures::executor::block_on(SignInStore::keep(
        &*store,
        KeptSignIn {
            address: "wss://home.local:8443/connection".into(),
            server_key_fingerprint: Some("ab12".into()),
            credential: heem_protocol::ids::Credential("credential".into()),
        },
    ))
    .unwrap();
    (Arc::new(OfflineCopy::new(store.clone())), store, dir)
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
    let saved: DeviceSettingsSaved = one
        .ui
        .ask(
            "device_copy.settings_save",
            json!({ "changes": [{
                "owner": { "type": "household" },
                "setting_key": "speech_language",
                "value": "en",
            }] }),
        )
        .await;
    let outcome = saved.results[0].outcome.clone();
    let DeviceSettingSaveOutcome::Applied { version } = outcome else {
        panic!("not applied: {outcome:?}");
    };

    // Device 2 reads it, with that version, after sync.
    let settings: DeviceSettings = until(
        &mut two,
        "device_copy.settings_read",
        |s: &DeviceSettings| !s.settings.is_empty(),
    )
    .await;
    assert_eq!(settings.settings[0].setting_key, "speech_language");
    assert_eq!(settings.settings[0].value, json!("en"));
    assert_eq!(settings.settings[0].version, version);

    // A save based on an older version is refused with the current value.
    let stale: DeviceSettingsSaved = two
        .ui
        .ask(
            "device_copy.settings_save",
            json!({ "changes": [{
                "owner": { "type": "household" },
                "setting_key": "speech_language",
                "value": "nl",
                "based_on_version": 0,
            }] }),
        )
        .await;
    match stale.results[0].outcome.clone() {
        DeviceSettingSaveOutcome::Stale {
            current_value,
            current_version,
        } => {
            assert_eq!(current_value, json!("en"));
            assert_eq!(current_version, version);
        }
        other => panic!("not stale: {other:?}"),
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
        due_date: None,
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
            creates_record: false,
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

/// Proof: the timers and the bundled layout are answered from the device's
/// copy, with the server gone; a newer layout the server publishes is kept
/// when the device reconnects, and the page is told.
#[tokio::test(flavor = "multi_thread")]
async fn layouts_are_answered_offline_and_a_newer_one_is_kept_on_reconnect() {
    use heem_server::layouts::ScreenLayout;

    let data = tempfile::tempdir().unwrap();
    let mut config = ServerConfig::new(data.path());
    config.https_port = 0;
    config.http_port = 0;
    config.announce_on_mdns = false;
    let server = start(config).await.expect("the server starts");
    let (https_port, http_port) = (server.https_addr.port(), server.http_addr.port());
    let sink = SmtpSink::start().await;
    let address = format!("127.0.0.1:{https_port}");
    let key = server.server_key_fingerprint.clone();

    // Device 1 sets the mail account up and pairs; device 2 pairs too.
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
    let two = pair(&address, &key, &sink).await;

    // The page of device 1 is told when a newer layout is kept.
    let told = Arc::new(Mutex::new(Vec::new()));
    one.copy.layouts_notice().set({
        let told = told.clone();
        move |screen| lock(&told).push(screen)
    });

    // Device 2 sets a timer; device 1 syncs it.
    let timer_id = "0f5e3a52-1c7d-4a3e-9d0e-1f6a9a7b8c02";
    let set = TimerSet {
        timer_id: heem_protocol::ids::TimerId(timer_id.into()),
        kind: TimerKind::Timer,
        label: "eggs".into(),
        set_by: Some(two.person.clone()),
        set_on: two.id.clone(),
        ring_on: None,
        duration_ms: Some(3_600_000),
        minute_of_day: None,
        due_date: None,
        repeat_days: Vec::new(),
        started_at: Some(now()),
        next_due_at: None,
    };
    SyncClient::new(two.store.sync_stores())
        .change(Change {
            change: ChangeId("set-eggs-layouts".into()),
            log: LogId::Household,
            record_key: Some(format!("timer:{timer_id}")),
            based_on: None,
            creates_record: false,
            kind: TIMER_SET.into(),
            data: serde_json::to_value(&set).unwrap(),
        })
        .await
        .unwrap();
    let runner = DesktopTimers::new(one.store.clone(), Arc::new(Silent));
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
    assert_eq!(timers.timers[0].timer.label, "eggs");
    let layout: DeviceLayout = one
        .ui
        .ask("device_copy.layout_read", json!({ "screen": "timers" }))
        .await;
    assert_eq!(layout.layout_version, 3);

    // The server stops: both reads still answer from the device.
    server.shutdown().await;
    let timers: DeviceTimers = one.ui.ask("device_copy.timers_read", json!({})).await;
    assert_eq!(timers.timers.len(), 1);
    let layout: DeviceLayout = one
        .ui
        .ask("device_copy.layout_read", json!({ "screen": "timers" }))
        .await;
    assert_eq!(layout.layout_version, 3);

    // The server comes back on the same data with a newer layout. The
    // device reconnects, tells what it holds and keeps the newer one.
    let mut config = ServerConfig::new(data.path());
    config.https_port = https_port;
    config.http_port = http_port;
    config.announce_on_mdns = false;
    let server = start(config).await.expect("the server starts again");
    // The shared fixture, in the bundled file format: the screens tests
    // draw the same file.
    let file: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../packages/screens/layouts/fixtures/timers-v3.json"
    ))
    .expect("the fixture is JSON");
    let fixture = ScreenLayout {
        screen: file["screen"].as_str().unwrap().to_owned(),
        layout_version: file["layout_version"].as_u64().unwrap() as u32,
        min_a2ui_catalog: file["min_a2ui_catalog"].as_u64().unwrap() as u32,
        a2ui_layout: file["a2ui_layout"].clone(),
    };
    assert_eq!(fixture.layout_version, 4);
    let layout_two = fixture.a2ui_layout.clone();
    let published = server.state.layouts.publish(fixture).unwrap();
    assert!(published);
    // The old server's open socket is not closed by its shutdown, so the
    // page connects again, as the app does at its start.
    one.ui.connect(&address, Some(&key)).await;
    // The notice is what the app turns into `device_copy.layouts_changed`.
    for _ in 0..200 {
        if !lock(&told).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(*lock(&told), ["timers".to_owned()]);
    let layout: DeviceLayout = one
        .ui
        .ask("device_copy.layout_read", json!({ "screen": "timers" }))
        .await;
    assert_eq!(layout.layout_version, 4);
    assert_eq!(layout.a2ui_layout, layout_two);

    // The client restarts on the same device store file, with the server
    // down: the kept layout is still version 4, and it is what is held.
    server.shutdown().await;
    let Device {
        ui,
        store,
        copy,
        _dir: dir,
        ..
    } = one;
    drop((ui, store, copy));
    let (core, store, _copy) =
        crate::relay_core_with_copy(dir.path(), crate::VoiceTaps::default()).unwrap();
    let mut ui = Ui::over(Arc::new(core));
    let layout: DeviceLayout = ui
        .ask("device_copy.layout_read", json!({ "screen": "timers" }))
        .await;
    assert_eq!(layout.layout_version, 4);
    assert_eq!(layout.a2ui_layout, layout_two);
    let held = heem_core::layouts::Layouts::new(store).held_message();
    let timers_held = held.layouts.iter().find(|held| held.screen == "timers");
    assert_eq!(timers_held.map(|held| held.layout_version), Some(4));
}

/// The app's core with its gate for another person; a restart is the test's.
fn app_core(
    dir: &std::path::Path,
) -> (
    heem_bridge::relay::RelayCore,
    Arc<DeviceStore>,
    Arc<DeviceCopy>,
) {
    let (core, store, copy) =
        crate::relay_core_with_copy(dir, crate::VoiceTaps::default()).unwrap();
    let gate = crate::reset::another_person::grant_gate(
        dir.to_owned(),
        store.clone(),
        crate::reset::ServerRemoval::default(),
        || {},
        || {},
    );
    (core.with_grant_gate(gate), store, copy)
}

/// A server with the mail account set up and one signed-in device of this form.
async fn one_device(
    form: &str,
) -> (
    heem_server::RunningServer,
    tempfile::TempDir,
    SmtpSink,
    Device,
) {
    let data = tempfile::tempdir().unwrap();
    let mut config = ServerConfig::new(data.path());
    config.https_port = 0;
    config.http_port = 0;
    config.announce_on_mdns = false;
    let server = start(config).await.expect("the server starts");
    let sink = SmtpSink::start().await;
    let address = format!("127.0.0.1:{}", server.https_addr.port());
    let key = server.server_key_fingerprint.clone();
    // The home is set up from elsewhere: the app sends nothing but the
    // messages of a pairing before its sign-in.
    let admin_dir = tempfile::tempdir().unwrap();
    let (admin_core, _) = crate::relay_core(admin_dir.path()).unwrap();
    let mut admin = Ui::over(Arc::new(admin_core));
    admin.connect(&address, Some(&key)).await;
    let dir = tempfile::tempdir().unwrap();
    let (core, store, copy) = app_core(dir.path());
    let mut ui = Ui::over(Arc::new(core));
    ui.connect(&address, Some(&key)).await;
    let _: SetupSaved = admin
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
                "kind": "personal", "form": form, "name": "Device",
                "capabilities": { "screen": true, "text_input": true },
            }),
        )
        .await;
    store
        .keep_signed_in_device(&granted.device, now().0)
        .unwrap();
    let device = Device {
        ui,
        store,
        copy,
        id: granted.device,
        person: granted.person.expect("a personal device has a person"),
        _dir: dir,
    };
    (server, data, sink, device)
}

/// The phone's alarms may ring from that notice on, and only a removal ends
/// them: at a first pairing nothing is ended.
#[tokio::test(flavor = "multi_thread")]
async fn a_first_pairing_is_told_once_its_device_is_kept() {
    let (server, _data, sink, _one) = one_device("desktop").await;
    let dir = tempfile::tempdir().unwrap();
    let (core, store, copy) = app_core(dir.path());
    let told = Arc::new(Mutex::new(Vec::new()));
    copy.signed_in_notice().set({
        let (told, store) = (told.clone(), store.clone());
        move |()| {
            let device = store
                .signed_in_generation()
                .unwrap()
                .map(|kept| kept.device);
            lock(&told).push(device);
        }
    });
    copy.removal_ahead_notice()
        .set(|()| panic!("a first pairing ends no sign-in"));
    let mut ui = Ui::over(Arc::new(core));
    let address = format!("127.0.0.1:{}", server.https_addr.port());
    ui.connect(&address, Some(&server.server_key_fingerprint))
        .await;
    ui.sign_in(&sink).await;
    let granted: Granted = ui
        .ask(
            "signin.register",
            json!({
                "kind": "personal", "form": "phone", "name": "Phone",
                "capabilities": { "screen": true },
            }),
        )
        .await;
    for _ in 0..100 {
        if !lock(&told).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(*lock(&told), [Some(granted.device)]);
    server.shutdown().await;
}

/// Proof: a list with lines that the server holds is folded into the
/// device's list tables, answered by `device_copy.lists_read`, and still
/// answered with the server gone and after a restart of the client.
#[tokio::test(flavor = "multi_thread")]
async fn lists_are_folded_from_sync_and_answered_offline() {
    use heem_core::ports::lists::Lists;
    use heem_protocol::ids::ListId;

    let (server, _data, _sink, mut one) = one_device("desktop").await;
    let fired = Arc::new(AtomicUsize::new(0));
    one.copy.lists_notice().set({
        let fired = fired.clone();
        move |()| {
            fired.fetch_add(1, Ordering::SeqCst);
        }
    });
    let actor = server
        .state
        .identity
        .actor(&one.id, Some(&one.person))
        .unwrap();
    let list = ListId("list-shopping".into());
    for text in ["eggs", "milk"] {
        server
            .state
            .lists
            .add_item(&actor, &list, text)
            .await
            .unwrap();
    }

    let mut lists = DeviceLists {
        lists: vec![],
        ended_shares: vec![],
    };
    for _ in 0..100 {
        // The notice first: a read takes saved events in too, and tells nobody.
        if fired.load(Ordering::SeqCst) > 0 {
            lists = one.ui.ask("device_copy.lists_read", json!({})).await;
        }
        if lists.lists.iter().any(|list| list.lines.len() == 2) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let texts = |lists: &DeviceLists| -> Vec<String> {
        lists.lists[0]
            .lines
            .iter()
            .map(|line| line.item_text.clone())
            .collect()
    };
    assert_eq!(lists.lists.len(), 1);
    assert_eq!(lists.lists[0].list_name, "Shopping");
    assert_eq!(lists.lists[0].list_kind, "checklist");
    assert_eq!(texts(&lists), ["eggs", "milk"]);
    assert!(fired.load(Ordering::SeqCst) >= 1, "the page is told");

    // The server stops: the read still answers from the device's tables.
    server.shutdown().await;
    let offline: DeviceLists = one.ui.ask("device_copy.lists_read", json!({})).await;
    assert_eq!(offline, lists);

    // The client restarts on the same store, server down: same answer.
    let Device {
        ui,
        store,
        copy,
        _dir: dir,
        ..
    } = one;
    drop((ui, store, copy));
    let (core, _store, _copy) =
        crate::relay_core_with_copy(dir.path(), crate::VoiceTaps::default()).unwrap();
    let mut ui = Ui::over(Arc::new(core));
    let restarted: DeviceLists = ui.ask("device_copy.lists_read", json!({})).await;
    assert_eq!(restarted, lists);
}

/// Proof: the ring notification of a timer carries its timer, and
/// `notifications.acted` from the page stops it (acknowledge) or snoozes it
/// on the real server.
#[tokio::test(flavor = "multi_thread")]
async fn stop_and_snooze_of_a_ringing_timer_reach_the_server() {
    use heem_core::timers::{NewTimer, TimerKind as CoreKind, TimerState, Timers};
    use heem_protocol::notifications::{
        NotificationChanged, NotificationDelivered, NotificationId, Section,
    };

    let (server, _data, _sink, mut one) = one_device("phone").await;
    let actor = server
        .state
        .identity
        .actor(&one.id, Some(&one.person))
        .unwrap();
    // Set on a device that is away, so the server rings the person's phone.
    // Its own timers a phone rings itself.
    let actor = heem_core::ports::permission::Actor {
        device: DeviceId("away".to_owned()),
        ..actor
    };
    let set = |label: &str| {
        server.state.timers.set(
            &actor,
            NewTimer {
                kind: CoreKind::Timer,
                label: label.to_owned(),
                duration_ms: Some(1000),
                minute_of_day: None,
                due_date: None,
                repeat_days: Vec::new(),
                ring_on: None,
            },
        )
    };

    // Waits for the ring of a timer: the notification that needs attention.
    async fn ring_of(ui: &mut Ui) -> (NotificationId, heem_protocol::notifications::TimerRingRef) {
        loop {
            let (delivered, _) = ui.expect::<NotificationDelivered>().await;
            let notification = delivered.notification;
            if notification.section == Section::NeedsAttention
                && let Some(ring) = notification.timer_ring
            {
                return (notification.notification_id, ring);
            }
        }
    }

    // Acknowledge stops the timer.
    let first = set("tea").await.unwrap();
    let (ring_id, ring) = ring_of(&mut one.ui).await;
    assert_eq!(ring.timer_id.0, first.id.0);
    one.ui
        .send(
            "notifications.acted",
            json!({ "notification_id": ring_id, "action": { "type": "acknowledge" } }),
        )
        .await;
    let mut state = TimerState::Ringing;
    for _ in 0..100 {
        state = server
            .state
            .timers
            .household_timers()
            .into_iter()
            .find(|timer| timer.id.0 == first.id.0)
            .map_or(TimerState::Done, |timer| timer.state);
        if state != TimerState::Ringing {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(state, TimerState::Done);

    // Snooze is recorded on the ring notification.
    let second = set("bread").await.unwrap();
    let (ring_id, ring) = ring_of(&mut one.ui).await;
    assert_eq!(ring.timer_id.0, second.id.0);
    let until = Timestamp(now().0 + 600_000);
    one.ui
        .send(
            "notifications.acted",
            json!({
                "notification_id": ring_id,
                "action": { "type": "snooze", "until": until.0 },
            }),
        )
        .await;
    loop {
        let (changed, _) = one.ui.expect::<NotificationChanged>().await;
        if changed.notification.notification_id == ring_id
            && changed.notification.snoozed_until.is_some()
        {
            assert_eq!(changed.notification.snoozed_until, Some(until));
            break;
        }
    }
    server.shutdown().await;
}

/// The server again, on the data and the ports it had.
async fn restarted(
    data: &std::path::Path,
    https_port: u16,
    http_port: u16,
) -> heem_server::RunningServer {
    let mut config = ServerConfig::new(data);
    config.https_port = https_port;
    config.http_port = http_port;
    config.announce_on_mdns = false;
    start(config).await.expect("the server starts again")
}

/// Proof (cut off: the server is down while the page writes): a list, an
/// item and its tick are in the device's copy at once and wait in the
/// outbox. After the device reconnects, twice, the server holds the list
/// with one ticked item, and so does the device's copy.
#[tokio::test(flavor = "multi_thread")]
async fn a_list_written_while_cut_off_reaches_the_server_once() {
    use heem_core::ports::lists::Lists;
    use heem_protocol::device_copy::DeviceListSaved;

    let (server, data, _sink, mut one) = one_device("desktop").await;
    let (https_port, http_port) = (server.https_addr.port(), server.http_addr.port());
    let address = format!("127.0.0.1:{https_port}");
    let key = server.server_key_fingerprint.clone();
    // The copy has a time once home has sent everything.
    until::<DeviceSyncState>(&mut one, "device_copy.sync_state_read", |state| {
        state.copy_up_to_date_at.is_some()
    })
    .await;
    server.shutdown().await;

    let created: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_create",
            json!({ "list_name": "Groceries", "list_kind": "checklist", "private": false }),
        )
        .await;
    assert!(created.saved);
    let added: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_item_add",
            json!({ "list_id": created.list_id, "item_text": "milk" }),
        )
        .await;
    assert!(added.saved);
    let item_id = added.item_id.clone().expect("the new item has an id");
    let ticked: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_item_change",
            json!({ "list_id": created.list_id, "item_id": item_id, "ticked": true }),
        )
        .await;
    assert!(ticked.saved);
    // Ticked and unticked again, still cut off: the second edit stands on the first.
    let unticked: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_item_change",
            json!({ "list_id": created.list_id, "item_id": item_id, "ticked": false }),
        )
        .await;
    assert!(unticked.saved);

    // The copy shows it at once.
    let lists: DeviceLists = one.ui.ask("device_copy.lists_read", json!({})).await;
    // (The server's own default list may be there too, from before the cut.)
    let ours: Vec<_> = lists
        .lists
        .iter()
        .filter(|list| list.list_id == created.list_id)
        .collect();
    assert_eq!(ours.len(), 1, "{lists:?}");
    assert_eq!(ours[0].list_name, "Groceries");
    assert_eq!(ours[0].lines.len(), 1);
    assert!(!ours[0].lines[0].ticked);
    // Cut off: the four changes wait in the outbox.
    assert_eq!(OutboxStore::waiting(&*one.store).await.unwrap().len(), 4);
    // The page is told the same, with the time the connection was lost.
    let cut_off: DeviceSyncState = one.ui.ask("device_copy.sync_state_read", json!({})).await;
    assert!(cut_off.copy_up_to_date_at.is_some());
    let list_key = format!("list:{}", created.list_id.0);
    let item_key = format!("{list_key}/item:{item_id}");
    let waiting_keys: Vec<_> = cut_off
        .waiting_changes
        .iter()
        .filter_map(|change| change.record_key.as_ref())
        .collect();
    assert_eq!(waiting_keys, [&list_key, &item_key, &item_key, &item_key]);

    // Two reconnects: the server holds one item, not ticked, and the copy too.
    for _ in 0..2 {
        let server = restarted(data.path(), https_port, http_port).await;
        one.ui.connect(&address, Some(&key)).await;
        let actor = server
            .state
            .identity
            .actor(&one.id, Some(&one.person))
            .unwrap();
        for _ in 0..100 {
            // The outbox is empty once the server settled every change.
            if OutboxStore::waiting(&*one.store).await.unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        // Home is back and all is sent: nothing waits for the page either.
        let sent: DeviceSyncState = one.ui.ask("device_copy.sync_state_read", json!({})).await;
        assert!(sent.waiting_changes.is_empty());
        let items = server
            .state
            .lists
            .items(&actor, &created.list_id)
            .await
            .unwrap_or_default();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "milk");
        assert!(!items[0].done);
        // The server's events are folded in: its own default list shows, and the
        // list written here is folded back from the server's events too. The two
        // arrive in separate folds, so wait for both.
        let lists: DeviceLists =
            until(&mut one, "device_copy.lists_read", |lists: &DeviceLists| {
                lists
                    .lists
                    .iter()
                    .any(|list| list.list_id.0 == "list-shopping")
                    && lists.lists.iter().any(|list| {
                        list.list_id == created.list_id
                            && list.lines.len() == 1
                            && !list.lines[0].ticked
                    })
            })
            .await;
        // Ours is held once.
        let ours: Vec<_> = lists
            .lists
            .iter()
            .filter(|list| list.list_id == created.list_id)
            .collect();
        assert_eq!(ours.len(), 1, "{lists:?}");
        assert_eq!(ours[0].lines.len(), 1);
        assert!(!ours[0].lines[0].ticked);
        server.shutdown().await;
    }
}

/// Proof (cut off): a list made private and then ticked while the server is
/// down. The tick goes to the person's own log but names the version the item
/// had in the household log; after the reconnect the server accepts it.
#[tokio::test(flavor = "multi_thread")]
async fn a_tick_after_make_private_written_while_cut_off_is_accepted_by_the_server() {
    use heem_core::ports::lists::Lists;
    use heem_protocol::device_copy::DeviceListSaved;

    let (server, data, _sink, mut one) = one_device("desktop").await;
    let (https_port, http_port) = (server.https_addr.port(), server.http_addr.port());
    let address = format!("127.0.0.1:{https_port}");
    let key = server.server_key_fingerprint.clone();

    // Online: a household list with one item the device has seen at a version.
    let created: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_create",
            json!({ "list_name": "Gifts", "list_kind": "checklist", "private": false }),
        )
        .await;
    assert!(created.saved);
    let added: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_item_add",
            json!({ "list_id": created.list_id, "item_text": "book" }),
        )
        .await;
    assert!(added.saved);
    let item_id = added.item_id.clone().expect("the new item has an id");
    for _ in 0..100 {
        let items = one.store.stored_list_items(&created.list_id).unwrap();
        if items
            .iter()
            .any(|item| item.item_id == item_id && item.item_version != Version(0))
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        one.store
            .stored_list_items(&created.list_id)
            .unwrap()
            .iter()
            .any(|item| item.item_version != Version(0)),
        "the device saw the item's version"
    );
    server.shutdown().await;

    // Cut off: make it private, then tick the item.
    let private: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_make_private",
            json!({ "list_id": created.list_id }),
        )
        .await;
    assert!(private.saved);
    let ticked: DeviceListSaved = one
        .ui
        .ask(
            "device_copy.list_item_change",
            json!({ "list_id": created.list_id, "item_id": item_id, "ticked": true }),
        )
        .await;
    assert!(ticked.saved);

    let server = restarted(data.path(), https_port, http_port).await;
    one.ui.connect(&address, Some(&key)).await;
    let actor = server
        .state
        .identity
        .actor(&one.id, Some(&one.person))
        .unwrap();
    let mut done = false;
    for _ in 0..100 {
        let items = server
            .state
            .lists
            .items(&actor, &created.list_id)
            .await
            .unwrap_or_default();
        done = items.len() == 1 && items[0].done;
        if done && OutboxStore::waiting(&*one.store).await.unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(done, "the tick reached the server");
    server.shutdown().await;
}

/// Proof: a timer rings on the device from its own copy; a snooze of it
/// (no time from the page) stops the ring, and it rings again once, ten
/// minutes later by the clock the runner is given; a stop of it reaches the
/// real server, which holds the timer as done.
#[tokio::test(flavor = "multi_thread")]
async fn a_snoozed_timer_rings_again_once_and_its_stop_reaches_the_server() {
    use heem_core::timers::SNOOZE_MS;
    use heem_protocol::device_copy::DeviceTimerSaved;

    struct Rings(Arc<Mutex<Vec<Ringing>>>);

    impl RingSink for Rings {
        fn ring(&self, ringing: Ringing) {
            lock(&self.0).push(ringing);
        }
    }

    let (server, _data, _sink, mut one) = one_device("desktop").await;
    let rung = Arc::new(Mutex::new(Vec::new()));
    let runner = DesktopTimers::new(one.store.clone(), Arc::new(Rings(rung.clone())));
    let cal = FixedOffsetCalendar { offset_minutes: 0 };
    let set: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_set",
            json!({
                "timer_kind": "timer", "label": "tea",
                "duration_ms": 60_000, "repeat_days": [],
            }),
        )
        .await;
    assert!(set.saved);

    // The timer is due after a minute: it rings on this device, once.
    let later = |ms: i64| Timestamp(now().0 + ms);
    runner.step(later(120_000), &cal).await.unwrap();
    assert_eq!(lock(&rung).len(), 1);
    let due_at = lock(&rung)[0].due_at;

    // A snooze: nothing rings until ten minutes have passed, then once.
    let snoozed: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_snooze",
            json!({ "timer_id": set.timer_id, "due_at": due_at }),
        )
        .await;
    assert!(snoozed.saved);
    // The page reads it as snoozed, not ringing.
    let read: DeviceTimers = one.ui.ask("device_copy.timers_read", json!({})).await;
    assert_ne!(
        read.timers[0].state,
        heem_protocol::timers::TimerState::Ringing
    );
    assert_eq!(read.timers[0].rang_due_at, None);
    assert!(read.timers[0].snoozed_until.is_some());
    runner.step(later(121_000), &cal).await.unwrap();
    assert_eq!(lock(&rung).len(), 1);
    runner.step(later(SNOOZE_MS + 5_000), &cal).await.unwrap();
    runner.step(later(SNOOZE_MS + 6_000), &cal).await.unwrap();
    assert_eq!(lock(&rung).len(), 2);
    assert_eq!(lock(&rung)[1].due_at, due_at);
    // It rings again with the same occurrence.
    let read: DeviceTimers = one.ui.ask("device_copy.timers_read", json!({})).await;
    assert_eq!(
        read.timers[0].state,
        heem_protocol::timers::TimerState::Ringing
    );
    assert_eq!(read.timers[0].rang_due_at, Some(Timestamp(due_at)));
    assert_eq!(read.timers[0].snoozed_until, None);

    // The stop reaches the server.
    let stopped: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_stop",
            json!({ "timer_id": set.timer_id, "due_at": due_at }),
        )
        .await;
    assert!(stopped.saved);
    let mut state = heem_core::timers::TimerState::Running;
    for _ in 0..100 {
        state = server
            .state
            .timers
            .household_timers()
            .into_iter()
            .find(|timer| timer.id.0 == set.timer_id.0)
            .map_or(heem_core::timers::TimerState::Running, |timer| timer.state);
        if state == heem_core::timers::TimerState::Done {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(state, heem_core::timers::TimerState::Done);
    server.shutdown().await;
}

/// Proof: a one-shot timer that desktop A rang and nobody stopped is read as
/// ringing, with its due time, by desktop B, which does not ring it aloud. B's
/// stop ends it for both.
#[tokio::test(flavor = "multi_thread")]
async fn a_one_shot_rung_on_another_desktop_is_read_ringing_and_its_stop_ends_it() {
    use heem_protocol::device_copy::DeviceTimerSaved;
    use heem_protocol::timers::TimerState as PageState;

    let (server, _data, sink, mut one) = one_device("desktop").await;
    let address = format!("127.0.0.1:{}", server.https_addr.port());
    let key = server.server_key_fingerprint.clone();
    let mut two = pair(&address, &key, &sink).await;
    let cal = FixedOffsetCalendar { offset_minutes: 0 };
    let runner_one = DesktopTimers::new(one.store.clone(), Arc::new(Silent));
    let runner_two = DesktopTimers::new(two.store.clone(), Arc::new(Silent));

    let set: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_set",
            json!({
                "timer_kind": "timer", "label": "tea",
                "duration_ms": 60_000, "repeat_days": [],
            }),
        )
        .await;
    assert!(set.saved);

    // Desktop A rings it, a minute later by the clock it is given.
    runner_one
        .step(Timestamp(now().0 + 120_000), &cal)
        .await
        .unwrap();
    let read: DeviceTimers = one.ui.ask("device_copy.timers_read", json!({})).await;
    assert_eq!(read.timers[0].state, PageState::Ringing);
    let due_at = read.timers[0].rang_due_at.expect("A rang it");

    // Desktop B takes the ring in from the server, with its own clock: it
    // does not ring, and reads the occurrence as ringing.
    let mut seen = None;
    for _ in 0..100 {
        runner_two.step(now(), &cal).await.unwrap();
        let read: DeviceTimers = two.ui.ask("device_copy.timers_read", json!({})).await;
        if read.timers.first().map(|timer| timer.state) == Some(PageState::Ringing) {
            seen = read.timers[0].rang_due_at;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(seen, Some(due_at));

    // B stops it.
    let stopped: DeviceTimerSaved = two
        .ui
        .ask(
            "device_copy.timer_stop",
            json!({ "timer_id": set.timer_id, "due_at": due_at }),
        )
        .await;
    assert!(stopped.saved);
    let read: DeviceTimers = two.ui.ask("device_copy.timers_read", json!({})).await;
    assert_ne!(read.timers[0].state, PageState::Ringing);
    assert_eq!(read.timers[0].rang_due_at, None);

    // A leaves ringing too, once the stop reaches it.
    let mut left = false;
    for _ in 0..100 {
        runner_one.step(now(), &cal).await.unwrap();
        let read: DeviceTimers = one.ui.ask("device_copy.timers_read", json!({})).await;
        if read.timers[0].state != PageState::Ringing {
            assert_eq!(read.timers[0].rang_due_at, None);
            left = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(left, "the stop reached desktop A");
    server.shutdown().await;
}

/// Proof (cut off): a pause and then an extend of a timer, written while the
/// server is down, are in the device's copy at once. After the reconnect a
/// second client sees the timer paused with the extra minute, once.
#[tokio::test(flavor = "multi_thread")]
async fn a_pause_and_an_extend_written_while_cut_off_reach_another_client_once() {
    use heem_protocol::device_copy::DeviceTimerSaved;
    use heem_protocol::timers::TimerState as WireState;

    let (server, data, sink, mut one) = one_device("desktop").await;
    let (https_port, http_port) = (server.https_addr.port(), server.http_addr.port());
    let address = format!("127.0.0.1:{https_port}");
    let key = server.server_key_fingerprint.clone();
    let mut two = pair(&address, &key, &sink).await;
    let set: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_set",
            json!({
                "timer_kind": "timer", "label": "stew",
                "duration_ms": 3_600_000, "repeat_days": [],
            }),
        )
        .await;
    assert!(set.saved);
    for _ in 0..100 {
        if !server.state.timers.household_timers().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(server.state.timers.household_timers().len(), 1);
    server.shutdown().await;

    let paused: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_pause",
            json!({ "timer_id": set.timer_id }),
        )
        .await;
    assert!(paused.saved);
    let after_pause: DeviceTimers = one.ui.ask("device_copy.timers_read", json!({})).await;
    assert_eq!(after_pause.timers[0].state, WireState::Paused);
    let left = after_pause.timers[0]
        .remaining_ms
        .expect("a paused timer has time left");
    let extended: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_extend",
            json!({ "timer_id": set.timer_id, "added_ms": 60_000 }),
        )
        .await;
    assert!(extended.saved);
    let after_extend: DeviceTimers = one.ui.ask("device_copy.timers_read", json!({})).await;
    assert_eq!(after_extend.timers[0].state, WireState::Paused);
    assert_eq!(after_extend.timers[0].remaining_ms, Some(left + 60_000));
    // Cut off: both edits wait in the outbox, one after the other.
    let waiting = OutboxStore::waiting(&*one.store).await.unwrap();
    let kinds: Vec<&str> = waiting.iter().map(|change| change.kind.as_str()).collect();
    assert!(
        kinds.ends_with(&["timer.paused", "timer.extended"]),
        "{kinds:?}"
    );

    // Back on: the second client folds the server's events into its copy.
    let server = restarted(data.path(), https_port, http_port).await;
    one.ui.connect(&address, Some(&key)).await;
    two.ui.connect(&address, Some(&key)).await;
    let runner = DesktopTimers::new(two.store.clone(), Arc::new(Silent));
    let cal = FixedOffsetCalendar { offset_minutes: 0 };
    let mut seen: DeviceTimers = DeviceTimers { timers: vec![] };
    for _ in 0..100 {
        runner.step(now(), &cal).await.unwrap();
        seen = two.ui.ask("device_copy.timers_read", json!({})).await;
        if seen
            .timers
            .first()
            .is_some_and(|timer| timer.remaining_ms == Some(left + 60_000))
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(seen.timers.len(), 1);
    assert_eq!(seen.timers[0].state, WireState::Paused);
    assert_eq!(seen.timers[0].remaining_ms, Some(left + 60_000));
    // Once: the server's echo of the device's own changes adds no second minute.
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    runner.step(now(), &cal).await.unwrap();
    let held = server.state.timers.household_timers();
    assert_eq!(held[0].remaining_ms, Some(left + 60_000));
    let again: DeviceTimers = one.ui.ask("device_copy.timers_read", json!({})).await;
    assert_eq!(again.timers[0].remaining_ms, Some(left + 60_000));
    server.shutdown().await;
}

/// Proof: on one connected desktop, a timer set, paused, extended and an
/// alarm switched off and on again are all accepted by the real server
/// promptly, one after the other, each carrying the device it was made on.
#[tokio::test(flavor = "multi_thread")]
async fn a_chain_of_edits_on_one_connected_desktop_is_accepted_promptly() {
    use heem_protocol::device_copy::DeviceTimerSaved;

    let (server, _data, _sink, mut one) = one_device("desktop").await;
    let held = |id: &str| {
        server
            .state
            .timers
            .household_timers()
            .into_iter()
            .find(|timer| timer.id.0 == id)
    };
    async fn wait(test: &dyn Fn() -> bool) -> bool {
        // Polls the server for up to ten seconds.
        for _ in 0..100 {
            if test() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        false
    }

    // A timer: pause, then one more minute.
    let timer: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_set",
            json!({
                "timer_kind": "timer", "label": "stew",
                "duration_ms": 3_600_000, "repeat_days": [],
            }),
        )
        .await;
    assert!(timer.saved);
    assert!(wait(&|| held(&timer.timer_id.0).is_some()).await);
    let paused: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_pause",
            json!({ "timer_id": timer.timer_id }),
        )
        .await;
    assert!(paused.saved);
    assert!(
        wait(&|| held(&timer.timer_id.0)
            .is_some_and(|t| t.state == heem_core::timers::TimerState::Paused))
        .await,
        "the pause was not accepted"
    );
    let extended: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_extend",
            json!({ "timer_id": timer.timer_id, "added_ms": 60_000 }),
        )
        .await;
    assert!(extended.saved);
    assert!(
        wait(&|| held(&timer.timer_id.0).is_some_and(|t| {
            t.remaining_ms.is_some_and(|left| left > 3_600_000 - 60_000)
                && t.remaining_ms != Some(3_600_000)
        }))
        .await,
        "the extend was not accepted"
    );

    // An alarm: off, then on again.
    let alarm: DeviceTimerSaved = one
        .ui
        .ask(
            "device_copy.timer_set",
            json!({
                "timer_kind": "alarm", "label": "wake",
                "minute_of_day": 600, "due_date": "2100-01-15", "repeat_days": [],
            }),
        )
        .await;
    assert!(alarm.saved);
    assert!(wait(&|| held(&alarm.timer_id.0).is_some()).await);
    for on in [false, true] {
        let switched: DeviceTimerSaved = one
            .ui
            .ask(
                "device_copy.timer_change",
                json!({ "timer_id": alarm.timer_id, "switched_on": on }),
            )
            .await;
        assert!(switched.saved);
        assert!(
            wait(&|| held(&alarm.timer_id.0).is_some_and(|t| t.switched_on == on)).await,
            "the switch to {on} was not accepted"
        );
    }
    // Off and on again, it still rings on the day that was chosen.
    assert_eq!(
        held(&alarm.timer_id.0).unwrap().due_date,
        "2100-01-15".parse().ok()
    );
    // The server has the change before its answer reaches the device, so the
    // outbox is asked for a moment too.
    let mut left_waiting = true;
    for _ in 0..100 {
        left_waiting = OutboxStore::waiting(&*one.store)
            .await
            .unwrap()
            .iter()
            .any(|change| change.kind.starts_with("timer."));
        if !left_waiting {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(!left_waiting, "a timer change is left waiting");
    server.shutdown().await;
}

/// Proof: a timer cancelled while cut off, which another device edited in
/// the meantime, is refused by the server. The cancelling device gets the
/// timer back, with the other device's edit.
#[tokio::test]
async fn a_cancel_the_server_refuses_brings_the_timer_back_with_the_other_edit() {
    use heem_core::timers::device::DeviceTimers as CoreTimers;
    use heem_core::timers::{TimerId, TimerKind as CoreKind, TimerState as CoreState};
    use heem_protocol::timers::{TIMER_PAUSED, TimerPaused};

    let (copy, store, _dir) = offline_copy();
    let device = DeviceId("d1".into());
    store.keep_signed_in_device(&device, 1).unwrap();
    let fired = Arc::new(AtomicUsize::new(0));
    copy.timers_notice().set({
        let fired = fired.clone();
        move || {
            fired.fetch_add(1, Ordering::SeqCst);
        }
    });
    let id = TimerId("t1".into());
    store
        .save_timer(&DeviceTimer {
            timer_id: id.clone(),
            timer_kind: CoreKind::Timer,
            label: "stew".into(),
            set_by_person_id: None,
            set_on_device_id: device.clone(),
            ring_on_device_id: None,
            duration_ms: Some(3_600_000),
            minute_of_day: None,
            due_date: None,
            repeat_days: vec![],
            started_at: Some(Timestamp(0)),
            next_due_at: Some(Timestamp(3_600_000)),
            remaining_ms: None,
            timer_state: CoreState::Running,
            last_rang_due_at: None,
            finished_by_device_ring: false,
            switched_on: true,
            snoozed: None,
            ringing: None,
            version: Version(2),
        })
        .unwrap();

    // Cut off: the device cancels the timer. It is gone from the page.
    let generation = store.signed_in_generation().unwrap().unwrap();
    let before = store.load_timers().unwrap().remove(0);
    let plan = CoreTimers::new(store.clone(), device.clone())
        .plan_local_cancel(&id, ChangeId("cancel-1".into()))
        .unwrap();
    assert!(
        store
            .cancel_locally(&before, &plan.change, &generation)
            .unwrap()
    );
    assert!(store.load_timers().unwrap().is_empty());

    // Another device paused the timer meanwhile: the server's event still
    // folds into the timer the cancel hides.
    let paused = LogEvent {
        seq: Seq(3),
        kind: TIMER_PAUSED.into(),
        record_key: Some("timer:t1".into()),
        by: None,
        at: Timestamp(0),
        data: serde_json::to_value(TimerPaused {
            timer_id: heem_protocol::ids::TimerId("t1".into()),
            remaining_ms: 1_000_000,
            made_on: None,
        })
        .unwrap(),
    };
    let events = Events {
        log: LogId::Household,
        events: vec![paused],
    };
    SyncClient::new(store.sync_stores())
        .on_events(events)
        .await
        .unwrap();
    DesktopTimers::new(store.clone(), Arc::new(Silent))
        .step(now(), &FixedOffsetCalendar { offset_minutes: 0 })
        .await
        .unwrap();
    assert!(store.load_timers().unwrap().is_empty());

    // The server refused the cancel: the timer is back, as the server has it.
    let refusal = RefusedChange {
        change: plan.change.change.clone(),
        current: json!({}),
        version: Version(3),
        reason: None,
    };
    let result = PushResult {
        accepted: vec![],
        refused: vec![refusal],
    };
    // The refused cancel leaves the outbox and the timer comes back in that one
    // step, before the host is told: an app that stops in between loses nothing.
    let refused = SyncClient::new(store.sync_stores())
        .on_push_result(result.clone())
        .await
        .unwrap();
    assert_eq!(refused.len(), 1);
    assert_eq!(store.load_timers().unwrap().len(), 1);
    copy.sync_handled(&Envelope::new(MessageId(2), &result).unwrap(), &refused)
        .await;
    let back = store.load_timers().unwrap();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].timer_state, CoreState::Paused);
    assert_eq!(back[0].remaining_ms, Some(1_000_000));
    assert_eq!(fired.load(Ordering::SeqCst), 1);
}
