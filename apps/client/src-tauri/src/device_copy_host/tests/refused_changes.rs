//! A change the server refuses is not lost: the person's own value is kept beside
//! the one that stands, until the person chooses.

use heem_protocol::device_copy::{
    DeviceChangeRefusal, DeviceChangeValue, DeviceListDelete, DeviceListItemChange,
    DeviceListItemRemove, DeviceListKindChange, DeviceListRename, DeviceRefusedChange,
    DeviceTimerChange, DeviceTimerPause, DeviceTimerValue,
};
use heem_protocol::ids::{ListId, TimerId};
use heem_protocol::lists::HouseholdList;

use super::*;
use crate::storage::lists::StoredList;

const LIST: &str = "list:l1";
const MILK: &str = "list:l1/item:milk";

/// A device that holds the household's list "Shopping" with the line "Milk".
async fn device() -> (Arc<OfflineCopy>, Arc<DeviceStore>, tempfile::TempDir) {
    let (copy, store, dir) = offline_copy();
    stored(
        &copy,
        1,
        LIST,
        "list.created",
        json!({ "list_id": "l1", "list_name": "Shopping", "list_kind": "checklist" }),
    )
    .await;
    stored(
        &copy,
        2,
        MILK,
        "list.item_added",
        json!({ "list_id": "l1", "item_id": "milk", "item_text": "Milk" }),
    )
    .await;
    (copy, store, dir)
}

/// An event Sam made reaches the device.
async fn stored(
    copy: &OfflineCopy,
    seq: u64,
    record_key: &str,
    kind: &str,
    data: serde_json::Value,
) {
    stored_in(copy, LogId::Household, seq, record_key, kind, data).await;
}

/// The same, in this log.
async fn stored_in(
    copy: &OfflineCopy,
    log: LogId,
    seq: u64,
    record_key: &str,
    kind: &str,
    data: serde_json::Value,
) {
    let events = Events {
        log,
        events: vec![LogEvent {
            seq: Seq(seq),
            kind: kind.to_owned(),
            record_key: Some(record_key.to_owned()),
            by: Some(PersonId("sam".into())),
            at: Timestamp(0),
            data,
        }],
    };
    let envelope = Envelope::new(MessageId(1), &events).unwrap();
    copy.sync.on_events(events).await.unwrap();
    copy.sync_handled(&envelope, &[]).await;
}

/// The page sends a message; the answer says whether it was carried out.
async fn page<M: Message>(copy: &OfflineCopy, message: &M) -> bool {
    let reply = copy
        .answer(&Envelope::new(MessageId(1), message).unwrap())
        .await
        .unwrap();
    let done = reply.body.get("saved").or(reply.body.get("settled"));
    done.unwrap().as_bool().unwrap()
}

async fn write_milk(copy: &OfflineCopy, text: Option<&str>, ticked: Option<bool>) {
    let change = DeviceListItemChange {
        list_id: ListId("l1".into()),
        item_id: "milk".into(),
        ticked,
        item_text: text.map(str::to_owned),
    };
    assert!(page(copy, &change).await);
}

/// The server refuses everything that waits, with this answer.
async fn refuse(
    copy: &OfflineCopy,
    current: serde_json::Value,
    version: u64,
    reason: Option<&str>,
) {
    let refused = copy
        .sync
        .waiting()
        .await
        .unwrap()
        .into_iter()
        .map(|change| RefusedChange {
            change: change.change,
            current: current.clone(),
            version: Version(version),
            reason: reason.map(str::to_owned),
        })
        .collect();
    let result = PushResult {
        accepted: vec![],
        refused,
    };
    let envelope = Envelope::new(MessageId(2), &result).unwrap();
    let refused = copy.sync.on_push_result(result).await.unwrap();
    copy.sync_handled(&envelope, &refused).await;
    assert!(copy.sync.waiting().await.unwrap().is_empty());
}

/// The server refuses the first change that waits, as `version` stands, and stores the
/// others from `stored_at` on. With `stored_first` it stores the first and refuses the rest.
async fn answer_in_part(
    copy: &OfflineCopy,
    current: serde_json::Value,
    version: u64,
    stored_at: u64,
    stored_first: bool,
) {
    use heem_protocol::sync::Accepted;

    let mut result = PushResult {
        accepted: vec![],
        refused: vec![],
    };
    for (at, change) in (0..).zip(copy.sync.waiting().await.unwrap()) {
        if (at == 0) == stored_first {
            result.accepted.push(Accepted {
                change: change.change,
                seq: Seq(stored_at + at),
            });
        } else {
            result.refused.push(RefusedChange {
                change: change.change,
                current: current.clone(),
                version: Version(version),
                reason: None,
            });
        }
    }
    let envelope = Envelope::new(MessageId(2), &result).unwrap();
    let refused = copy.sync.on_push_result(result).await.unwrap();
    copy.sync_handled(&envelope, &refused).await;
}

