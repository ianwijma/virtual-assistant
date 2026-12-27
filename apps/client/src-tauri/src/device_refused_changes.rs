//! The changes the server refused, as the page shows them: the person's own value
//! beside the one that stands, and the choice between the two.
//!
//! Only a value the person wrote or chose, and a removal, wait for a choice. A
//! button press, such as a tick or a pause, does not: the record shows as it
//! stands.

use std::sync::Arc;

use heem_core::lists::events::{kind_name, parse_kind};
use heem_core::lists::view::{
    ViewList, add_item_change, change_item_change, change_list_kind_change, create_list_change,
    delete_list_change, remove_item_change, rename_list_change, with_based_on_log,
};
use heem_core::notifications::schedule::LocalCalendar;
use heem_core::ports::PortError;
use heem_core::settings::{SETTING_CHANGED, SettingChanged};
use heem_core::sync::SyncClient;
use heem_protocol::device_copy::{
    DeviceChangeRefusal, DeviceChangeValue, DeviceRefusedChange, DeviceRefusedRecordKind,
    DeviceTimerChange, DeviceTimerSet, DeviceTimerValue,
};
use heem_protocol::ids::{ChangeId, ListId, LogId, PersonId, TimerId, Version};
use heem_protocol::sync::Change;
use heem_protocol::timers::TimerSet;
use serde_json::{Value, json};

use crate::device_copy::{SETTING_CHANGE_PREFIX, owner_for_page};
use crate::device_list_writes::{Writer, log_of, new_change_id};
use crate::device_timer_writes;
use crate::refused_values::{Fields, Record, RecordHistory};
use crate::storage::DeviceStore;
use crate::storage::lists::{StoredList, StoredListItem};
use crate::storage::refused_changes::StoredRefusedChange;
use crate::system_calendar::{household_calendar, system_calendar};
use crate::timers::now;

/// These parts of a record, as the page reads them.
fn page_value(record: &Record, fields: &Fields) -> DeviceChangeValue {
    let text = |name: &str| fields.get(name).and_then(Value::as_str).map(str::to_owned);
    match record {
        Record::Line(..) => DeviceChangeValue::Text {
            text: text("item_text").unwrap_or_default(),
        },
        Record::List(_) => DeviceChangeValue::List {
            list_name: text("list_name"),
            list_kind: text("list_kind"),
        },
        Record::Timer(_) => DeviceChangeValue::Timer {
            timer: timer_value(fields),
        },
        Record::Setting(_) => DeviceChangeValue::Setting {
            setting_value: fields.get("value").cloned().unwrap_or(Value::Null),
        },
    }
}

fn timer_value(fields: &Fields) -> DeviceTimerValue {
    serde_json::from_value(Value::Object(fields.clone())).unwrap_or_default()
}

/// Whether the record was removed: when the change was refused, or since.
fn is_removed(stored: &StoredRefusedChange, history: &RecordHistory) -> bool {
    stored.standing.is_none()
        || stored
            .standing_version
            .is_some_and(|version| history.removed_after(version).is_some())
}

/// The owner and the key of a setting, from its record key.
fn setting_of(record_key: &str) -> Option<(heem_core::settings::SettingOwner, String)> {
    use heem_core::settings::SettingOwner;
    let mut words = record_key.split('/').skip(1);
    let owner = match words.next()? {
        "household" => SettingOwner::Household,
        "person" => SettingOwner::Person(PersonId(words.next()?.to_owned())),
        "device" => SettingOwner::Device(heem_protocol::ids::DeviceId(words.next()?.to_owned())),
        _ => return None,
    };
    Some((owner, words.collect::<Vec<_>>().join("/")))
}

