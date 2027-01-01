use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::executor::block_on;
use heem_core::fakes::{FakeClock, MemoryEventLog};
use heem_core::ports::storage::{
    KeptSignIn, LastPageStore, OutboxStore, ReadPositionStore, SavedEventStore, SignInStore,
};
use heem_core::sync::{MemoryPositions, SyncClient, SyncSession};
use heem_protocol::feedback::FeedbackKind;
use heem_protocol::ids::{
    ChangeId, Credential, DeviceId, ListId, LogId, PersonId, Seq, Timestamp, Version,
};
use heem_protocol::signin::DeviceForm;
use heem_protocol::sync::{Change, Follow, LogEvent, LogPosition, Push};
use serde_json::json;
use tempfile::TempDir;

use super::chosen_microphones::StoredMicrophone;
use super::lists::{StoredList, StoredListItem};
use super::place::refusing::RefusingPlace;
use super::signed_in_device::SignedInGeneration;
use super::waiting_feedback_reports::WaitingFeedbackReport;
use super::{DeviceStore, MIGRATIONS};

mod set_up_in_browser;

#[test]
fn a_timer_round_trips_with_its_repeat_days() {
    use heem_core::notifications::schedule::Weekday;
    use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
    use heem_core::timers::{TimerId, TimerKind, TimerState};

    let (_dir, path) = store_file();
    let store = open(&path);
    let mut alarm = DeviceTimer {
        timer_id: TimerId("t1".to_string()),
        timer_kind: TimerKind::Alarm,
        label: "Wake up".to_string(),
        set_by_person_id: Some(person()),
        set_on_device_id: DeviceId("d1".to_string()),
        ring_on_device_id: None,
        duration_ms: None,
        minute_of_day: Some(7 * 60 + 30),
        due_date: "2027-01-15".parse().ok(),
        repeat_days: vec![Weekday::Monday, Weekday::Friday],
        started_at: None,
        next_due_at: Some(Timestamp(1_700_000_000_000)),
        remaining_ms: None,
        timer_state: TimerState::Running,
        last_rang_due_at: None,
        finished_by_device_ring: false,
        switched_on: true,
        snoozed: None,
        ringing: None,
        version: Version(4),
    };
    store.save_timer(&alarm).unwrap();
    assert_eq!(store.load_timers().unwrap(), vec![alarm.clone()]);

    // A snooze is kept with the timer, and goes when it is cleared.
    alarm.snoozed = Some(heem_core::timers::DeviceSnooze {
        due_at: Timestamp(1_700_000_000_000),
        snoozed_until: Timestamp(1_700_000_600_000),
    });
    alarm.finished_by_device_ring = true;
    store.save_timer(&alarm).unwrap();
    assert_eq!(store.load_timers().unwrap(), vec![alarm.clone()]);
    alarm.snoozed = None;
    alarm.finished_by_device_ring = false;
    store.save_timer(&alarm).unwrap();
    assert_eq!(store.load_timers().unwrap(), vec![alarm.clone()]);

    alarm.repeat_days = vec![Weekday::Sunday];
    store.save_timer(&alarm).unwrap();
    assert_eq!(store.load_timers().unwrap(), vec![alarm.clone()]);

    // A paused timer keeps the time left, and has no next due time.
    alarm.timer_state = TimerState::Paused;
    alarm.next_due_at = None;
    alarm.remaining_ms = Some(45_000);
    store.save_timer(&alarm).unwrap();
    assert_eq!(store.load_timers().unwrap(), vec![alarm.clone()]);

    store.remove_timer(&alarm.timer_id).unwrap();
    assert!(store.load_timers().unwrap().is_empty());
}

#[test]
fn forgetting_the_sign_in_removes_saved_timers() {
    use heem_core::notifications::schedule::Weekday;
    use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
    use heem_core::timers::{TimerId, TimerKind, TimerState};

    let (_dir, path) = store_file();
    let store = open(&path);
    let alarm = DeviceTimer {
        timer_id: TimerId("t1".to_string()),
        timer_kind: TimerKind::Alarm,
        label: "Private".to_string(),
        set_by_person_id: Some(person()),
        set_on_device_id: DeviceId("d1".to_string()),
        ring_on_device_id: None,
        duration_ms: None,
        minute_of_day: Some(7 * 60),
        due_date: None,
        repeat_days: vec![Weekday::Monday],
        started_at: None,
        next_due_at: Some(Timestamp(1_700_000_000_000)),
        remaining_ms: None,
        timer_state: TimerState::Running,
        last_rang_due_at: None,
        finished_by_device_ring: false,
        switched_on: true,
        snoozed: None,
        ringing: None,
        version: Version(1),
    };
    store.save_timer(&alarm).unwrap();
    block_on(SignInStore::forget(&*store)).unwrap();
    assert!(store.load_timers().unwrap().is_empty());
}

#[test]
fn forgetting_the_sign_in_removes_saved_lists() {
    let (_dir, path) = store_file();
    let store = open(&path);
    let list = ListId("list-private".to_string());
    store
        .upsert_list(&StoredList {
            list_id: list.clone(),
            owner_person_id: Some(person()),
            created_by_person_id: None,
            list_name: "Private".to_string(),
            list_kind: "checklist".to_string(),
            list_version: Version(1),
        })
        .unwrap();
    store
        .upsert_list_item(
            &list,
            &StoredListItem {
                item_id: "i1".to_string(),
                item_text: "gift".to_string(),
                ticked: false,
                position: 1,
                added_by_person_id: Some(person()),
                added_at: Timestamp(5),
                item_version: Version(1),
            },
        )
        .unwrap();
    block_on(SignInStore::forget(&*store)).unwrap();
    assert!(store.stored_lists().unwrap().is_empty());
    assert!(store.stored_list_items(&list).unwrap().is_empty());
}