#[tokio::test]
async fn an_older_refused_value_gives_way_to_a_newer_one_that_was_stored() {
    // A new text.
    let (copy, _store, _dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    write_milk(&copy, Some("Milk, 3 litres"), None).await;
    answer_in_part(&copy, milk_is("Milk, 1 litre"), 3, 4, false).await;
    assert!(cards(&copy).await.is_empty());

    // The line removed after all.
    let (copy, _store, _dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    let remove = DeviceListItemRemove {
        list_id: ListId("l1".into()),
        item_id: "milk".into(),
    };
    assert!(page(&copy, &remove).await);
    answer_in_part(&copy, milk_is("Milk, 1 litre"), 3, 4, false).await;
    assert!(cards(&copy).await.is_empty());

    // A newer press leaves the text to choose.
    let (copy, _store, _dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    write_milk(&copy, None, Some(true)).await;
    answer_in_part(&copy, milk_is("Milk, 1 litre"), 3, 4, false).await;
    assert_eq!(cards(&copy).await[0].yours, text("Milk, 2 litres"));
}

#[tokio::test]
async fn the_newer_of_two_offline_values_of_a_setting_is_sent_again() {
    let (copy, _store, _dir) = offline_copy();
    let told = Arc::new(Mutex::new(Vec::new()));
    copy.settings_notice().set({
        let told = told.clone();
        move |results| told.lock().unwrap().push(results)
    });
    let setting = |value: &str| json!({ "owner": { "device": "d1" }, "setting_key": "density", "value": value });
    for value in ["roomy", "compact"] {
        copy.sync
            .change(Change {
                change: ChangeId(value.into()),
                log: LogId::Household,
                record_key: Some("setting/device/d1/density".into()),
                based_on: Some(Version(4)),
                creates_record: false,
                kind: SETTING_CHANGED.into(),
                data: setting(value),
            })
            .await
            .unwrap();
    }
    answer_in_part(&copy, setting("roomy"), 5, 5, true).await;
    assert!(cards(&copy).await.is_empty());
    let waiting = copy.sync.waiting().await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].data, setting("compact"));
    assert_eq!(waiting[0].based_on, Some(Version(5)));
    // The settings page is not told of a conflict either.
    assert!(told.lock().unwrap().iter().all(Vec::is_empty));
}

#[tokio::test]
async fn after_a_move_a_newer_text_is_shown_before_it_is_changed() {
    let (copy, store, _dir) = device().await;
    store
        .keep_signed_in_person(Some(&PersonId("ian".into())))
        .unwrap();
    milk_refused(&copy).await;
    // The list is Ian's own now, and Sam had made another text of the line.
    let own = LogId::Person(PersonId("ian".into()));
    let out = json!({ "list_id": "l1", "to_log": { "person": "ian" } });
    stored(&copy, 5, LIST, "list.moved_out", out).await;
    let item = json!({ "item_id": "milk", "item_text": "Oat milk", "ticked": false,
                       "added_at": 0 });
    let arrived = json!({ "list_id": "l1", "list_name": "Shopping", "list_kind": "checklist",
                          "created_at": 0, "items": [item] });
    stored_in(&copy, own.clone(), 7, LIST, "list.moved_in", arrived).await;

    let card = cards(&copy).await.remove(0);
    assert_eq!(card.stands, Some(text("Milk, 1 litre")));
    let choice = DeviceRefusedChangeUseMine {
        change_id: card.change_id,
    };
    assert!(page(&copy, &choice).await);
    assert!(copy.sync.waiting().await.unwrap().is_empty());
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.stands, Some(text("Oat milk")));
    assert_eq!(card.yours, text("Milk, 2 litres"));

    // Now the person has seen it.
    let waiting = use_mine(&copy).await;
    assert_eq!(waiting[0].log, own);
    assert_eq!(waiting[0].based_on, Some(Version(7)));
    assert_eq!(waiting[0].data["item_text"], "Milk, 2 litres");
}

async fn cards(copy: &OfflineCopy) -> Vec<DeviceRefusedChange> {
    copy.sync_state().await.refused_changes
}

fn text(text: &str) -> DeviceChangeValue {
    DeviceChangeValue::Text { text: text.into() }
}

fn milk_is(text: &str) -> serde_json::Value {
    json!({ "list_id": "l1", "item_id": "milk", "item_text": text, "ticked": false })
}

/// The lists as a page reads them from this store.
fn shopping(store: &Arc<DeviceStore>) -> Vec<HouseholdList> {
    let read = Envelope::new(MessageId(1), &DeviceListsRead {}).unwrap();
    let copy = OfflineCopy::new(store.clone());
    let reply = futures::executor::block_on(copy.answer(&read)).unwrap();
    serde_json::from_value::<DeviceLists>(reply.body)
        .unwrap()
        .lists
}

