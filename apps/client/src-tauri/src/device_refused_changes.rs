//! The changes the server refused, as the page shows them: the person's own value
//! beside the one that stands, and the choice between the two.
//!
//! Only a value the person wrote or chose, and a removal, wait for a choice. A
//! button press, such as a tick or a pause, does not: the record shows as it
//! stands.

use std::sync::Arc;

use heem_core::lists::events::{
    LIST_CREATED, LIST_DELETED, LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_ITEM_REMOVED,
    LIST_KIND_CHANGED, LIST_RENAMED, kind_name,
};
use heem_core::lists::view::{ListView, ViewList};
use heem_core::ports::PortError;
use heem_core::settings::{SETTING_CHANGED, SettingChanged};
use heem_core::sync::SyncClient;
use heem_core::timers::sync::TimerView;
use heem_protocol::device_copy::{
    DeviceChangeRefusal, DeviceChangeValue, DeviceListCreate, DeviceListItemChange,
    DeviceRefusedChange, DeviceRefusedRecordKind, DeviceTimerChange, DeviceTimerSet,
    DeviceTimerValue,
};
use heem_protocol::ids::{ChangeId, ListId, PersonId, Seq, TimerId, Version};
use heem_protocol::sync::{Change, LogEvent};
use heem_protocol::timers::{TIMER_CANCELLED, TIMER_CHANGED, TIMER_SET, TimerSet};
use serde_json::Value;

use crate::device_copy::{SETTING_CHANGE_PREFIX, owner_for_page};
use crate::device_list_writes::Writer;
use crate::device_timer_writes;
use crate::storage::DeviceStore;
use crate::storage::refused_changes::StoredRefusedChange;
use crate::system_calendar::system_calendar;

/// The value of the person's own in a change. None for a change that holds none.
pub fn own_value(change: &Change) -> Option<DeviceChangeValue> {
    let text = |field: &str| {
        let text = change.data.get(field)?.as_str()?.to_owned();
        Some(DeviceChangeValue::Text { text })
    };
    match change.kind.as_str() {
        LIST_ITEM_ADDED | LIST_ITEM_CHANGED => text("item_text"),
        LIST_CREATED | LIST_RENAMED => text("list_name"),
        LIST_KIND_CHANGED => Some(DeviceChangeValue::ListKind {
            list_kind: change.data.get("list_kind")?.as_str()?.to_owned(),
        }),
        LIST_DELETED | LIST_ITEM_REMOVED | TIMER_CANCELLED => Some(DeviceChangeValue::Removed),
        TIMER_SET => Some(DeviceChangeValue::Timer {
            timer: timer_value(&change.data)?,
        }),
        TIMER_CHANGED => {
            let timer = timer_value(&change.data)?;
            let written = timer.label.is_some()
                || timer.duration_ms.is_some()
                || timer.minute_of_day.is_some()
                || timer.repeat_days.is_some();
            // The day is in every edit of an alarm, also when it is only switched.
            let day_chosen = timer.due_date.is_some()
                && change.data.get("switched_on").is_none_or(Value::is_null);
            (written || day_chosen).then_some(DeviceChangeValue::Timer { timer })
        }
        SETTING_CHANGED => Some(DeviceChangeValue::Setting {
            setting_value: change.data.get("value").cloned().unwrap_or(Value::Null),
        }),
        _ => None,
    }
}

/// The value that stands, in the same terms as the person's own. `standing` is
/// what the server told; None: the record was removed.
pub fn standing_value(own: &DeviceChangeValue, standing: Option<&Value>) -> DeviceChangeValue {
    let Some(standing) = standing else {
        return DeviceChangeValue::Removed;
    };
    let text = |field: &str| standing.get(field).and_then(Value::as_str);
    match own {
        DeviceChangeValue::Setting { .. } => DeviceChangeValue::Setting {
            setting_value: standing.get("value").cloned().unwrap_or(Value::Null),
        },
        DeviceChangeValue::ListKind { .. } => DeviceChangeValue::ListKind {
            list_kind: text("list_kind").unwrap_or_default().to_owned(),
        },
        DeviceChangeValue::Timer { timer } => {
            let stands = timer_value(standing).unwrap_or_default();
            DeviceChangeValue::Timer {
                timer: DeviceTimerValue {
                    label: stands.label.filter(|_| timer.label.is_some()),
                    duration_ms: stands.duration_ms.filter(|_| timer.duration_ms.is_some()),
                    minute_of_day: stands
                        .minute_of_day
                        .filter(|_| timer.minute_of_day.is_some()),
                    due_date: stands.due_date.filter(|_| timer.due_date.is_some()),
                    repeat_days: stands.repeat_days.filter(|_| timer.repeat_days.is_some()),
                },
            }
        }
        DeviceChangeValue::Text { .. } | DeviceChangeValue::Removed => {
            match text("item_text").or_else(|| text("list_name")) {
                Some(text) => DeviceChangeValue::Text {
                    text: text.to_owned(),
                },
                None => DeviceChangeValue::Timer {
                    timer: timer_value(standing).unwrap_or_default(),
                },
            }
        }
    }
}

