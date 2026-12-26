//! What a refused change is about: its record, the parts the person wrote or
//! chose, and what the device's saved events say about the record.

use std::collections::BTreeSet;

use heem_core::lists::events::{
    LIST_CREATED, LIST_DELETED, LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_ITEM_REMOVED,
    LIST_KIND_CHANGED, LIST_MOVED_IN, LIST_MOVED_OUT, LIST_RENAMED, ListMovedOut, item_key,
    kind_name, list_key,
};
use heem_core::lists::view::{ListView, ViewList};
use heem_core::settings::{HOUSEHOLD_DEVICES_THAT_SAY_MORE, SETTING_CHANGED};
use heem_core::timers::sync::TimerView;
use heem_protocol::ids::{ListId, LogId, PersonId, Version};
use heem_protocol::sync::{Change, LogEvent};
use heem_protocol::timers::{TIMER_CANCELLED, TIMER_CHANGED, TIMER_SET, TimerKind, TimerSet};
use serde_json::{Map, Value, json};

use crate::system_calendar::system_calendar;

/// Values by field name, as the events hold them.
pub type Fields = Map<String, Value>;

/// The record a change is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Record {
    List(ListId),
    Line(ListId, String),
    Timer(String),
    /// The record key of a setting.
    Setting(String),
}

impl Record {
    /// The record with this key. None for a kind whose changes are never kept.
    pub fn of_key(key: &str) -> Option<Self> {
        if let Some(rest) = key.strip_prefix("list:") {
            return Some(match rest.split_once("/item:") {
                Some((list, item)) => Self::Line(ListId(list.into()), item.into()),
                None => Self::List(ListId(rest.into())),
            });
        }
        if let Some(timer) = key.strip_prefix("timer:") {
            return Some(Self::Timer(timer.into()));
        }
        key.starts_with("setting/")
            .then(|| Self::Setting(key.into()))
    }

    pub fn key(&self) -> String {
        match self {
            Self::List(list) => list_key(list),
            Self::Line(list, item) => item_key(list, item),
            Self::Timer(timer) => format!("timer:{timer}"),
            Self::Setting(key) => key.clone(),
        }
    }

    /// The keys that tell the record's history: its own, or its list's, and the
    /// range the keys of that list's lines are in (from, and up to).
    pub fn key_range(&self) -> (String, String, String) {
        match self {
            Self::List(list) | Self::Line(list, _) => {
                let whole = list_key(list);
                // ';' follows ':', so the range holds every line and nothing else.
                (
                    whole.clone(),
                    format!("{whole}/item:"),
                    format!("{whole}/item;"),
                )
            }
            _ => (self.key(), String::new(), String::new()),
        }
    }

    /// The fields that hold what a person writes or chooses.
    fn parts(&self) -> &'static [&'static str] {
        match self {
            Self::List(_) => &["list_name", "list_kind"],
            Self::Line(..) => &["item_text"],
            Self::Timer(_) => &[
                "label",
                "duration_ms",
                "minute_of_day",
                "due_date",
                "repeat_days",
            ],
            Self::Setting(_) => &["value"],
        }
    }

    /// The parts among these fields.
    pub fn fields_of(&self, fields: &Fields) -> Fields {
        self.parts()
            .iter()
            .filter_map(|name| Some(((*name).to_owned(), fields.get(*name)?.clone())))
            // A setting may stand at null; an absent part of a timer is null too.
            .filter(|(_, value)| !value.is_null() || matches!(self, Self::Setting(_)))
            .collect()
    }
}

/// The devices in a value that is a list of them. Null stands for none.
fn devices_in(value: Option<&Value>) -> BTreeSet<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|device| device.as_str().map(str::to_owned))
        .collect()
}

/// The switches that differ between two lists of devices, set the same way on a third:
/// what is only in `to` comes on, what is only in `from` goes off, and every other
/// device stays as it is in `onto`.
fn switches_again(from: Option<&Value>, to: Option<&Value>, onto: Option<&Value>) -> Value {
    let (from, to) = (devices_in(from), devices_in(to));
    let mut devices = devices_in(onto);
    devices.extend(to.difference(&from).cloned());
    devices.retain(|device| to.contains(device) || !from.contains(device));
    json!(devices)
}

/// What the person wanted: the record gone, or these values for its parts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnValue {
    pub removed: bool,
    pub fields: Fields,
}