#[tokio::test]
async fn both_values_are_kept_over_a_restart_and_use_mine_changes_it_again() {
    let (copy, store, dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    refuse(&copy, milk_is("Milk, 1 litre"), 3, None).await;
    stored(
        &copy,
        3,
        MILK,
        "list.item_changed",
        milk_is("Milk, 1 litre"),
    )
    .await;

    // The app restarts.
    drop((copy, store));
    let store = Arc::new(DeviceStore::open(dir.path().join("device.sqlite")).unwrap());
    let copy = OfflineCopy::new(store.clone());
    let shown = cards(&copy).await;
    assert_eq!(shown.len(), 1);
    let card = &shown[0];
    assert_eq!(card.record_name.as_deref(), Some("Milk"));
    assert_eq!(card.refusal, DeviceChangeRefusal::ChangedFirst);
    assert_eq!(card.yours, text("Milk, 2 litres"));
    assert_eq!(card.stands, Some(text("Milk, 1 litre")));
    assert_eq!(card.changed_first_by, Some(PersonId("sam".into())));
    assert!(card.can_use_mine);

    // Sam changed it again meanwhile. The person has not seen that, so their change
    // stays based on what the card showed, and the server can refuse it again.
    stored(&copy, 4, MILK, "list.item_changed", milk_is("Oat milk")).await;
    let choice = DeviceRefusedChangeUseMine {
        change_id: card.change_id.clone(),
    };
    assert!(page(&copy, &choice).await);
    let waiting = copy.sync.waiting().await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].based_on, Some(Version(3)));
    assert_eq!(waiting[0].data["item_text"], "Milk, 2 litres");
    assert_eq!(shopping(&store)[0].lines[0].item_text, "Milk, 2 litres");
    assert!(cards(&copy).await.is_empty());
    // A second tap finds the choice made, and makes no second change.
    assert!(page(&copy, &choice).await);
    assert_eq!(copy.sync.waiting().await.unwrap().len(), 1);
}

/// Refuse a change of Milk to "Milk, 2 litres", where "Milk, 1 litre" stands at 3.
async fn milk_refused(copy: &OfflineCopy) {
    write_milk(copy, Some("Milk, 2 litres"), None).await;
    refuse(copy, milk_is("Milk, 1 litre"), 3, None).await;
    let stands = milk_is("Milk, 1 litre");
    stored(copy, 3, MILK, "list.item_changed", stands).await;
}

async fn use_mine(copy: &OfflineCopy) -> Vec<Change> {
    let change_id = cards(copy).await.remove(0).change_id;
    assert!(page(copy, &DeviceRefusedChangeUseMine { change_id }).await);
    assert!(cards(copy).await.is_empty());
    copy.sync.waiting().await.unwrap()
}

#[tokio::test]
async fn a_tick_since_does_not_stand_in_the_way_of_use_mine() {
    let ticked = || json!({ "list_id": "l1", "item_id": "milk", "ticked": true });
    // Stored: the tick leaves the text as the card showed it.
    let (copy, _store, _dir) = device().await;
    milk_refused(&copy).await;
    stored(&copy, 4, MILK, "list.item_changed", ticked()).await;
    assert_eq!(use_mine(&copy).await[0].based_on, Some(Version(4)));

    // Waiting: the new text stands on the person's own tick.
    let (copy, _store, _dir) = device().await;
    milk_refused(&copy).await;
    write_milk(&copy, None, Some(true)).await;
    let waiting = use_mine(&copy).await;
    assert_eq!(waiting[1].based_on, Some(Version(0)));
    assert_eq!(
        waiting[1].data["added_by_change"],
        json!(waiting[0].change.0)
    );

    // Someone's newer text under that tick was not on the card: the change is based on
    // the card, so the server refuses it and the person sees the newer text.
    let (copy, _store, _dir) = device().await;
    milk_refused(&copy).await;
    stored(&copy, 4, MILK, "list.item_changed", milk_is("Oat milk")).await;
    write_milk(&copy, None, Some(true)).await;
    assert_eq!(use_mine(&copy).await[1].based_on, Some(Version(3)));
}