#[test]
fn the_device_id_survives_a_restart_and_forget_clears_it() {
    let (_dir, path) = store_file();
    let store = open(&path);
    assert_eq!(store.signed_in_generation().unwrap(), None);
    store
        .keep_signed_in_device(&DeviceId("d1".to_string()), 5)
        .unwrap();
    drop(store);
    let store = open(&path);
    assert_eq!(
        store.signed_in_generation().unwrap(),
        Some(SignedInGeneration {
            device: DeviceId("d1".to_string()),
            signed_in_at_ms: 5
        })
    );
    block_on(SignInStore::forget(&*store)).unwrap();
    assert_eq!(store.signed_in_generation().unwrap(), None);
}

fn notification(
    id: &str,
    arrived_at: i64,
    title: &str,
) -> heem_protocol::notifications::Notification {
    use heem_protocol::notifications::{
        Notification, NotificationId, NotificationKind, NotificationOwner, Section,
    };
    Notification {
        notification_id: NotificationId(id.to_string()),
        owner: NotificationOwner::Household,
        kind: NotificationKind::Notification,
        source_name: "assistant".to_string(),
        title: title.to_string(),
        body: String::new(),
        arrived_at: Timestamp(arrived_at),
        section: Section::NeedsAttention,
        needs_answer: false,
        seen_by: vec![],
        snoozed_until: None,
        answer_text: None,
        forwarded_from: None,
        waiting_for_source: false,
        timer_ring: None,
        has_login_code: false,
        approval_view: None,
        list_ref: None,
        feedback_report_key: None,
        reply_may_have_gone_out: false,
    }
}

#[test]
fn delivered_notifications_are_kept_changed_removed_and_read_by_arrival() {
    use heem_protocol::notifications::NotificationId;

    let (_dir, path) = store_file();
    let store = open(&path);
    // Without a kept sign-in nothing is written.
    assert!(
        !store
            .keep_delivered_notification(&notification("n0", 5, "unsigned"))
            .unwrap()
    );
    assert!(store.delivered_notifications().unwrap().is_empty());
    futures::executor::block_on(SignInStore::keep(
        &*store,
        KeptSignIn {
            address: "wss://a".into(),
            server_key_fingerprint: None,
            credential: heem_protocol::ids::Credential("c".into()),
        },
    ))
    .unwrap();
    store
        .keep_delivered_notification(&notification("n2", 20, "second"))
        .unwrap();
    store
        .keep_delivered_notification(&notification("n1", 10, "first"))
        .unwrap();
    store
        .keep_delivered_notification(&notification("n3", 30, "third"))
        .unwrap();
    store
        .keep_delivered_notification(&notification("n2", 20, "second, changed"))
        .unwrap();
    store
        .remove_delivered_notification(&NotificationId("n3".to_string()))
        .unwrap();
    drop(store);
    // Kept across a restart.
    let store = open(&path);
    let held = store.delivered_notifications().unwrap();
    let titles: Vec<&str> = held.iter().map(|n| n.title.as_str()).collect();
    assert_eq!(titles, ["first", "second, changed"]);
    block_on(SignInStore::forget(&*store)).unwrap();
    assert!(store.delivered_notifications().unwrap().is_empty());
}

#[test]
fn a_closed_card_stays_closed_across_a_restart() {
    let (_dir, path) = store_file();
    let store = open(&path);
    assert!(!store.card_is_closed("voice_enrolment").unwrap());
    store
        .close_card("voice_enrolment", Timestamp(1_000))
        .unwrap();
    drop(store);
    let store = open(&path);
    assert!(store.card_is_closed("voice_enrolment").unwrap());
    assert!(!store.card_is_closed("other_card").unwrap());
}

#[test]
fn a_closed_wake_word_card_stays_closed_across_a_restart() {
    let (_dir, path) = store_file();
    let store = open(&path);
    assert!(store.closed_wake_word_phrases().unwrap().is_empty());
    store
        .close_wake_word_card("Juno", Timestamp(1_000))
        .unwrap();
    store
        .close_wake_word_card("Juno", Timestamp(2_000))
        .unwrap();
    store
        .close_wake_word_card("Aria", Timestamp(3_000))
        .unwrap();
    drop(store);
    let store = open(&path);
    assert_eq!(
        store.closed_wake_word_phrases().unwrap(),
        vec!["Aria".to_string(), "Juno".to_string()]
    );
}

#[test]
fn a_chosen_microphone_is_kept_replaced_and_cleared() {
    let (_dir, path) = store_file();
    let store = open(&path);
    assert_eq!(store.chosen_microphone().unwrap(), None);
    store
        .choose_microphone("alsa:usb-1", "USB Audio Device", Timestamp(1))
        .unwrap();
    store
        .choose_microphone("alsa:usb-2", "USB Audio Device", Timestamp(2))
        .unwrap();
    drop(store);
    let store = open(&path);
    assert_eq!(
        store.chosen_microphone().unwrap(),
        Some(StoredMicrophone {
            microphone_device_id: "alsa:usb-2".to_string(),
            microphone_name: "USB Audio Device".to_string(),
        })
    );
    store.choose_microphone("", "", Timestamp(3)).unwrap();
    assert_eq!(store.chosen_microphone().unwrap(), None);
}

fn change(id: &str) -> Change {
    Change {
        change: ChangeId(id.to_string()),
        log: LogId::Household,
        record_key: None,
        based_on: None,
        creates_record: false,
        kind: "list.item_added".to_string(),
        data: json!({ "id": id }),
    }
}