/// The refused changes that wait for the person's choice, the newest first.
pub fn read(store: &Arc<DeviceStore>) -> Result<Vec<DeviceRefusedChange>, PortError> {
    let mut changes = Vec::new();
    for (stored, history) in store.refused_changes()? {
        let record = &history.record;
        let changed_first = stored.refusal == DeviceChangeRefusal::ChangedFirst;
        let removed = changed_first && is_removed(&stored, &history);
        if removed && stored.own.removed {
            // Both removed it: there is nothing to choose any more.
            store.forget_refused_change(&stored.change_id)?;
            continue;
        }
        let stands = changed_first.then(|| match &stored.standing {
            Some(standing) if !removed => {
                let mut shown = standing.clone();
                shown.retain(|name, _| stored.own.removed || stored.own.fields.contains_key(name));
                page_value(record, &shown)
            }
            _ => DeviceChangeValue::Removed,
        });
        let changed_first_by =
            stored
                .standing_version
                .and_then(|version| match history.removed_after(version) {
                    Some(event) => event.by.clone(),
                    None => history.author_of(version).flatten(),
                });
        let setting =
            setting_of(&stored.record_key).filter(|_| matches!(record, Record::Setting(_)));
        changes.push(DeviceRefusedChange {
            change_id: stored.change_id.clone(),
            refused_at: stored.refused_at,
            record_kind: match record {
                Record::List(_) => DeviceRefusedRecordKind::List,
                Record::Line(..) => DeviceRefusedRecordKind::ListItem,
                Record::Timer(_) => DeviceRefusedRecordKind::Timer,
                Record::Setting(_) => DeviceRefusedRecordKind::Setting,
            },
            record_name: stored.record_name.clone(),
            setting_owner: setting.as_ref().map(|(owner, _)| owner_for_page(owner)),
            setting_key: setting.map(|(_, key)| key),
            refusal: stored.refusal,
            yours: if stored.own.removed {
                DeviceChangeValue::Removed
            } else {
                page_value(record, &stored.own.fields)
            },
            stands,
            changed_first_by,
            can_use_mine: changed_first && can_use_mine(store, &stored, &history, removed)?,
        });
    }
    Ok(changes)
}

/// Whether the person's change can be made again: the record is still here, or
/// the device knows enough of it to make it again, and it takes the change.
fn can_use_mine(
    store: &Arc<DeviceStore>,
    stored: &StoredRefusedChange,
    history: &RecordHistory,
    removed: bool,
) -> Result<bool, PortError> {
    let holds_list = |list_id: &ListId| -> Result<bool, PortError> {
        Ok(store
            .stored_lists()?
            .iter()
            .any(|list| &list.list_id == list_id))
    };
    Ok(match &history.record {
        Record::Setting(_) => true,
        Record::Line(list, _) => holds_list(list)?,
        Record::List(_) if removed => history.deleted_list().is_some(),
        Record::List(list) => holds_list(list)?,
        Record::Timer(_) if removed => history.cancelled_timer().is_some(),
        Record::Timer(timer) if stored.own.removed => {
            use heem_core::timers::device::DeviceTimerStore;
            store
                .load_timers()?
                .iter()
                .any(|held| &held.timer_id.0 == timer)
        }
        Record::Timer(timer) => {
            takes_edit(store, stored, timer)? || done_countdown(stored, history).is_some()
        }
    })
}

/// Whether the timer takes the person's change as it is now.
fn takes_edit(
    store: &Arc<DeviceStore>,
    stored: &StoredRefusedChange,
    timer: &str,
) -> Result<bool, PortError> {
    let edit = own_timer_edit(stored, timer);
    Ok(has_part(&edit) && device_timer_writes::can_change(store, edit)?)
}

/// For a timer that does not take the person's change: the countdown that is done, when
/// the person had given it a length. Their choice then starts a new one.
fn done_countdown(stored: &StoredRefusedChange, history: &RecordHistory) -> Option<TimerSet> {
    own_timer(stored).duration_ms?;
    history.countdown()
}

/// The person's own value of a timer. A day that has passed since cannot be chosen
/// any more, so it is left out.
fn own_timer(stored: &StoredRefusedChange) -> DeviceTimerValue {
    let mut own = timer_value(&stored.own.fields);
    let today = system_calendar().local_date(now());
    own.due_date = own.due_date.filter(|day| *day >= today);
    own
}

fn own_timer_edit(stored: &StoredRefusedChange, timer: &str) -> DeviceTimerChange {
    let own = own_timer(stored);
    DeviceTimerChange {
        timer_id: TimerId(timer.to_owned()),
        label: own.label,
        duration_ms: own.duration_ms,
        minute_of_day: own.minute_of_day,
        due_date: own.due_date,
        repeat_days: own.repeat_days,
        ring_on: None,
        switched_on: None,
    }
}