#[tokio::test]
async fn both_refused_parts_of_a_list_are_kept_and_made_again() {
    let (copy, store, _dir) = device().await;
    let list_id = ListId("l1".into());
    let rename = |name: &str| DeviceListRename {
        list_id: list_id.clone(),
        list_name: name.into(),
    };
    let to_note = DeviceListKindChange {
        list_id: list_id.clone(),
        list_kind: "note".into(),
    };
    let stands = || json!({ "list_id": "l1", "list_name": "Food", "list_kind": "checklist" });
    let own = |name: Option<&str>, kind: Option<&str>| DeviceChangeValue::List {
        list_name: name.map(str::to_owned),
        list_kind: kind.map(str::to_owned),
    };
    assert!(page(&copy, &rename("Groceries")).await);
    assert!(page(&copy, &to_note).await);
    refuse(&copy, stands(), 3, None).await;
    let renamed = json!({ "list_id": "l1", "list_name": "Food" });
    stored(&copy, 3, LIST, "list.renamed", renamed).await;
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.yours, own(Some("Groceries"), Some("note")));
    assert_eq!(card.stands, Some(own(Some("Food"), Some("checklist"))));
    assert_eq!(card.record_name.as_deref(), Some("Shopping"));

    let waiting = use_mine(&copy).await;
    let kinds: Vec<_> = waiting.iter().map(|change| change.kind.as_str()).collect();
    assert_eq!(kinds, ["list.renamed", "list.kind_changed"]);
    // The second stands on the first, which is based on what the card showed.
    assert_eq!(waiting[0].based_on, Some(Version(3)));
    assert_eq!(waiting[1].based_on, Some(Version(0)));
    assert_eq!(
        waiting[1].data["based_on_change"],
        json!(waiting[0].change.0)
    );
    let held = shopping(&store).remove(0);
    assert_eq!(
        (held.list_name.as_str(), held.list_kind.as_str()),
        ("Groceries", "note")
    );

    // A new kind takes only the kind off a card, a new name takes the rest.
    refuse(&copy, stands(), 5, None).await;
    assert!(page(&copy, &to_note).await);
    assert_eq!(cards(&copy).await[0].yours, own(Some("Groceries"), None));
    assert!(page(&copy, &rename("Market")).await);
    assert!(cards(&copy).await.is_empty());
}

#[tokio::test]
async fn a_record_removed_after_the_refusal_stands_as_removed() {
    let (copy, store, _dir) = device().await;
    milk_refused(&copy).await;
    let removed = json!({ "list_id": "l1", "item_id": "milk" });
    stored(&copy, 4, MILK, "list.item_removed", removed).await;
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.stands, Some(DeviceChangeValue::Removed));
    assert!(card.can_use_mine);
    use_mine(&copy).await;
    assert_eq!(shopping(&store)[0].lines[0].item_text, "Milk, 2 litres");

    // The whole list went: the line has nowhere to go, and its text is still shown.
    let (copy, _store, _dir) = device().await;
    milk_refused(&copy).await;
    stored(&copy, 4, LIST, "list.deleted", json!({ "list_id": "l1" })).await;
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.yours, text("Milk, 2 litres"));
    assert!(!card.can_use_mine);
}

/// The device is signed in as "d1", and rings Ian's alarm "Wake" at 07:30 and the
/// timer "Eggs", which Ian set just now for ten minutes.
async fn device_with_timers() -> (Arc<OfflineCopy>, Arc<DeviceStore>, tempfile::TempDir) {
    let (copy, store, dir) = offline_copy();
    store
        .keep_signed_in_device(&DeviceId("d1".into()), 1)
        .unwrap();
    let due = now().0 + 600_000;
    for (seq, id, set) in [
        (
            1,
            "wake",
            json!({ "kind": "alarm", "label": "Wake", "minute_of_day": 450,
                    "due_date": "2099-01-05", "next_due_at": 4_070_000_000_000_i64 }),
        ),
        (
            2,
            "eggs",
            json!({ "kind": "timer", "label": "Eggs", "duration_ms": 600_000,
                    "started_at": now().0, "next_due_at": due }),
        ),
    ] {
        let mut set = set;
        set["timer_id"] = json!(id);
        set["set_on"] = json!("d1");
        set["ring_on"] = json!("d1");
        set["repeat_days"] = json!([]);
        stored(&copy, seq, &format!("timer:{id}"), "timer.set", set).await;
    }
    step(&store).await;
    (copy, store, dir)
}

/// The runner takes the saved events in, as it does every second.
async fn step(store: &Arc<DeviceStore>) {
    DesktopTimers::new(store.clone(), Arc::new(Silent))
        .step(now(), &crate::system_calendar::system_calendar())
        .await
        .unwrap();
}

fn held(store: &DeviceStore, id: &str) -> DeviceTimer {
    let timers = store.load_timers().unwrap();
    timers
        .into_iter()
        .find(|timer| timer.timer_id.0 == id)
        .unwrap()
}

fn edit_of(id: &str) -> DeviceTimerChange {
    DeviceTimerChange {
        timer_id: TimerId(id.into()),
        label: None,
        duration_ms: None,
        minute_of_day: None,
        due_date: None,
        repeat_days: None,
        ring_on: None,
        switched_on: None,
    }
}