fn event(seq: u64, kind: &str) -> LogEvent {
    LogEvent {
        seq: Seq(seq),
        kind: kind.to_string(),
        record_key: Some("r1".to_string()),
        by: Some(person()),
        at: Timestamp(1_700_000_000_000),
        data: json!({ "seq": seq }),
    }
}

fn person() -> PersonId {
    PersonId("p1".to_string())
}

fn server() -> Arc<MemoryEventLog> {
    Arc::new(MemoryEventLog::new(Arc::new(FakeClock::new(Timestamp(1)))))
}

fn session(log: &Arc<MemoryEventLog>, device: &str) -> SyncSession {
    let device = DeviceId(device.to_string());
    log.register_device(device.clone(), person());
    SyncSession::new(
        log.clone(),
        Arc::new(MemoryPositions::new()),
        device,
        Some(person()),
    )
}

#[test]
fn figure_files_survive_a_restart_and_a_damaged_zip_is_fetched_again() {
    use heem_core::figures::port::{FetchError, FigurePackageFetch};
    use heem_core::figures::{FigureFiles, PackageSource, ShippedFigures, package_hash};
    use heem_protocol::figure_files::{AssistantFigure, AssistantFigures, FigurePackageRef};
    use heem_protocol::ids::AssistantId;

    struct CountingFetch(Arc<AtomicUsize>);

    #[async_trait::async_trait]
    impl FigurePackageFetch for CountingFetch {
        async fn fetch(&self, _package_hash: &str) -> Result<Vec<u8>, FetchError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(include_bytes!("../../../figures/axolotl/package/axolotl.zip").to_vec())
        }
    }

    let zip = include_bytes!("../../../figures/axolotl/package/axolotl.zip");
    let wanted = package_hash(zip);
    let assistant_id = AssistantId("assistant-1".to_string());
    let fetches = Arc::new(AtomicUsize::new(0));
    let (dir, path) = store_file();
    let service = |path: &Path| {
        FigureFiles::new(
            CountingFetch(fetches.clone()),
            DeviceStore::open(path).unwrap(),
            ShippedFigures::default(),
        )
    };

    let mut first = service(&path);
    first.apply(AssistantFigures {
        assistants: vec![AssistantFigure {
            assistant_id: assistant_id.clone(),
            figure: Some(FigurePackageRef {
                figure_id: "axolotl".to_string(),
                figure_version: "1".to_string(),
                package_hash: wanted.clone(),
                choices: [("colour".to_string(), "pink".to_string())].into(),
            }),
        }],
    });
    let loaded = block_on(first.package_for(&assistant_id)).unwrap();
    assert_eq!(loaded.source, PackageSource::Fetched);
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
    drop(first);

    // A new start, without being told again.
    let second = service(&path);
    let figure = second.figure_of(&assistant_id).expect("figure kept");
    assert_eq!(
        figure.choices.get("colour").map(String::as_str),
        Some("pink")
    );
    let loaded = block_on(second.package_for(&assistant_id)).unwrap();
    assert_eq!(loaded.source, PackageSource::Stored);
    assert_eq!(fetches.load(Ordering::SeqCst), 1);

    std::fs::write(dir.path().join(format!("figures/{wanted}.zip")), b"garbage").unwrap();
    let loaded = block_on(second.package_for(&assistant_id)).unwrap();
    assert_eq!(loaded.source, PackageSource::Fetched);
    assert_eq!(fetches.load(Ordering::SeqCst), 2);
}

fn ids(changes: &[Change]) -> Vec<String> {
    changes.iter().map(|c| c.change.0.clone()).collect()
}

fn store_file() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("device.sqlite");
    (dir, path)
}

fn open(path: &Path) -> Arc<DeviceStore> {
    Arc::new(DeviceStore::open(path).unwrap())
}