impl OwnValue {
    /// The person's own value in a change. None for a change that holds none,
    /// such as a tick or a pause.
    pub fn of(change: &Change, history: &RecordHistory) -> Option<Self> {
        match change.kind.as_str() {
            LIST_DELETED | LIST_ITEM_REMOVED | TIMER_CANCELLED => {
                return Some(Self {
                    removed: true,
                    fields: Fields::new(),
                });
            }
            LIST_ITEM_ADDED | LIST_ITEM_CHANGED | LIST_CREATED | LIST_RENAMED
            | LIST_KIND_CHANGED | TIMER_SET | TIMER_CHANGED | SETTING_CHANGED => {}
            _ => return None,
        }
        let mut fields = history.record.fields_of(change.data.as_object()?);
        if change.kind == TIMER_CHANGED {
            // Every edit of an alarm carries its day. It is chosen only when it is
            // another than the person saw.
            let seen = history.timer_at(history.version_seen_by(change));
            let seen_day = seen.and_then(|set| set.due_date).map(|day| json!(day));
            if fields.get("due_date") == seen_day.as_ref() {
                fields.remove("due_date");
            }
        }
        (!fields.is_empty()).then_some(Self {
            removed: false,
            fields,
        })
    }

    /// This value over an earlier one of the same record: the newest of each part.
    pub fn over(self, earlier: Option<Self>) -> Self {
        let Some(mut merged) = earlier.filter(|_| !self.removed) else {
            return self;
        };
        merged.removed = false;
        merged.fields.extend(self.fields);
        merged
    }
}

/// The device's saved events of a record, in log order. For a line they hold
/// its list's events too.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordHistory {
    pub record: Record,
    pub events: Vec<LogEvent>,
}

impl RecordHistory {
    /// The events about the record itself.
    fn own_events(&self) -> impl DoubleEndedIterator<Item = &LogEvent> {
        let key = self.record.key();
        self.events
            .iter()
            .filter(move |event| event.record_key.as_deref() == Some(key.as_str()))
    }

    fn up_to(&self, version: Version) -> impl Iterator<Item = LogEvent> {
        self.events
            .iter()
            .filter(move |event| event.seq.0 <= version.0)
            .cloned()
    }

    /// The last version the person saw when they made a change. An edit on top of
    /// a change of their own that waited names none: then it is the last one held.
    fn version_seen_by(&self, change: &Change) -> Version {
        change
            .based_on
            .filter(|version| *version > Version(0))
            .unwrap_or(Version(u64::MAX))
    }

    fn list_at(&self, version: Version) -> Option<ViewList> {
        let (Record::List(list_id) | Record::Line(list_id, _)) = &self.record else {
            return None;
        };
        ListView::from_events(self.up_to(version))
            .lists()
            .iter()
            .find(|list| &list.id == list_id)
            .cloned()
    }

    fn timer_at(&self, version: Version) -> Option<TimerSet> {
        let Record::Timer(timer_id) = &self.record else {
            return None;
        };
        TimerView::from_events(self.up_to(version), &system_calendar())
            .timers()
            .iter()
            .find(|timer| &timer.set.timer_id.0 == timer_id)
            .map(|timer| timer.set.clone())
    }

    /// The parts of the record as they were at a version. None: it was not there.
    fn fields_at(&self, version: Version) -> Option<Fields> {
        let whole = match &self.record {
            Record::List(_) => {
                let list = self.list_at(version)?;
                json!({ "list_name": list.name, "list_kind": kind_name(list.kind) })
            }
            Record::Line(_, item) => {
                let list = self.list_at(version)?;
                let line = list.items.iter().find(|line| &line.id == item)?;
                json!({ "item_text": line.text })
            }
            Record::Timer(_) => serde_json::to_value(self.timer_at(version)?).ok()?,
            Record::Setting(_) => self
                .own_events()
                .rfind(|event| event.seq.0 <= version.0)?
                .data
                .clone(),
        };
        Some(self.record.fields_of(whole.as_object()?))
    }

    /// Whether the record is the list of household devices that may say more of the
    /// person's notifications. It is a switch per device: a refused change of it is only
    /// ever the switches the person changed, so it never opens a device they left alone.
    fn is_say_more(&self) -> bool {
        matches!(&self.record, Record::Setting(key)
            if key.rsplit('/').next() == Some(HOUSEHOLD_DEVICES_THAT_SAY_MORE))
    }

    /// Put the switches the person changed on top of the list that stands, in place of
    /// their whole list. Any other record is left as it is.
    pub fn keep_own_switches(&self, change: &Change, own: &mut OwnValue, standing: &Fields) {
        if !self.is_say_more() {
            return;
        }
        let Some(mine) = own.fields.get("value") else {
            return;
        };
        let stands = standing.get("value");
        let merged = match change.based_on.filter(|version| *version > Version(0)) {
            // The person saw no value: every device was off.
            None => switches_again(None, Some(mine), stands),
            Some(seen) => match self.fields_at(seen) {
                Some(seen) => switches_again(seen.get("value"), Some(mine), stands),
                // Not known what they saw: then no device comes on by it.
                None => json!(
                    devices_in(stands)
                        .intersection(&devices_in(Some(mine)))
                        .collect::<Vec<_>>()
                ),
            },
        };
        own.fields.insert("value".to_owned(), merged);
    }