#[tokio::test]
async fn use_mine_is_offered_only_when_the_timer_takes_the_change() {
    // A countdown that is done: a new length starts a new one, a new name is only shown.
    let longer = DeviceTimerChange {
        duration_ms: Some(1_200_000),
        ..edit_of("eggs")
    };
    let renamed = DeviceTimerChange {
        label: Some("Soft eggs".into()),
        ..edit_of("eggs")
    };
    for (edit, starts_new) in [(longer, true), (renamed, false)] {
        let (copy, store, _dir) = device_with_timers().await;
        assert!(page(&copy, &edit).await);
        let stands = json!({ "timer_id": "eggs", "label": "Eggs", "duration_ms": 600_000 });
        refuse(&copy, stands, 3, None).await;
        assert!(cards(&copy).await[0].can_use_mine);
        let due = held(&store, "eggs").next_due_at.unwrap();
        let stopped = json!({ "timer_id": "eggs", "due_at": due, "stopped_by_person": true });
        stored(&copy, 3, "timer:eggs", "timer.stopped", stopped).await;
        step(&store).await;
        let card = cards(&copy).await.remove(0);
        assert_eq!(card.can_use_mine, starts_new);
        if !starts_new {
            let change_id = card.change_id;
            assert!(!page(&copy, &DeviceRefusedChangeUseMine { change_id }).await);
            continue;
        }
        let waiting = use_mine(&copy).await;
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].kind, "timer.set");
        let new = held(&store, waiting[0].data["timer_id"].as_str().unwrap());
        assert_ne!(new.timer_id.0, "eggs");
        assert_eq!(
            (new.label.as_str(), new.duration_ms),
            ("Eggs", Some(1_200_000))
        );
        assert!(new.next_due_at.unwrap().0 > now().0 + 1_100_000);
    }

    // A day that has passed is left out, and the rest is made again.
    let (copy, _store, _dir) = device_with_timers().await;
    let refused = |fields: serde_json::Value| Change {
        change: ChangeId(uuid::Uuid::new_v4().to_string()),
        log: LogId::Household,
        record_key: Some("timer:wake".into()),
        based_on: Some(Version(1)),
        creates_record: false,
        kind: "timer.changed".into(),
        data: fields,
    };
    let stands = || json!({ "timer_id": "wake", "label": "Wake", "due_date": "2099-01-05" });
    let gym = json!({ "timer_id": "wake", "label": "Gym", "due_date": "2020-01-01" });
    copy.sync.change(refused(gym)).await.unwrap();
    refuse(&copy, stands(), 3, None).await;
    let waiting = use_mine(&copy).await;
    assert_eq!(waiting[0].data["label"], "Gym");
    assert_eq!(waiting[0].data["due_date"], "2099-01-05");

    // Only that day: nothing is left to choose.
    let (copy, _store, _dir) = device_with_timers().await;
    let day = json!({ "timer_id": "wake", "due_date": "2020-01-01" });
    copy.sync.change(refused(day)).await.unwrap();
    refuse(&copy, stands(), 3, None).await;
    assert!(!cards(&copy).await[0].can_use_mine);
}

#[tokio::test]
async fn a_refused_pause_lets_the_timer_run_on() {
    for reason in [None, Some(NOT_ALLOWED), Some("no")] {
        let (copy, store, _dir) = device_with_timers().await;
        let before = held(&store, "eggs");
        let pause = DeviceTimerPause {
            timer_id: TimerId("eggs".into()),
        };
        assert!(page(&copy, &pause).await);
        assert_eq!(held(&store, "eggs").next_due_at, None);
        refuse(&copy, serde_json::Value::Null, 0, reason).await;
        assert_eq!(held(&store, "eggs"), before);
        assert!(cards(&copy).await.is_empty());
    }
}

#[tokio::test]
async fn a_refused_alarm_time_rings_at_the_time_that_stands() {
    let (copy, store, _dir) = device_with_timers().await;
    let before = held(&store, "wake");
    let earlier = DeviceTimerChange {
        minute_of_day: Some(420),
        ..edit_of("wake")
    };
    assert!(page(&copy, &earlier).await);
    assert_ne!(held(&store, "wake").next_due_at, before.next_due_at);
    let stands = json!({ "timer_id": "wake", "label": "Work", "minute_of_day": 450,
                         "due_date": "2099-01-05", "repeat_days": [] });
    refuse(&copy, stands, 3, None).await;
    assert_eq!(held(&store, "wake"), before);

    let renamed = json!({ "timer_id": "wake", "label": "Work", "due_date": "2099-01-05",
                          "next_due_at": 4_070_000_000_000_i64 });
    stored(&copy, 3, "timer:wake", "timer.changed", renamed).await;
    step(&store).await;
    // The day the edit carried along is not on the card: nobody chose it.
    let minute = |minute| DeviceChangeValue::Timer {
        timer: DeviceTimerValue {
            minute_of_day: Some(minute),
            ..Default::default()
        },
    };
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.record_name.as_deref(), Some("Wake"));
    assert_eq!((card.yours, card.stands), (minute(420), Some(minute(450))));

    let waiting = use_mine(&copy).await;
    assert_eq!(waiting[0].based_on, Some(Version(3)));
    let mine = held(&store, "wake");
    assert_eq!(
        (mine.minute_of_day, mine.label.as_str()),
        (Some(420), "Work")
    );
}