#[cfg(unix)]
#[test]
fn the_store_file_is_private() {
    use std::os::unix::fs::PermissionsExt;

    let (_dir, path) = store_file();
    let _store = open(&path);
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn launcher_scores_weigh_recent_uses_and_prune_old_ones() {
    use super::launcher_action_uses::{launcher_action_scores, record_launcher_action_use};

    let (_dir, path) = store_file();
    let store = open(&path);
    let connection = store.lock().unwrap();
    let today = "2026-06-30";
    // Today twice and 30 days ago (recent); 31 and 90 days ago (older); 91 days ago (pruned).
    record_launcher_action_use(&connection, "open_settings", today).unwrap();
    record_launcher_action_use(&connection, "open_settings", today).unwrap();
    record_launcher_action_use(&connection, "open_settings", "2026-05-31").unwrap();
    record_launcher_action_use(&connection, "open_timers", "2026-05-30").unwrap();
    record_launcher_action_use(&connection, "open_timers", "2026-04-01").unwrap();
    record_launcher_action_use(&connection, "talk_to_assistant", "2026-03-31").unwrap();
    assert_eq!(
        launcher_action_scores(&connection, today).unwrap(),
        vec![
            ("open_settings".to_string(), 9),
            ("open_timers".to_string(), 2)
        ]
    );
    let rows: i64 = connection
        .query_row("SELECT COUNT(*) FROM launcher_action_use_days", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(rows, 4);
}

#[test]
fn room_light_readings_survive_a_restart_and_old_ones_are_pruned() {
    use super::room_light_readings::{room_light_readings, save_room_light_reading};

    const HOUR: i64 = 3_600_000;
    const DAY: i64 = 24 * HOUR;
    let (_dir, path) = store_file();
    let now = 100 * DAY + 5 * HOUR + 1_234;
    {
        let store = open(&path);
        let connection = store.lock().unwrap();
        save_room_light_reading(&connection, 40.0, now - 8 * DAY).unwrap();
        save_room_light_reading(&connection, 40.0, now - 6 * DAY).unwrap();
        save_room_light_reading(&connection, 30.0, now).unwrap();
        save_room_light_reading(&connection, 90.0, now + 1_000).unwrap();
        save_room_light_reading(&connection, 50.0, now + 2_000).unwrap();
    }
    let store = open(&path);
    let connection = store.lock().unwrap();
    let readings = room_light_readings(&connection, now + 3_000).unwrap();
    // The reading of 8 days ago was pruned by the next save.
    let rows: Vec<(i64, f64, f64)> = readings
        .iter()
        .map(|r| (r.reading_hour_start_ms, r.lowest_lux, r.highest_lux))
        .collect();
    assert_eq!(
        rows,
        vec![
            (now - 6 * DAY - 1_234, 40.0, 40.0),
            (100 * DAY + 5 * HOUR, 30.0, 90.0)
        ]
    );
}

#[test]
fn migrations_validate() {
    MIGRATIONS.validate().unwrap();
}

#[test]
fn a_registration_that_waited_with_a_name_is_forgotten() {
    let mut connection = rusqlite::Connection::open_in_memory().unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    MIGRATIONS.to_version(&mut connection, 50).unwrap();
    connection
        .execute_batch(
            "INSERT INTO waiting_household_registration (id, waiting_token, device_name, room_name)
             VALUES (1, 't1', 'Kitchen', 'Kitchen')",
        )
        .unwrap();
    MIGRATIONS.to_latest(&mut connection).unwrap();
    let insert = "INSERT INTO waiting_household_registration (id, waiting_token) VALUES (1, 't2')";
    assert_eq!(connection.execute(insert, []).unwrap(), 1);
}

#[test]
fn a_list_with_its_lines_comes_back_after_a_restart() {
    let (_dir, path) = store_file();
    let list = ListId("list-shopping".to_string());
    let line = |id: &str, text: &str, ticked: bool, position: u32| StoredListItem {
        item_id: id.to_string(),
        item_text: text.to_string(),
        ticked,
        position,
        added_by_person_id: Some(person()),
        added_at: Timestamp(5),
        item_version: Version(position as u64 + 1),
    };
    {
        let store = open(&path);
        store
            .upsert_list(&StoredList {
                list_id: list.clone(),
                owner_person_id: None,
                created_by_person_id: None,
                list_name: "Shopping".to_string(),
                list_kind: "checklist".to_string(),
                list_version: Version(1),
            })
            .unwrap();
        store
            .upsert_list_item(&list, &line("i2", "bread", false, 2))
            .unwrap();
        store
            .upsert_list_item(&list, &line("i1", "milk", false, 1))
            .unwrap();
        // A later change replaces the line.
        store
            .upsert_list_item(&list, &line("i1", "oat milk", true, 1))
            .unwrap();
    }
    let store = open(&path);
    let lists = store.stored_lists().unwrap();
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0].list_name, "Shopping");
    assert_eq!(lists[0].owner_person_id, None);
    assert_eq!(
        store.stored_list_items(&list).unwrap(),
        vec![
            line("i1", "oat milk", true, 1),
            line("i2", "bread", false, 2)
        ]
    );
}

#[test]
fn a_removed_line_and_a_deleted_list_leave_the_tables() {
    let (_dir, path) = store_file();
    let store = open(&path);
    let list = ListId("l1".to_string());
    let line = |id: &str, position: u32| StoredListItem {
        item_id: id.to_string(),
        item_text: id.to_string(),
        ticked: false,
        position,
        added_by_person_id: None,
        added_at: Timestamp(5),
        item_version: Version(2),
    };
    let stored = StoredList {
        list_id: list.clone(),
        owner_person_id: None,
        created_by_person_id: None,
        list_name: "Shopping".to_string(),
        list_kind: "checklist".to_string(),
        list_version: Version(1),
    };
    let rows = vec![(stored, vec![line("i1", 0), line("i2", 1)])];
    assert!(
        store
            .write_lists_if_current(store.reset_generation(), &rows, &[], &[])
            .unwrap()
    );
    assert!(
        store
            .write_lists_if_current(
                store.reset_generation(),
                &[],
                &[],
                &[(list.clone(), "i1".to_string())]
            )
            .unwrap()
    );
    assert_eq!(store.stored_list_items(&list).unwrap(), vec![line("i2", 1)]);
    assert!(
        store
            .write_lists_if_current(
                store.reset_generation(),
                &[],
                std::slice::from_ref(&list),
                &[]
            )
            .unwrap()
    );
    assert!(store.stored_lists().unwrap().is_empty());
    assert!(store.stored_list_items(&list).unwrap().is_empty());
}

#[test]
fn a_fold_that_read_before_a_sign_out_writes_no_list_after_it() {
    let (_dir, path) = store_file();
    let store = open(&path);
    let rows = vec![(
        StoredList {
            list_id: ListId("private".to_string()),
            owner_person_id: Some(person()),
            created_by_person_id: None,
            list_name: "Secret".to_string(),
            list_kind: "note".to_string(),
            list_version: Version(1),
        },
        Vec::new(),
    )];
    let generation = store.reset_generation();
    block_on(SignInStore::forget(&*store)).unwrap();
    assert!(
        !store
            .write_lists_if_current(generation, &rows, &[], &[])
            .unwrap()
    );
    assert!(store.stored_lists().unwrap().is_empty());
    assert!(
        store
            .write_lists_if_current(store.reset_generation(), &rows, &[], &[])
            .unwrap()
    );
}