fn timer_value(data: &Value) -> Option<DeviceTimerValue> {
    serde_json::from_value(data.clone()).ok()
}

/// The refused changes that wait for the person's choice, the newest first.
pub async fn read(
    store: &DeviceStore,
    sync: &SyncClient,
) -> Result<Vec<DeviceRefusedChange>, PortError> {
    let mut changes = Vec::new();
    for stored in store.refused_changes()? {
        let Some(yours) = own_value(&stored.change) else {
            continue;
        };
        let events = record_events(sync, &stored.change).await?;
        let changed_first = stored.refusal == DeviceChangeRefusal::ChangedFirst;
        let setting = (stored.change.kind == SETTING_CHANGED)
            .then(|| serde_json::from_value::<SettingChanged>(stored.change.data.clone()).ok())
            .flatten();
        changes.push(DeviceRefusedChange {
            change_id: stored.change.change.clone(),
            refused_at: stored.refused_at,
            record_kind: record_kind(&stored.change),
            record_name: known_name(&stored.change, &events),
            setting_owner: setting
                .as_ref()
                .map(|setting| owner_for_page(&setting.owner)),
            setting_key: setting.map(|setting| setting.setting_key),
            refusal: stored.refusal,
            stands: changed_first.then(|| standing_value(&yours, stored.standing.as_ref())),
            changed_first_by: changed_first
                .then(|| changed_by(&stored, &events))
                .flatten(),
            can_use_mine: changed_first && can_use_mine(store, &stored, &events)?,
            yours,
        });
    }
    Ok(changes)
}

/// Make the person's change again, based on the version that stood when it was
/// refused: a change made since is refused again, and not overwritten unseen.
/// False when it could not be made.
pub async fn use_mine(
    store: &Arc<DeviceStore>,
    sync: &SyncClient,
    own_person: Option<PersonId>,
    change_id: &ChangeId,
) -> Result<bool, PortError> {
    let Some(stored) = store
        .refused_changes()?
        .into_iter()
        .find(|stored| &stored.change.change == change_id)
    else {
        return Ok(false);
    };
    let events = record_events(sync, &stored.change).await?;
    if stored.refusal != DeviceChangeRefusal::ChangedFirst
        || !can_use_mine(store, &stored, &events)?
    {
        return Ok(false);
    }
    let made = match record_kind(&stored.change) {
        DeviceRefusedRecordKind::Setting => {
            sync.change(Change {
                change: ChangeId(format!("{SETTING_CHANGE_PREFIX}{}", uuid::Uuid::new_v4())),
                based_on: stored.standing_version,
                ..stored.change.clone()
            })
            .await?;
            true
        }
        DeviceRefusedRecordKind::Timer => timer_again(store, own_person, &stored, &events)?,
        DeviceRefusedRecordKind::List | DeviceRefusedRecordKind::ListItem => {
            let writer = Writer {
                store,
                sync,
                own_person,
                based_on: stored.standing_version,
            };
            list_again(&writer, &stored, &events).await?
        }
    };
    if made {
        // An edit of the record took its place already; a record made again did not.
        store.forget_refused_change(change_id)?;
    }
    Ok(made)
}

fn record_kind(change: &Change) -> DeviceRefusedRecordKind {
    if change.kind == SETTING_CHANGED {
        DeviceRefusedRecordKind::Setting
    } else if change.data.get("timer_id").is_some() {
        DeviceRefusedRecordKind::Timer
    } else if change.data.get("item_id").is_some() {
        DeviceRefusedRecordKind::ListItem
    } else {
        DeviceRefusedRecordKind::List
    }
}