#[tokio::test]
async fn an_accepted_change_stays_when_another_of_the_same_timer_is_refused() {
    use heem_protocol::sync::Accepted;

    let (copy, store, _dir) = device_with_timers().await;
    let label = DeviceTimerChange {
        label: Some("Soft eggs".into()),
        ..edit_of("eggs")
    };
    let pause = DeviceTimerPause {
        timer_id: TimerId("eggs".into()),
    };
    assert!(page(&copy, &label).await);
    assert!(page(&copy, &pause).await);
    let waiting = copy.sync.waiting().await.unwrap();
    let result = PushResult {
        accepted: vec![Accepted {
            change: waiting[0].change.clone(),
            seq: Seq(3),
        }],
        refused: vec![RefusedChange {
            change: waiting[1].change.clone(),
            current: serde_json::Value::Null,
            version: Version(0),
            reason: None,
        }],
    };
    copy.sync.on_push_result(result).await.unwrap();
    let eggs = held(&store, "eggs");
    assert_eq!(eggs.label, "Soft eggs");
    assert!(eggs.next_due_at.is_some());
}

#[tokio::test]
async fn an_occurrence_this_device_rang_does_not_ring_again_after_a_refusal() {
    let (copy, store, _dir) = device_with_timers().await;
    // The timer is due now, and rings here.
    let changed = json!({ "timer_id": "eggs", "next_due_at": now().0 - 1000 });
    stored(&copy, 3, "timer:eggs", "timer.changed", changed).await;
    step(&store).await;
    let rang = held(&store, "eggs");
    assert!(rang.ringing.is_some());
    refuse(&copy, serde_json::Value::Null, 0, None).await;
    let after = held(&store, "eggs");
    assert_eq!(after.ringing, rang.ringing);
    step(&store).await;
    assert!(copy.sync.waiting().await.unwrap().is_empty(), "rang again");
}

#[tokio::test]
async fn a_right_that_was_taken_away_shows_only_the_own_value() {
    let (copy, store, _dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    // Even a server that sends the other value along does not get it kept.
    refuse(&copy, milk_is("secret"), 9, Some(NOT_ALLOWED)).await;

    assert_eq!(store.refused_changes().unwrap()[0].0.standing, None);
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.refusal, DeviceChangeRefusal::NotAllowed);
    assert_eq!(card.yours, text("Milk, 2 litres"));
    assert_eq!(card.record_name.as_deref(), Some("Milk"));
    assert_eq!((card.stands, card.changed_first_by), (None, None));
    assert!(!card.can_use_mine);

    let change_id = card.change_id;
    let use_mine = DeviceRefusedChangeUseMine {
        change_id: change_id.clone(),
    };
    assert!(!page(&copy, &use_mine).await);
    assert!(page(&copy, &DeviceRefusedChangeDismiss { change_id }).await);
    assert!(cards(&copy).await.is_empty());
}

#[tokio::test]
async fn one_record_has_one_card_and_a_press_has_none() {
    let (copy, _store, _dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    write_milk(&copy, Some("Milk, 3 litres"), None).await;
    write_milk(&copy, None, Some(true)).await;
    refuse(&copy, milk_is("Milk, 1 litre"), 3, None).await;
    let shown = cards(&copy).await;
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].yours, text("Milk, 3 litres"));

    // A press leaves the card alone, a new value of the person's own replaces it.
    write_milk(&copy, None, Some(true)).await;
    assert_eq!(cards(&copy).await.len(), 1);
    write_milk(&copy, Some("Milk, 4 litres"), None).await;
    assert!(cards(&copy).await.is_empty());

    // Who wanted what stands already has nothing to choose, and an earlier card of the
    // same line goes.
    refuse(&copy, milk_is("Milk, 5 litres"), 5, None).await;
    assert_eq!(cards(&copy).await.len(), 1);
    copy.sync
        .change(Change {
            change: ChangeId("again".into()),
            log: LogId::Household,
            record_key: Some(MILK.into()),
            based_on: Some(Version(2)),
            creates_record: false,
            kind: "list.item_changed".into(),
            data: milk_is("Milk, 5 litres"),
        })
        .await
        .unwrap();
    refuse(&copy, milk_is("Milk, 5 litres"), 6, None).await;
    assert!(cards(&copy).await.is_empty());
}