fn has_part(edit: &DeviceTimerChange) -> bool {
    edit.label.is_some()
        || edit.duration_ms.is_some()
        || edit.minute_of_day.is_some()
        || edit.due_date.is_some()
        || edit.repeat_days.is_some()
}

/// Make the person's change again, with every part that waits, on top of what the
/// card showed. When someone changed that since, the change stays based on the
/// version the card showed: the server refuses it, and nothing is overwritten
/// unseen. The change and the end of the card are one transaction. True also when
/// the card was gone already, or when it now shows a newer value to choose from
/// (see [`list_again`]); false when the change could not be made.
pub async fn use_mine(
    store: &Arc<DeviceStore>,
    sync: &SyncClient,
    own_person: Option<PersonId>,
    change_id: &ChangeId,
) -> Result<bool, PortError> {
    let Some((stored, history)) = store
        .refused_changes()?
        .into_iter()
        .find(|(stored, _)| &stored.change_id == change_id)
    else {
        return Ok(true);
    };
    let Some(standing_version) = stored.standing_version else {
        return Ok(false);
    };
    let removed = is_removed(&stored, &history);
    if !can_use_mine(store, &stored, &history, removed)? {
        return Ok(false);
    }
    let base = stored.standing.as_ref().and_then(|standing| {
        history.base_for_choice(&stored.own, standing, standing_version, own_person.as_ref())
    });
    match &history.record {
        Record::Setting(record_key) => {
            let Some((owner, setting_key)) = setting_of(record_key) else {
                return Ok(false);
            };
            let changed = SettingChanged {
                owner,
                setting_key,
                value: history.setting_again(
                    &stored.own,
                    stored.standing.as_ref(),
                    standing_version,
                ),
            };
            // The new value takes the place of the refused one in the same write.
            sync.change(Change {
                change: ChangeId(format!("{SETTING_CHANGE_PREFIX}{}", uuid::Uuid::new_v4())),
                log: stored.log.clone(),
                record_key: Some(record_key.clone()),
                based_on: base
                    .or_else(|| history.newest_version())
                    .or(Some(standing_version)),
                creates_record: false,
                kind: SETTING_CHANGED.to_owned(),
                data: serde_json::to_value(changed).unwrap_or_default(),
            })
            .await?;
            Ok(true)
        }
        Record::Timer(timer) => timer_again(store, own_person, &stored, &history, timer, base),
        Record::List(list_id) | Record::Line(list_id, _) => {
            let writer = Writer {
                store,
                sync,
                own_person,
            };
            list_again(&writer, &stored, &history, list_id, base).await
        }
    }
}

/// The rows and the changes of one choice about a list. They are written in one
/// transaction, with the end of the card.
#[derive(Default)]
struct ListWrite {
    lists: Vec<(StoredList, Vec<StoredListItem>)>,
    deleted: Vec<ListId>,
    removed_items: Vec<(ListId, String)>,
    changes: Vec<Change>,
}

/// The parts of a list or a line as the device holds them. None: it is not there.
fn held_parts(
    writer: &Writer<'_>,
    record: &Record,
    list: &StoredList,
) -> Result<Option<(Fields, Version)>, PortError> {
    let (whole, version) = match record {
        Record::Line(list_id, item_id) => {
            let lines = writer.store.stored_list_items(list_id)?;
            let Some(line) = lines.into_iter().find(|line| &line.item_id == item_id) else {
                return Ok(None);
            };
            (json!({ "item_text": line.item_text }), line.item_version)
        }
        _ => (
            json!({ "list_name": list.list_name, "list_kind": list.list_kind }),
            list.list_version,
        ),
    };
    let parts = whole.as_object().map(|whole| record.fields_of(whole));
    Ok(parts.map(|parts| (parts, version)))
}