    /// The person's own value of a setting, to save again over the newest value the
    /// device holds. `standing` is what the card showed, at this version.
    pub fn setting_again(
        &self,
        own: &OwnValue,
        standing: Option<&Fields>,
        version: Version,
    ) -> Value {
        let mine = own.fields.get("value");
        if !self.is_say_more() {
            return mine.cloned().unwrap_or(Value::Null);
        }
        let shown = standing.and_then(|standing| standing.get("value"));
        // What the card showed may not have arrived here as an event yet.
        let newest = self
            .newest_version()
            .filter(|newest| *newest >= version)
            .and_then(|newest| self.fields_at(newest));
        let onto = newest.as_ref().map_or(shown, |newest| newest.get("value"));
        switches_again(shown, mine, onto)
    }

    /// The name of the record as the person knew it when they made this change:
    /// never what someone else made of it since. A record the person made has
    /// their own name. `standing` is the version that was first.
    pub fn name_seen_by(&self, change: &Change, standing: Option<Version>) -> Option<String> {
        let before = standing.map_or(u64::MAX, |version| version.0.saturating_sub(1));
        let seen = Version(self.version_seen_by(change).0.min(before));
        let fields = self
            .fields_at(seen)
            .or_else(|| Some(self.record.fields_of(change.data.as_object()?)))?;
        ["item_text", "list_name", "label"]
            .iter()
            .find_map(|name| fields.get(*name)?.as_str())
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
    }

    /// Who made the version, and whether its event has arrived.
    pub fn author_of(&self, version: Version) -> Option<Option<PersonId>> {
        self.own_events()
            .find(|event| event.seq.0 == version.0)
            .map(|event| event.by.clone())
    }

    /// The event that removed the record after a version, or removed its list.
    pub fn removed_after(&self, version: Version) -> Option<&LogEvent> {
        self.events.iter().rfind(|event| {
            let own = event.record_key.as_deref() == Some(self.record.key().as_str());
            event.seq.0 > version.0
                && (event.kind == LIST_DELETED
                    || (own && [LIST_ITEM_REMOVED, TIMER_CANCELLED].contains(&event.kind.as_str())))
        })
    }

    /// The version to base the person's choice on, for a card that showed
    /// `standing` at `version`. None: the newest the device holds, as nobody else
    /// changed what the card showed. Otherwise the version of the card, so that
    /// the server refuses it and the person sees the newer value first.
    pub fn base_for_choice(
        &self,
        own: &OwnValue,
        standing: &Fields,
        version: Version,
        own_person: Option<&PersonId>,
    ) -> Option<Version> {
        if self.author_of(version).is_none() {
            // The version that stands has not arrived yet.
            return Some(version);
        }
        let mut later = self
            .own_events()
            .filter(|event| event.seq.0 > version.0)
            .peekable();
        if own_person.is_some() && later.all(|event| event.by.as_ref() == own_person) {
            return None;
        }
        let held = self.fields_at(Version(u64::MAX))?;
        let same = |name: &&str| held.get(*name) == standing.get(*name);
        let shown = self.record.parts();
        let unseen = shown
            .iter()
            .filter(|name| own.removed || own.fields.contains_key(**name))
            .any(|name| !same(name));
        unseen.then_some(version)
    }

    /// The newest version of the record the device holds.
    pub fn newest_version(&self) -> Option<Version> {
        self.own_events()
            .next_back()
            .map(|event| Version(event.seq.0))
    }

    /// The list as it was just before it was deleted. None when it was not
    /// deleted.
    pub fn deleted_list(&self) -> Option<ViewList> {
        let deleted = self
            .events
            .iter()
            .rfind(|event| event.kind == LIST_DELETED)?;
        self.list_at(Version(deleted.seq.0.saturating_sub(1)))
    }

    /// The timer as it was just before it was cancelled. None when it was not.
    pub fn cancelled_timer(&self) -> Option<TimerSet> {
        let cancelled = self
            .events
            .iter()
            .rfind(|event| event.kind == TIMER_CANCELLED)?;
        self.timer_at(Version(cancelled.seq.0.saturating_sub(1)))
    }

    /// The countdown as it was last set, also when it is done. None for an alarm or a
    /// reminder, and when it was cancelled.
    pub fn countdown(&self) -> Option<TimerSet> {
        self.timer_at(Version(u64::MAX))
            .filter(|timer| timer.kind == TimerKind::Timer)
    }

    /// Whether the record's list left for a log this person does not follow.
    pub fn out_of_sight(&self, own_person: Option<&PersonId>) -> bool {
        self.events
            .iter()
            .rfind(|event| [LIST_MOVED_OUT, LIST_MOVED_IN].contains(&event.kind.as_str()))
            .filter(|event| event.kind == LIST_MOVED_OUT)
            .and_then(|event| serde_json::from_value::<ListMovedOut>(event.data.clone()).ok())
            .is_some_and(|moved| match moved.to_log {
                LogId::Household => false,
                LogId::Person(person) => Some(&person) != own_person,
            })
    }
}