#[tokio::test]
async fn a_line_the_other_person_removed_can_be_added_again() {
    let (copy, store, _dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    refuse(&copy, serde_json::Value::Null, 3, None).await;
    let removed = json!({ "list_id": "l1", "item_id": "milk" });
    stored(&copy, 3, MILK, "list.item_removed", removed).await;

    let card = cards(&copy).await.remove(0);
    assert_eq!(card.stands, Some(DeviceChangeValue::Removed));
    let change_id = card.change_id;
    assert!(page(&copy, &DeviceRefusedChangeUseMine { change_id }).await);
    let lines = &shopping(&store)[0].lines;
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].item_text, "Milk, 2 litres");
    assert_ne!(lines[0].item_id, "milk");
    assert!(cards(&copy).await.is_empty());
}

#[tokio::test]
async fn a_refused_removal_shows_what_stands_and_can_be_made_again() {
    let (copy, store, _dir) = device().await;
    let remove = DeviceListItemRemove {
        list_id: ListId("l1".into()),
        item_id: "milk".into(),
    };
    assert!(page(&copy, &remove).await);
    refuse(&copy, milk_is("Oat milk"), 3, None).await;
    stored(&copy, 3, MILK, "list.item_changed", milk_is("Oat milk")).await;
    // The line is back as it stands, and the card says what was wanted.
    assert_eq!(shopping(&store)[0].lines[0].item_text, "Oat milk");
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.yours, DeviceChangeValue::Removed);
    assert_eq!(card.stands, Some(text("Oat milk")));
    let change_id = card.change_id;
    assert!(page(&copy, &DeviceRefusedChangeUseMine { change_id }).await);
    assert!(shopping(&store)[0].lines.is_empty());

    // Both removed it: there is nothing to choose.
    refuse(&copy, serde_json::Value::Null, 4, None).await;
    assert!(cards(&copy).await.is_empty());
}

#[tokio::test]
async fn a_deleted_list_comes_back_with_its_lines_and_the_own_name() {
    let (copy, store, _dir) = device().await;
    stored(
        &copy,
        3,
        MILK,
        "list.item_changed",
        json!({ "list_id": "l1", "item_id": "milk", "ticked": true }),
    )
    .await;
    let rename = DeviceListRename {
        list_id: ListId("l1".into()),
        list_name: "Groceries".into(),
    };
    assert!(page(&copy, &rename).await);
    refuse(&copy, serde_json::Value::Null, 4, None).await;
    stored(&copy, 4, LIST, "list.deleted", json!({ "list_id": "l1" })).await;
    assert!(shopping(&store).is_empty());

    let change_id = cards(&copy).await.remove(0).change_id;
    assert!(page(&copy, &DeviceRefusedChangeUseMine { change_id }).await);
    let lists = shopping(&store);
    assert_eq!(lists.len(), 1);
    assert_eq!(lists[0].list_name, "Groceries");
    assert_eq!(lists[0].lines[0].item_text, "Milk");
    assert!(lists[0].lines[0].ticked);
}

#[tokio::test]
async fn a_list_made_private_leaves_only_the_own_value_on_a_card() {
    let moved = || json!({ "list_id": "l1", "to_log": { "person": "sam" } });
    // The card was there before Sam made the list private.
    let (copy, store, _dir) = device().await;
    milk_refused(&copy).await;
    stored(&copy, 4, LIST, "list.moved_out", moved()).await;
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.refusal, DeviceChangeRefusal::NotAllowed);
    assert_eq!(card.yours, text("Milk, 2 litres"));
    assert_eq!((card.stands, card.changed_first_by), (None, None));
    assert_eq!(store.refused_changes().unwrap()[0].0.standing, None);

    // The device knew that the list had left when the refusal came.
    let (copy, _store, _dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    stored(&copy, 3, LIST, "list.moved_out", moved()).await;
    refuse(&copy, serde_json::Value::Null, 3, None).await;
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.refusal, DeviceChangeRefusal::NotAllowed);
    assert!(!card.can_use_mine);
}

#[tokio::test]
async fn another_persons_list_is_not_written_to() {
    let (copy, store, _dir) = offline_copy();
    let theirs = StoredList {
        list_id: ListId("l2".into()),
        owner_person_id: Some(PersonId("sam".into())),
        created_by_person_id: Some(PersonId("sam".into())),
        list_name: "Plan".into(),
        list_kind: "note".into(),
        list_version: Version(1),
    };
    store
        .write_lists_if_current(store.reset_generation(), &[(theirs, vec![])], &[], &[])
        .unwrap();
    let list_id = ListId("l2".into());
    let rename = DeviceListRename {
        list_id: list_id.clone(),
        list_name: "Mine".into(),
    };
    assert!(!page(&copy, &rename).await);
    assert!(!page(&copy, &DeviceListDelete { list_id }).await);
    assert!(copy.sync.waiting().await.unwrap().is_empty());
}

