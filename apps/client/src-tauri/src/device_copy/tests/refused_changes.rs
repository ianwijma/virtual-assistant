//! A change the server refuses is not lost: the person's own value is kept beside
//! the one that stands, until the person chooses.

use heem_protocol::device_copy::{
    DeviceChangeRefusal, DeviceChangeValue, DeviceListDelete, DeviceListItemChange,
    DeviceListItemRemove, DeviceListRename, DeviceListSaved, DeviceRefusedChange,
};
use heem_protocol::ids::ListId;
use heem_protocol::lists::HouseholdList;

use super::*;
use crate::storage::lists::StoredList;

const LIST: &str = "list:l1";
const MILK: &str = "list:l1/item:milk";

/// A device that holds the household's list "Shopping" with the line "Milk".
async fn device() -> (Arc<DeviceCopy>, Arc<DeviceStore>, tempfile::TempDir) {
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
    copy: &DeviceCopy,
    seq: u64,
    record_key: &str,
    kind: &str,
    data: serde_json::Value,
) {
    let events = Events {
        log: LogId::Household,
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
async fn page<M: Message>(copy: &DeviceCopy, message: &M) -> bool {
    let reply = copy
        .answer(&Envelope::new(MessageId(1), message).unwrap())
        .await
        .unwrap();
    let field = if reply.kind == DeviceListSaved::TYPE {
        "saved"
    } else {
        "settled"
    };
    reply.body[field].as_bool().unwrap()
}

async fn write_milk(copy: &DeviceCopy, text: Option<&str>, ticked: Option<bool>) {
    let change = DeviceListItemChange {
        list_id: ListId("l1".into()),
        item_id: "milk".into(),
        ticked,
        item_text: text.map(str::to_owned),
    };
    assert!(page(copy, &change).await);
}

/// The server refuses everything that waits, with this answer.
async fn refuse(copy: &DeviceCopy, current: serde_json::Value, version: u64, reason: Option<&str>) {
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

async fn cards(copy: &DeviceCopy) -> Vec<DeviceRefusedChange> {
    copy.sync_state().await.unwrap().refused_changes
}

fn text(text: &str) -> DeviceChangeValue {
    DeviceChangeValue::Text { text: text.into() }
}

fn milk_is(text: &str) -> serde_json::Value {
    json!({ "list_id": "l1", "item_id": "milk", "item_text": text, "ticked": false })
}

fn shopping(store: &DeviceStore) -> Vec<HouseholdList> {
    device_lists::read(store, None).unwrap().lists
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
    let copy = DeviceCopy::new(store.clone(), Arc::new(|| None));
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
    // A second tap does nothing.
    assert!(!page(&copy, &choice).await);
}

#[tokio::test]
async fn a_right_that_was_taken_away_shows_only_the_own_value() {
    let (copy, store, _dir) = device().await;
    write_milk(&copy, Some("Milk, 2 litres"), None).await;
    // Even a server that sends the other value along does not get it kept.
    refuse(&copy, milk_is("secret"), 9, Some(NOT_ALLOWED)).await;

    assert_eq!(store.refused_changes().unwrap()[0].standing, None);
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

    // Who wanted what stands already has nothing to choose.
    refuse(&copy, milk_is("Milk, 4 litres"), 5, None).await;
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
async fn a_list_that_went_out_of_sight_can_only_be_dismissed() {
    let (copy, _store, _dir) = device().await;
    let rename = DeviceListRename {
        list_id: ListId("l1".into()),
        list_name: "Groceries".into(),
    };
    assert!(page(&copy, &rename).await);
    // Sam made the list private: it left the household's log.
    refuse(&copy, serde_json::Value::Null, 3, None).await;
    stored(
        &copy,
        3,
        LIST,
        "list.moved_out",
        json!({ "list_id": "l1", "to_log": { "person": "sam" } }),
    )
    .await;
    assert!(!cards(&copy).await.remove(0).can_use_mine);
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

#[test]
fn only_a_chosen_value_of_a_timer_or_a_setting_waits_for_a_choice() {
    let own = |kind: &str, data| {
        device_refused_changes::own_value(&Change {
            change: ChangeId("c".into()),
            log: LogId::Household,
            record_key: Some("timer:t1".into()),
            based_on: Some(Version(1)),
            creates_record: false,
            kind: kind.into(),
            data,
        })
    };
    for (kind, data) in [
        (
            "timer.paused",
            json!({ "timer_id": "t1", "remaining_ms": 5 }),
        ),
        ("timer.stopped", json!({ "timer_id": "t1", "due_at": 5 })),
        (
            "timer.changed",
            json!({ "timer_id": "t1", "due_date": "2026-12-27", "switched_on": false }),
        ),
    ] {
        assert_eq!(own(kind, data), None, "{kind}");
    }
    let mine = own(
        "timer.changed",
        json!({ "timer_id": "t1", "minute_of_day": 420 }),
    )
    .unwrap();
    let stands = device_refused_changes::standing_value(
        &mine,
        Some(&json!({ "timer_id": "t1", "label": "Wake", "minute_of_day": 450 })),
    );
    // Only the part the change was about is shown of the timer that stands.
    let DeviceChangeValue::Timer { timer } = stands else {
        panic!("a timer stands");
    };
    assert_eq!((timer.minute_of_day, timer.label), (Some(450), None));
    assert_eq!(
        own("timer.cancelled", json!({ "timer_id": "t1" })),
        Some(DeviceChangeValue::Removed)
    );
    assert_eq!(
        own(SETTING_CHANGED, json!({ "value": "roomy" })),
        Some(DeviceChangeValue::Setting {
            setting_value: json!("roomy")
        })
    );
}