/// The saved events about the record, and for a line about its list too.
async fn record_events(sync: &SyncClient, change: &Change) -> Result<Vec<LogEvent>, PortError> {
    let Some(record_key) = change.record_key.as_deref() else {
        return Ok(Vec::new());
    };
    let whole = record_key
        .split_once("/item:")
        .map_or(record_key, |(list, _)| list);
    let line = format!("{whole}/item:");
    let mut events = sync.events(&change.log, Seq(0)).await?;
    events.retain(|event| {
        event
            .record_key
            .as_deref()
            .is_some_and(|key| key == whole || key.starts_with(&line))
    });
    Ok(events)
}

fn field<'a>(change: &'a Change, name: &str) -> &'a str {
    change
        .data
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn list_of(change: &Change) -> ListId {
    ListId(field(change, "list_id").to_owned())
}

/// The name of the record at the version the person saw, so it never tells what
/// someone else made of it since. A record the person made has their own name.
fn known_name(change: &Change, events: &[LogEvent]) -> Option<String> {
    let Some(based_on) = change.based_on.filter(|version| *version > Version(0)) else {
        return match own_value(change)? {
            DeviceChangeValue::Text { text } => Some(text),
            DeviceChangeValue::Timer { timer } => timer.label.filter(|label| !label.is_empty()),
            _ => None,
        };
    };
    let seen = events
        .iter()
        .filter(|event| event.seq.0 <= based_on.0)
        .cloned();
    match record_kind(change) {
        DeviceRefusedRecordKind::Setting => None,
        DeviceRefusedRecordKind::Timer => TimerView::from_events(seen, &system_calendar())
            .timers()
            .iter()
            .find(|timer| timer.set.timer_id.0 == field(change, "timer_id"))
            .map(|timer| timer.set.label.clone())
            .filter(|label| !label.is_empty()),
        DeviceRefusedRecordKind::ListItem => ListView::from_events(seen)
            .item(&list_of(change), field(change, "item_id"))
            .map(|item| item.text.clone()),
        DeviceRefusedRecordKind::List => ListView::from_events(seen)
            .lists()
            .iter()
            .find(|list| list.id == list_of(change))
            .map(|list| list.name.clone()),
    }
}

/// Who made the version that stands. Known once its event has arrived.
fn changed_by(stored: &StoredRefusedChange, events: &[LogEvent]) -> Option<PersonId> {
    let version = stored.standing_version?;
    events
        .iter()
        .find(|event| event.seq.0 == version.0 && event.record_key == stored.change.record_key)
        .and_then(|event| event.by.clone())
}

/// The list as it was just before it was deleted. None when it was not deleted,
/// such as a list its owner made private.
fn deleted_list(change: &Change, events: &[LogEvent]) -> Option<ViewList> {
    let list_id = list_of(change);
    let deleted_at = events
        .iter()
        .rfind(|event| event.kind == LIST_DELETED && field_of(event, "list_id") == list_id.0)?
        .seq;
    ListView::from_events(
        events
            .iter()
            .filter(|event| event.seq < deleted_at)
            .cloned(),
    )
    .lists()
    .iter()
    .find(|list| list.id == list_id)
    .cloned()
}

/// The timer as it was just before it was cancelled. None when it was not.
fn cancelled_timer(change: &Change, events: &[LogEvent]) -> Option<TimerSet> {
    let timer_id = field(change, "timer_id");
    let cancelled_at = events
        .iter()
        .rfind(|event| event.kind == TIMER_CANCELLED && field_of(event, "timer_id") == timer_id)?
        .seq;
    TimerView::from_events(
        events
            .iter()
            .filter(|event| event.seq < cancelled_at)
            .cloned(),
        &system_calendar(),
    )
    .timers()
    .iter()
    .find(|timer| timer.set.timer_id.0 == timer_id)
    .map(|timer| timer.set.clone())
}

fn field_of<'a>(event: &'a LogEvent, name: &str) -> &'a str {
    event
        .data
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Whether the person's change can be made again: the record is still here, or
/// the device knows enough of it to make it again.
fn can_use_mine(
    store: &DeviceStore,
    stored: &StoredRefusedChange,
    events: &[LogEvent],
) -> Result<bool, PortError> {
    let change = &stored.change;
    let removed = stored.standing.is_none();
    let holds_list = || -> Result<bool, PortError> {
        let list_id = list_of(change);
        Ok(store
            .stored_lists()?
            .iter()
            .any(|list| list.list_id == list_id))
    };
    Ok(match record_kind(change) {
        DeviceRefusedRecordKind::Setting => true,
        DeviceRefusedRecordKind::ListItem => holds_list()?,
        DeviceRefusedRecordKind::List if removed => deleted_list(change, events).is_some(),
        DeviceRefusedRecordKind::List => holds_list()?,
        DeviceRefusedRecordKind::Timer if removed => cancelled_timer(change, events).is_some(),
        DeviceRefusedRecordKind::Timer => true,
    })
}