#[tokio::test]
async fn refused_changes_go_with_the_sign_in() {
    let (copy, store, _dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    refuse(&copy, milk_is("Milk, 1 litre"), 3, None).await;
    assert!(store.has_refused_changes().unwrap());
    heem_core::ports::storage::SignInStore::forget(&*store)
        .await
        .unwrap();
    assert!(!store.has_refused_changes().unwrap());
}

/// The household devices that may say more: a list, and each device a switch.
#[tokio::test]
async fn use_mine_never_switches_on_a_household_device_the_person_left_alone() {
    let sam = LogId::Person(PersonId("sam".into()));
    let key = "setting/person/sam/household_devices_that_say_more";
    let devices = |devices: &[&str]| {
        serde_json::to_value(SettingChanged {
            owner: settings::SettingOwner::Person(PersonId("sam".into())),
            setting_key: settings::HOUSEHOLD_DEVICES_THAT_SAY_MORE.into(),
            value: json!(devices),
        })
        .unwrap()
    };
    let value = |devices: &[&str]| DeviceChangeValue::Setting {
        setting_value: json!(devices),
    };
    // The phone saw the kitchen and the study on. It switches the hall on and the
    // study off, while the laptop switched the kitchen off.
    let (copy, _store, _dir) = offline_copy();
    stored_in(
        &copy,
        sam.clone(),
        3,
        key,
        SETTING_CHANGED,
        devices(&["kitchen", "study"]),
    )
    .await;
    let phone_saves = |based_on: u64| Change {
        change: ChangeId("c".into()),
        log: sam.clone(),
        record_key: Some(key.into()),
        based_on: Some(Version(based_on)),
        creates_record: false,
        kind: SETTING_CHANGED.into(),
        data: devices(&["hall", "kitchen"]),
    };
    copy.sync.change(phone_saves(3)).await.unwrap();
    refuse(&copy, devices(&["study"]), 5, None).await;
    let card = cards(&copy).await.remove(0);
    assert_eq!(
        (card.yours, card.stands),
        (value(&["hall"]), Some(value(&["study"])))
    );

    // The laptop switches the attic on too, before the press: that stays.
    stored_in(
        &copy,
        sam.clone(),
        5,
        key,
        SETTING_CHANGED,
        devices(&["study"]),
    )
    .await;
    let newest = devices(&["attic", "study"]);
    stored_in(&copy, sam.clone(), 6, key, SETTING_CHANGED, newest).await;
    let waiting = use_mine(&copy).await;
    assert_eq!(waiting[0].data, devices(&["attic", "hall"]));

    // What the person saw is not known here: then nothing comes on by it.
    let (copy, _store, _dir) = offline_copy();
    copy.sync.change(phone_saves(3)).await.unwrap();
    refuse(&copy, devices(&["kitchen", "study"]), 5, None).await;
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.yours, value(&["kitchen"]));
}

#[tokio::test]
async fn a_refused_setting_shows_both_values_and_is_saved_again() {
    let (copy, _store, _dir) = offline_copy();
    let key = "setting/device/d1/density";
    let setting = |value: &str| {
        serde_json::to_value(SettingChanged {
            owner: settings::SettingOwner::Device(DeviceId("d1".into())),
            setting_key: "density".into(),
            value: json!(value),
        })
        .unwrap()
    };
    copy.sync
        .change(Change {
            change: ChangeId("c".into()),
            log: LogId::Household,
            record_key: Some(key.into()),
            based_on: Some(Version(0)),
            creates_record: false,
            kind: SETTING_CHANGED.into(),
            data: setting("roomy"),
        })
        .await
        .unwrap();
    refuse(&copy, setting("compact"), 4, None).await;
    let card = cards(&copy).await.remove(0);
    assert_eq!(card.setting_key.as_deref(), Some("density"));
    assert_eq!(
        card.setting_owner,
        Some(SettingOwner::Device {
            device: DeviceId("d1".into())
        })
    );
    let value = |value: &str| DeviceChangeValue::Setting {
        setting_value: json!(value),
    };
    assert_eq!(
        (card.yours, card.stands),
        (value("roomy"), Some(value("compact")))
    );
    let waiting = use_mine(&copy).await;
    assert_eq!(waiting[0].based_on, Some(Version(4)));
    assert_eq!(waiting[0].data, setting("roomy"));
}