/// Make the person's change to a list or a line again. When the list moved to
/// another log since, the versions of the card say nothing there: a value that is
/// not the one on the card is shown on it first, and nothing is changed.
async fn list_again(
    writer: &Writer<'_>,
    stored: &StoredRefusedChange,
    history: &RecordHistory,
    list_id: &ListId,
    base: Option<Version>,
) -> Result<bool, PortError> {
    let generation = writer.store.reset_generation();
    let own_text = |name: &str| stored.own.fields.get(name).and_then(Value::as_str);
    let removed = is_removed(stored, history);
    let mut write = ListWrite::default();
    if removed && matches!(history.record, Record::List(_)) {
        let Some(list) = history.deleted_list() else {
            return Ok(false);
        };
        write_list_again(&mut write, writer, stored, list);
        return writer.store.write_lists_for_choice(
            generation,
            &write.lists,
            &write.deleted,
            &write.removed_items,
            &write.changes,
            &stored.change_id,
        );
    }
    let held = match history.record {
        Record::Line(..) => writer.list_with_lines_to_change(list_id)?,
        _ => writer.held_list(list_id)?,
    };
    let Some(list) = held else {
        return Ok(false);
    };
    let log = log_of(&list);
    if log != stored.log
        && !removed
        && let Some(standing) = &stored.standing
    {
        let held = held_parts(writer, &history.record, &list)?;
        let as_shown = held.as_ref().is_some_and(|(held, _)| {
            standing
                .iter()
                .filter(|(name, _)| {
                    stored.own.removed || stored.own.fields.contains_key(name.as_str())
                })
                .all(|(name, value)| held.get(name) == Some(value))
        });
        if !as_shown {
            let (standing, version) = match &held {
                Some((held, version)) => (Some(held), *version),
                None => (None, list.list_version),
            };
            writer
                .store
                .show_as_it_stands(&stored.change_id, &log, standing, version)?;
            return Ok(true);
        }
    }
    // The version of the card counts in the log the refused change was for.
    let base = base.filter(|_| log == stored.log);
    match &history.record {
        Record::Line(_, item_id) => {
            let held = writer.store.stored_list_items(list_id)?;
            let line = held.iter().find(|line| &line.item_id == item_id).cloned();
            match line.filter(|_| !removed) {
                Some(line) => {
                    let (based_on, on_change) = match base {
                        Some(version) => (version, None),
                        None => writer.item_base(list_id, &line).await?,
                    };
                    let base_log = writer.base_log(&list, based_on).await?;
                    let change = if stored.own.removed {
                        write.removed_items.push((list_id.clone(), item_id.clone()));
                        remove_item_change(
                            new_change_id(),
                            log,
                            list_id,
                            item_id,
                            based_on,
                            on_change,
                        )
                    } else {
                        let text = own_text("item_text").unwrap_or_default().to_owned();
                        let change = change_item_change(
                            new_change_id(),
                            log,
                            list_id,
                            item_id,
                            Some(&text),
                            None,
                            based_on,
                            on_change,
                        );
                        let line = StoredListItem {
                            item_text: text,
                            ..line
                        };
                        write.lists.push((list, vec![line]));
                        change
                    };
                    write.changes.push(with_based_on_log(change, base_log));
                }
                None if stored.own.removed => {}
                None => {
                    let text = own_text("item_text").unwrap_or_default();
                    let line = new_line(writer, text, false, next_position(&held));
                    write.changes.push(add_item_change(
                        new_change_id(),
                        log,
                        list_id,
                        &line.item_id,
                        text,
                    ));
                    write.lists.push((list, vec![line]));
                }
            }
        }
        _ => {
            let (based_on, on_change) = match base {
                Some(version) => (version, None),
                None => writer.list_base(&list).await?,
            };
            let base_log = writer.base_log(&list, based_on).await?;
            if stored.own.removed {
                let change = delete_list_change(new_change_id(), log, list_id, based_on, on_change);
                write.changes.push(with_based_on_log(change, base_log));
                write.deleted.push(list_id.clone());
            } else {
                let mut list = list;
                let mut on = (based_on, on_change);
                if let Some(name) = own_text("list_name") {
                    let id = new_change_id();
                    let change =
                        rename_list_change(id.clone(), log.clone(), list_id, name, on.0, on.1);
                    write
                        .changes
                        .push(with_based_on_log(change, base_log.clone()));
                    list.list_name = name.to_owned();
                    // The next part stands on this one.
                    on = (Version(0), Some(id));
                }
                if let Some(kind) = own_text("list_kind").and_then(parse_kind) {
                    let change =
                        change_list_kind_change(new_change_id(), log, list_id, kind, on.0, on.1);
                    let base_log = base_log.filter(|_| on.0 != Version(0));
                    write.changes.push(with_based_on_log(change, base_log));
                    list.list_kind = kind_name(kind).to_owned();
                }
                write.lists.push((list, Vec::new()));
            }
        }
    }
    writer.store.write_lists_for_choice(
        generation,
        &write.lists,
        &write.deleted,
        &write.removed_items,
        &write.changes,
        &stored.change_id,
    )
}