async fn list_again(
    writer: &Writer<'_>,
    stored: &StoredRefusedChange,
    events: &[LogEvent],
) -> Result<bool, PortError> {
    let change = &stored.change;
    let list_id = list_of(change);
    let removed = stored.standing.is_none();
    let item_id = field(change, "item_id");
    match (change.kind.as_str(), removed) {
        (LIST_ITEM_ADDED | LIST_ITEM_CHANGED, true) => {
            let new_item = uuid::Uuid::new_v4().to_string();
            writer.add_item(&list_id, &new_item, field(change, "item_text").to_owned())
        }
        (LIST_ITEM_ADDED | LIST_ITEM_CHANGED, false) => {
            writer
                .change_item(&DeviceListItemChange {
                    list_id,
                    item_id: item_id.to_owned(),
                    ticked: None,
                    item_text: Some(field(change, "item_text").to_owned()),
                })
                .await
        }
        (LIST_ITEM_REMOVED, _) => writer.remove_item(&list_id, item_id).await,
        (LIST_DELETED, _) => writer.delete(&list_id).await,
        (LIST_RENAMED | LIST_CREATED, false) => {
            writer
                .rename(&list_id, field(change, "list_name").to_owned())
                .await
        }
        (LIST_KIND_CHANGED, false) => {
            writer
                .change_kind(&list_id, field(change, "list_kind"))
                .await
        }
        (_, true) => {
            let Some(list) = deleted_list(change, events) else {
                return Ok(false);
            };
            make_list_again(writer, change, list).await
        }
        _ => Ok(false),
    }
}

/// Make a deleted list again, with its lines and the person's own change to it.
async fn make_list_again(
    writer: &Writer<'_>,
    change: &Change,
    list: ViewList,
) -> Result<bool, PortError> {
    let own = |name: &str, held: &str| match field(change, name) {
        "" => held.to_owned(),
        own => own.to_owned(),
    };
    let list_id = ListId(uuid::Uuid::new_v4().to_string());
    let made = writer.create(
        &list_id,
        DeviceListCreate {
            list_name: own("list_name", &list.name),
            list_kind: own("list_kind", kind_name(list.kind)),
            private: matches!(change.log, heem_protocol::ids::LogId::Person(_)),
        },
    )?;
    if !made {
        return Ok(false);
    }
    for item in list.items {
        let item_id = uuid::Uuid::new_v4().to_string();
        writer.add_item(&list_id, &item_id, item.text)?;
        if item.ticked {
            writer
                .change_item(&DeviceListItemChange {
                    list_id: list_id.clone(),
                    item_id,
                    ticked: Some(true),
                    item_text: None,
                })
                .await?;
        }
    }
    Ok(true)
}

fn timer_again(
    store: &Arc<DeviceStore>,
    own_person: Option<PersonId>,
    stored: &StoredRefusedChange,
    events: &[LogEvent],
) -> Result<bool, PortError> {
    let change = &stored.change;
    let timer_id = TimerId(field(change, "timer_id").to_owned());
    if change.kind == TIMER_CANCELLED {
        return device_timer_writes::cancel_again(store, &timer_id, stored.standing_version);
    }
    let Some(DeviceChangeValue::Timer { timer }) = own_value(change) else {
        return Ok(false);
    };
    if stored.standing.is_some() {
        return device_timer_writes::change_again(
            store,
            DeviceTimerChange {
                timer_id,
                label: timer.label,
                duration_ms: timer.duration_ms,
                minute_of_day: timer.minute_of_day,
                due_date: timer.due_date,
                repeat_days: timer.repeat_days,
                ring_on: None,
                switched_on: None,
            },
            stored.standing_version,
        );
    }
    let Some(held) = cancelled_timer(change, events) else {
        return Ok(false);
    };
    device_timer_writes::set_again(
        store,
        own_person,
        DeviceTimerSet {
            timer_kind: held.kind,
            label: timer.label.unwrap_or(held.label),
            duration_ms: timer.duration_ms.or(held.duration_ms),
            minute_of_day: timer.minute_of_day.or(held.minute_of_day),
            due_date: timer.due_date.or(held.due_date),
            repeat_days: timer.repeat_days.unwrap_or(held.repeat_days),
            ring_on: held.ring_on,
        },
    )
}