#[test]
fn an_outbox_change_keeps_when_it_was_made() {
    let (_dir, path) = store_file();
    let store = open(&path);
    let before = crate::now().0;
    block_on(store.add(change("c1"))).unwrap();
    let made_at: i64 = store
        .lock()
        .unwrap()
        .query_row("SELECT made_at_ms FROM outbox_changes", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!((before..=crate::now().0).contains(&made_at));
}

#[test]
fn outbox_keeps_order_and_removes_by_id() {
    block_on(async {
        let (_dir, path) = store_file();
        let store = open(&path);
        let full = Change {
            record_key: Some("r1".to_string()),
            based_on: Some(Version(4)),
            creates_record: true,
            log: LogId::Person(person()),
            ..change("c2")
        };
        store.add(change("c1")).await.unwrap();
        store.add(full.clone()).await.unwrap();
        store.add(change("c3")).await.unwrap();
        // A change id added again makes a second entry.
        store.add(change("c1")).await.unwrap();
        drop(store);

        let store = open(&path);
        let waiting = store.waiting().await.unwrap();
        assert_eq!(ids(&waiting), ["c1", "c2", "c3", "c1"]);
        assert_eq!(waiting[1], full);

        store
            .remove(vec![
                ChangeId("c1".to_string()),
                ChangeId("absent".to_string()),
            ])
            .await
            .unwrap();
        assert_eq!(ids(&store.waiting().await.unwrap()), ["c2", "c3"]);
    });
}

#[test]
fn read_positions_survive_a_restart() {
    block_on(async {
        let (_dir, path) = store_file();
        let store = open(&path);
        store.set(&LogId::Household, Seq(3)).await.unwrap();
        store.set(&LogId::Household, Seq(5)).await.unwrap();
        store.set(&LogId::Person(person()), Seq(2)).await.unwrap();
        drop(store);

        let store = open(&path);
        assert_eq!(
            store.position(&LogId::Household).await.unwrap(),
            Some(Seq(5))
        );
        let other = LogId::Person(PersonId("p2".to_string()));
        assert_eq!(store.position(&other).await.unwrap(), None);
        let mut all = store.all().await.unwrap();
        all.sort_by_key(|held| held.after);
        assert_eq!(
            all,
            [
                LogPosition {
                    log: LogId::Person(person()),
                    after: Seq(2),
                },
                LogPosition {
                    log: LogId::Household,
                    after: Seq(5),
                },
            ]
        );
    });
}

#[test]
fn saved_events_come_back_after_a_seq_in_order() {
    block_on(async {
        let (_dir, path) = store_file();
        let store = open(&path);
        let household = LogId::Household;
        store
            .save(
                &household,
                vec![event(3, "a"), event(1, "a"), event(2, "a")],
            )
            .await
            .unwrap();
        // The same seq again replaces the saved event.
        store.save(&household, vec![event(2, "b")]).await.unwrap();
        store
            .save(&LogId::Person(person()), vec![event(9, "other")])
            .await
            .unwrap();
        drop(store);

        let store = open(&path);
        let after = store.after(&household, Seq(1)).await.unwrap();
        assert_eq!(after, [event(2, "b"), event(3, "a")]);
        assert_eq!(store.after(&household, Seq(0)).await.unwrap().len(), 3);
        assert!(store.after(&household, Seq(3)).await.unwrap().is_empty());
    });
}

#[test]
fn sign_in_survives_a_restart() {
    block_on(async {
        let (_dir, path) = store_file();
        let first = KeptSignIn {
            address: "wss://first".to_string(),
            server_key_fingerprint: None,
            credential: Credential("one".to_string()),
        };
        let second = KeptSignIn {
            address: "wss://second".to_string(),
            server_key_fingerprint: Some("ab:cd".to_string()),
            credential: Credential("two".to_string()),
        };
        let store = open(&path);
        SignInStore::keep(&*store, first).await.unwrap();
        SignInStore::keep(&*store, second.clone()).await.unwrap();
        drop(store);

        let store = open(&path);
        assert_eq!(SignInStore::kept(&*store).await.unwrap(), Some(second));
        SignInStore::forget(&*store).await.unwrap();
        drop(store);

        let store = open(&path);
        assert_eq!(SignInStore::kept(&*store).await.unwrap(), None);
    });
}

#[test]
fn sync_state_is_emptied_on_forget_or_another_server() {
    block_on(async {
        let (_dir, path) = store_file();
        let store = open(&path);
        let sign_in = |address: &str, fingerprint: &str| KeptSignIn {
            address: address.to_string(),
            server_key_fingerprint: Some(fingerprint.to_string()),
            credential: Credential("c".to_string()),
        };
        let fill = || async {
            OutboxStore::add(&*store, change("c1")).await.unwrap();
            SavedEventStore::save(&*store, &LogId::Household, vec![event(1, "k")])
                .await
                .unwrap();
            ReadPositionStore::set(&*store, &LogId::Household, Seq(1))
                .await
                .unwrap();
        };
        let is_empty = || async {
            OutboxStore::waiting(&*store).await.unwrap().is_empty()
                && SavedEventStore::after(&*store, &LogId::Household, Seq(0))
                    .await
                    .unwrap()
                    .is_empty()
                && ReadPositionStore::all(&*store).await.unwrap().is_empty()
        };

        // No kept sign-in: nothing to compare, the state stays.
        fill().await;
        SignInStore::keep(&*store, sign_in("wss://a", "aa"))
            .await
            .unwrap();
        assert!(!is_empty().await);
        // The same server and key: the state stays.
        SignInStore::keep(&*store, sign_in("wss://a", "aa"))
            .await
            .unwrap();
        assert!(!is_empty().await);
        // The same key in upper case is the same key: the state stays.
        SignInStore::keep(&*store, sign_in("wss://a", "AA"))
            .await
            .unwrap();
        assert!(!is_empty().await);
        // Another address (or key): the state is emptied.
        SignInStore::keep(&*store, sign_in("wss://b", "aa"))
            .await
            .unwrap();
        assert!(is_empty().await);
        // Forgetting the sign-in empties it too.
        fill().await;
        SignInStore::forget(&*store).await.unwrap();
        assert!(is_empty().await);
    });
}

#[test]
fn a_sign_out_drops_the_waiting_reports_and_their_lines() {
    block_on(async {
        let (_dir, path) = store_file();
        let store = open(&path);
        let report = WaitingFeedbackReport {
            device_report_key: "report-1".to_string(),
            kind: FeedbackKind::Suggestion,
            words: "A darker theme.".to_string(),
            app_version: "0.0.1".to_string(),
            device_form: DeviceForm::Phone,
            written_at: Timestamp(5),
            app_log_lines: vec!["first".to_string(), "second".to_string()],
        };
        let pictures = ["AAEC".to_string(), "AwQF".to_string()];
        let keep = || store.keep_waiting_feedback_report(&report, &pictures, None);
        // Without a sign-in nothing is written.
        assert!(!keep().unwrap());
        SignInStore::keep(
            &*store,
            KeptSignIn {
                address: "wss://a".to_string(),
                server_key_fingerprint: None,
                credential: Credential("c".to_string()),
            },
        )
        .await
        .unwrap();
        assert!(keep().unwrap());
        assert_eq!(
            store.waiting_feedback_reports().unwrap(),
            std::slice::from_ref(&report)
        );
        assert_eq!(
            store.waiting_feedback_report_pictures("report-1").unwrap(),
            pictures
        );
        SignInStore::forget(&*store).await.unwrap();
        let rows: i64 = store
            .lock()
            .unwrap()
            .query_row(
                "SELECT (SELECT count(*) FROM waiting_feedback_reports) \
                 + (SELECT count(*) FROM waiting_feedback_report_log_lines) \
                 + (SELECT count(*) FROM waiting_feedback_report_pictures)",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(rows, 0);
    });
}

#[test]
fn a_report_waits_on_every_form_of_device() {
    block_on(async {
        let (_dir, path) = store_file();
        let store = open(&path);
        let sign_in = KeptSignIn {
            address: "wss://a".to_string(),
            server_key_fingerprint: None,
            credential: Credential("c".to_string()),
        };
        SignInStore::keep(&*store, sign_in).await.unwrap();
        let forms = [
            DeviceForm::Phone,
            DeviceForm::Tablet,
            DeviceForm::Desktop,
            DeviceForm::WebApp,
            DeviceForm::AdminPanel,
        ];
        let reports: Vec<_> = (0_i64..)
            .zip(forms)
            .map(|(at, device_form)| WaitingFeedbackReport {
                device_report_key: format!("report-{at}"),
                kind: FeedbackKind::BugReport,
                words: "It stops.".to_string(),
                app_version: "0.0.1".to_string(),
                device_form,
                written_at: Timestamp(at),
                app_log_lines: vec!["a line".to_string()],
            })
            .collect();
        for report in &reports {
            assert!(
                store
                    .keep_waiting_feedback_report(report, &[], None)
                    .unwrap()
            );
        }
        assert_eq!(store.waiting_feedback_reports().unwrap(), reports);
    });
}

#[test]
fn a_waiting_report_stays_when_the_forms_are_widened() {
    let mut connection = rusqlite::Connection::open_in_memory().unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    MIGRATIONS.to_version(&mut connection, 48).unwrap();
    connection
        .execute_batch(
            "INSERT INTO waiting_feedback_reports VALUES
                 ('report-1', 'bug_report', 'It stops.', '0.0.1', 'desktop', 5);
             INSERT INTO waiting_feedback_report_log_lines VALUES ('report-1', 0, 'a line');
             INSERT INTO waiting_feedback_report_pictures VALUES ('report-1', 0, 'AAEC');",
        )
        .unwrap();
    MIGRATIONS.to_latest(&mut connection).unwrap();
    let kept: i64 = connection
        .query_row(
            "SELECT count(*) FROM waiting_feedback_reports
                 JOIN waiting_feedback_report_log_lines USING (device_report_key)
                 JOIN waiting_feedback_report_pictures USING (device_report_key)
             WHERE device_form = 'desktop'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 1);
    // The lines and the pictures still go with their report.
    connection
        .execute("DELETE FROM waiting_feedback_reports", [])
        .unwrap();
    let left: i64 = connection
        .query_row(
            "SELECT (SELECT count(*) FROM waiting_feedback_report_log_lines)
                 + (SELECT count(*) FROM waiting_feedback_report_pictures)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn last_page_survives_a_restart() {
    block_on(async {
        let (_dir, path) = store_file();
        let store = open(&path);
        LastPageStore::keep(&*store, "/lists".to_string())
            .await
            .unwrap();
        LastPageStore::keep(&*store, "/lists/7".to_string())
            .await
            .unwrap();
        drop(store);

        let store = open(&path);
        assert_eq!(
            LastPageStore::kept(&*store).await.unwrap(),
            Some("/lists/7".to_string())
        );
        LastPageStore::forget(&*store).await.unwrap();
        drop(store);

        let store = open(&path);
        assert_eq!(LastPageStore::kept(&*store).await.unwrap(), None);
    });
}

#[test]
fn survives_a_restart_and_catches_up() {
    block_on(async {
        let (_dir, path) = store_file();
        let log = server();
        let mut session_b = session(&log, "b");
        session_b
            .on_follow(Follow { from: Vec::new() })
            .await
            .unwrap();

        let seq1 = {
            let client = SyncClient::new(open(&path).sync_stores());

            // B pushes one household change: event seq 1.
            let result = session_b
                .on_push(Push {
                    changes: vec![change("b1")],
                })
                .await
                .unwrap();
            let seq1 = result.accepted[0].seq;

            // A connects and stores what it is sent.
            let mut session_a = session(&log, "a");
            let (follow, _) = client.on_connected().await.unwrap();
            for events in session_a.on_follow(follow).await.unwrap() {
                client.on_events(events).await.unwrap();
            }
            assert_eq!(client.position(&LogId::Household).await.unwrap(), seq1);

            // A queues two changes offline.
            client.change(change("a1")).await.unwrap();
            client.change(change("a2")).await.unwrap();
            seq1
        };

        // Restart: a new store on the same file, a new client.
        let client = SyncClient::new(open(&path).sync_stores());
        assert_eq!(ids(&client.waiting().await.unwrap()), ["a1", "a2"]);
        assert_eq!(client.position(&LogId::Household).await.unwrap(), seq1);
        assert_eq!(
            client
                .events(&LogId::Household, Seq(0))
                .await
                .unwrap()
                .len(),
            1
        );

        // The outbox order continues: nothing is overwritten.
        client.change(change("a3")).await.unwrap();
        assert_eq!(ids(&client.waiting().await.unwrap()), ["a1", "a2", "a3"]);

        // B pushes another change: seq 2.
        let result = session_b
            .on_push(Push {
                changes: vec![change("b2")],
            })
            .await
            .unwrap();
        let seq2 = result.accepted[0].seq;

        // A reconnects with a fresh session and catches up from its saved position.
        let (follow, push) = client.on_connected().await.unwrap();
        assert!(
            follow
                .from
                .iter()
                .any(|p| p.log == LogId::Household && p.after == seq1)
        );
        let mut session_a2 = session(&log, "a");
        let backlog = session_a2.on_follow(follow).await.unwrap();
        let received: Vec<_> = backlog.iter().flat_map(|e| e.events.iter()).collect();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].seq, seq2);
        for events in backlog {
            client.on_events(events).await.unwrap();
        }
        assert_eq!(client.position(&LogId::Household).await.unwrap(), seq2);
        assert_eq!(
            client
                .events(&LogId::Household, Seq(0))
                .await
                .unwrap()
                .len(),
            2
        );

        // The outbox goes out and is answered.
        let result = session_a2.on_push(push.unwrap()).await.unwrap();
        assert!(client.on_push_result(result).await.unwrap().is_empty());
        assert!(client.waiting().await.unwrap().is_empty());
    });
}

#[test]
fn the_clean_up_removes_only_old_packages_of_figures_no_assistant_shows() {
    use heem_core::figures::{AssistantFigureStore, FigurePackageStore, StoredFigurePackage};
    use heem_protocol::figure_files::{AssistantFigure, FigurePackageRef};
    use heem_protocol::ids::AssistantId;

    let (dir, path) = store_file();
    let store = open(&path);
    let keep = |hash_byte: &str, figure_id: &str, version: &str| {
        let package_hash = hash_byte.repeat(32);
        block_on(FigurePackageStore::keep(
            &*store,
            StoredFigurePackage {
                package_hash: package_hash.clone(),
                figure_id: figure_id.to_string(),
                figure_version: version.to_string(),
            },
            vec![1, 2, 3],
        ));
        package_hash
    };
    let assigned = keep("aa", "axolotl", "2");
    let earlier_version = keep("bb", "axolotl", "1");
    let old_unshown = keep("cc", "bee", "1");
    let recent_unshown = keep("dd", "butterfly", "1");
    store.replace_assistant_figures(&[AssistantFigure {
        assistant_id: AssistantId("assistant-1".to_string()),
        figure: Some(FigurePackageRef {
            figure_id: "axolotl".to_string(),
            figure_version: "2".to_string(),
            package_hash: assigned.clone(),
            choices: Default::default(),
        }),
    }]);
    let now = 100 * 24 * 60 * 60 * 1000;
    let days_ago = |days: i64| now - days * 24 * 60 * 60 * 1000;
    for (hash, last_used) in [
        (&assigned, days_ago(90)),
        (&earlier_version, days_ago(90)),
        (&old_unshown, days_ago(31)),
        (&recent_unshown, days_ago(29)),
    ] {
        store
            .lock()
            .unwrap()
            .execute(
                "UPDATE figure_packages SET last_used_at_ms = ?2 WHERE package_hash = ?1",
                rusqlite::params![hash, last_used],
            )
            .unwrap();
    }
    let file_of = |hash: &String| dir.path().join(format!("figures/{hash}.zip"));

    block_on(store.remove_unused_figure_packages_at(now, &Default::default()));

    assert!(block_on(store.stored(&assigned)).is_some());
    assert!(block_on(store.stored(&earlier_version)).is_some());
    assert!(block_on(store.stored(&recent_unshown)).is_some());
    assert!(block_on(store.stored(&old_unshown)).is_none());
    assert!(!file_of(&old_unshown).exists());
    assert!(file_of(&assigned).exists());
    assert!(file_of(&earlier_version).exists());
    assert!(file_of(&recent_unshown).exists());
}

#[test]
fn the_clean_up_keeps_the_package_in_use_and_one_earlier_version_of_a_shown_figure() {
    use heem_core::figures::{AssistantFigureStore, FigurePackageStore, StoredFigurePackage};
    use heem_protocol::figure_files::{AssistantFigure, FigurePackageRef};
    use heem_protocol::ids::AssistantId;

    let (dir, path) = store_file();
    let store = open(&path);
    let keep = |hash_byte: &str, version: &str| {
        let package_hash = hash_byte.repeat(32);
        block_on(FigurePackageStore::keep(
            &*store,
            StoredFigurePackage {
                package_hash: package_hash.clone(),
                figure_id: "axolotl".to_string(),
                figure_version: version.to_string(),
            },
            vec![1, 2, 3],
        ));
        package_hash
    };
    let assigned = keep("aa", "3");
    let earlier = keep("bb", "2");
    let older = keep("cc", "1");
    let in_flight = keep("dd", "0");
    store.replace_assistant_figures(&[AssistantFigure {
        assistant_id: AssistantId("assistant-1".to_string()),
        figure: Some(FigurePackageRef {
            figure_id: "axolotl".to_string(),
            figure_version: "3".to_string(),
            package_hash: assigned.clone(),
            choices: Default::default(),
        }),
    }]);
    let now = 1000 * 24 * 60 * 60 * 1000;
    for (hash, last_used) in [
        (&assigned, 1),
        (&earlier, 3_000),
        (&older, 2_000),
        (&in_flight, 1_000),
    ] {
        store
            .lock()
            .unwrap()
            .execute(
                "UPDATE figure_packages SET last_used_at_ms = ?2 WHERE package_hash = ?1",
                rusqlite::params![hash, last_used],
            )
            .unwrap();
    }
    let file_of = |hash: &String| dir.path().join(format!("figures/{hash}.zip"));

    let in_use = [in_flight.clone()].into_iter().collect();
    block_on(store.remove_unused_figure_packages_at(now, &in_use));

    assert!(file_of(&assigned).exists());
    assert!(file_of(&earlier).exists());
    assert!(file_of(&in_flight).exists());
    assert!(!file_of(&older).exists());
    assert!(block_on(store.stored(&older)).is_none());
    assert!(block_on(store.stored(&earlier)).is_some());
}

#[test]
fn a_kept_figure_package_comes_back_and_an_unknown_one_does_not() {
    use heem_core::figures::{FigurePackageStore, StoredFigurePackage};

    let (_dir, path) = store_file();
    let store = open(&path);
    let package_hash = "ab".repeat(32);
    block_on(FigurePackageStore::keep(
        &*store,
        StoredFigurePackage {
            package_hash: package_hash.clone(),
            figure_id: "axolotl".to_string(),
            figure_version: "1".to_string(),
        },
        vec![1, 2, 3],
    ));
    assert_eq!(block_on(store.stored(&package_hash)), Some(vec![1, 2, 3]));
    assert_eq!(block_on(store.stored(&"cd".repeat(32))), None);
}

#[test]
fn a_file_that_stays_behind_on_a_disk_does_not_fail_a_sign_out() {
    let (dir, path) = store_file();
    let store = open(&path);
    // Not a folder, so removing it as one fails.
    std::fs::write(dir.path().join("person_photos"), b"in the way").unwrap();
    block_on(SignInStore::forget(&*store)).unwrap();
    assert!(dir.path().join("person_photos").exists());
}

#[test]
fn the_files_that_rows_name_are_known() {
    let (_dir, path) = store_file();
    let store = open(&path);
    let sign_in = KeptSignIn {
        address: "wss://a".to_string(),
        server_key_fingerprint: None,
        credential: Credential("c".to_string()),
    };
    block_on(SignInStore::keep(&*store, sign_in)).unwrap();
    assert!(block_on(store.keep_person_photo(None, "p1", "image/png", &[1])).unwrap());
    let named = super::place::named_files(&store.lock().unwrap()).unwrap();
    assert_eq!(
        named.into_iter().collect::<Vec<_>>(),
        [("person_photos".to_owned(), "p1.photo".to_owned())]
    );
}

#[test]
fn a_write_that_is_not_stored_is_an_error_and_is_not_told_or_sent() {
    block_on(async {
        let (_dir, path) = store_file();
        let place = Arc::new(RefusingPlace::default());
        let mut store = DeviceStore::open(&path).unwrap();
        store.place = place.clone();
        let told = Arc::new(AtomicUsize::new(0));
        store.observe_outbox({
            let told = told.clone();
            move || {
                told.fetch_add(1, Ordering::SeqCst);
            }
        });

        // Only a change is stored, not a read.
        assert!(store.kept_now().unwrap().is_none());
        assert_eq!(place.changes_told.load(Ordering::SeqCst), 0);
        assert!(store.add(change("c1")).await.is_err());
        assert_eq!(place.changes_told.load(Ordering::SeqCst), 1);

        assert!(store.waiting().await.is_err());
        assert!(SignInStore::forget(&store).await.is_err());
        assert_eq!(told.load(Ordering::SeqCst), 0);

        // One that is stored is told at once, whatever fails after it.
        place.saves_taken.store(1, Ordering::SeqCst);
        store.add(change("c2")).await.unwrap();
        assert_eq!(told.load(Ordering::SeqCst), 1);
        assert!(store.add(change("c3")).await.is_err());
        assert_eq!(told.load(Ordering::SeqCst), 1);
    });
}