fn next_position(lines: &[StoredListItem]) -> u32 {
    lines
        .iter()
        .map(|line| line.position + 1)
        .max()
        .unwrap_or(0)
}

fn new_line(writer: &Writer<'_>, text: &str, ticked: bool, position: u32) -> StoredListItem {
    StoredListItem {
        item_id: uuid::Uuid::new_v4().to_string(),
        item_text: text.to_owned(),
        ticked,
        position,
        added_by_person_id: writer.own_person.clone(),
        added_at: now(),
        // The server gives it a version when it settles the add.
        item_version: Version(0),
    }
}

/// A deleted list, with its lines and the person's own change to it.
fn write_list_again(
    write: &mut ListWrite,
    writer: &Writer<'_>,
    stored: &StoredRefusedChange,
    list: ViewList,
) {
    let own = |name: &str| stored.own.fields.get(name).and_then(Value::as_str);
    let list_id = ListId(uuid::Uuid::new_v4().to_string());
    let name = own("list_name").unwrap_or(&list.name).to_owned();
    let kind = own("list_kind").and_then(parse_kind).unwrap_or(list.kind);
    let log = &stored.log;
    write.changes.push(create_list_change(
        new_change_id(),
        log.clone(),
        &list_id,
        &name,
        kind,
    ));
    let mut lines = Vec::new();
    for (item, position) in list.items.iter().zip(0u32..) {
        let line = new_line(writer, &item.text, item.ticked, position);
        let added = new_change_id();
        write.changes.push(add_item_change(
            added.clone(),
            log.clone(),
            &list_id,
            &line.item_id,
            &item.text,
        ));
        if item.ticked {
            write.changes.push(change_item_change(
                new_change_id(),
                log.clone(),
                &list_id,
                &line.item_id,
                None,
                Some(true),
                Version(0),
                Some(added),
            ));
        }
        lines.push(line);
    }
    let row = StoredList {
        list_id,
        owner_person_id: match log {
            LogId::Household => None,
            LogId::Person(person) => Some(person.clone()),
        },
        created_by_person_id: writer.own_person.clone(),
        list_name: name,
        list_kind: kind_name(kind).to_owned(),
        list_version: Version(0),
    };
    write.lists.push((row, lines));
}

fn timer_again(
    store: &Arc<DeviceStore>,
    own_person: Option<PersonId>,
    stored: &StoredRefusedChange,
    history: &RecordHistory,
    timer: &str,
    base: Option<Version>,
) -> Result<bool, PortError> {
    let timer_id = TimerId(timer.to_owned());
    if stored.own.removed {
        return device_timer_writes::cancel_again(store, &timer_id, base);
    }
    let removed = is_removed(stored, history);
    if !removed && takes_edit(store, stored, timer)? {
        let edit = own_timer_edit(stored, timer);
        return device_timer_writes::change_again(store, edit, base, &stored.change_id);
    }
    let own = own_timer(stored);
    let gone = if removed {
        history.cancelled_timer()
    } else {
        done_countdown(stored, history)
    };
    let Some(held) = gone else {
        return Ok(false);
    };
    // A day that has passed was the old timer's: the new one takes the next time.
    let today = household_calendar(store).local_date(now());
    let held_day = held.due_date.filter(|day| *day >= today);
    device_timer_writes::set_again(
        store,
        own_person,
        DeviceTimerSet {
            timer_kind: held.kind,
            label: own.label.unwrap_or(held.label),
            duration_ms: own.duration_ms.or(held.duration_ms),
            minute_of_day: own.minute_of_day.or(held.minute_of_day),
            due_date: own.due_date.or(held_day),
            repeat_days: own.repeat_days.unwrap_or(held.repeat_days),
            ring_on: held.ring_on,
        },
        &stored.change_id,
    )
}
