//! The settings service: permission, the event log, the stored values and the audit log.

use std::sync::{Arc, OnceLock};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::ports::permission::{Actor, Role};
use heem_core::settings::{
    ACCENT, COMFORT_KEYS, CONVERSATION_MODE, GLANCE_BAR_LISTS, HOUSEHOLD_ADDRESS,
    HOUSEHOLD_DEVICES_THAT_SAY_MORE, LAST_PICKED_ASSISTANT_ID, SETTING_CHANGED, SettingChanged,
    SettingOwner, definition, record_key,
};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Version};
use serde_json::Value;
use tokio::sync::watch;

use super::store::SqliteSettingStore;
use crate::audit::{SettingChangeEntry, SqliteAuditLog, record_in};
use crate::bootstrap::{
    HOUSEHOLD_TIME_ZONE_SETTING, TIME_ZONE_FROM_DEVICE_SETTING, is_known_time_zone,
};
use crate::db::Database;
use crate::db::devices::{DeviceAccess, Devices};
use crate::db::event_log::append_in;
use crate::identity::secrets::new_id;

/// Which log carries the settings of a device: its owner's.
pub trait DeviceOwners: Send + Sync {
    /// The person's log for a personal device, the household's for a household
    /// device. None for a device that is not known.
    fn log_of(&self, device: &DeviceId) -> Option<LogId>;
}

/// [`DeviceOwners`] from what each device may follow.
pub struct DeviceAccessOwners {
    devices: Arc<dyn Devices>,
}

impl DeviceAccessOwners {
    /// Owners read from `devices`.
    pub fn new(devices: Arc<dyn Devices>) -> Self {
        Self { devices }
    }
}

impl DeviceOwners for DeviceAccessOwners {
    fn log_of(&self, device: &DeviceId) -> Option<LogId> {
        match self.devices.access(device).ok()?? {
            DeviceAccess::Household => Some(LogId::Household),
            DeviceAccess::Personal(person) => Some(LogId::Person(person)),
        }
    }
}

/// One setting to save.
#[derive(Clone, Debug)]
pub struct SettingWrite {
    /// The id of the change, so a resend is recognised.
    pub change: ChangeId,
    /// Whose value.
    pub owner: SettingOwner,
    /// Which setting.
    pub setting_key: String,
    /// The new value.
    pub value: Value,
    /// The version the client saw. None when it saw no value.
    pub based_on: Option<Version>,
}

/// A write refused because the value is newer than the write was based on.
#[derive(Clone, Debug, PartialEq)]
pub struct RefusedSetting {
    /// The change that was refused.
    pub change: ChangeId,
    /// What the record is now: the data of its latest event.
    pub current: Option<Value>,
    /// The version now.
    pub version: Version,
}

/// What happened to a batch. Each write is judged on its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaveOutcome {
    /// The writes that were stored, with the position they got.
    pub applied: Vec<(ChangeId, Seq)>,
    /// The writes that were stale.
    pub refused: Vec<RefusedSetting>,
    /// The writes the actor may not make.
    pub denied: Vec<ChangeId>,
    /// The writes whose setting or value does not fit the catalogue.
    pub invalid: Vec<InvalidSetting>,
}

/// A write refused because the setting is unknown or the value does not fit it.
#[derive(Clone, Debug, PartialEq)]
pub struct InvalidSetting {
    /// The change that was refused.
    pub change: ChangeId,
    /// Why, as a short sentence.
    pub reason: String,
}

/// An undo that was done.
#[derive(Clone, Debug, PartialEq)]
pub struct UndoOutcome {
    /// The audit entry of the undo.
    pub setting_change_id: i64,
    /// Where the undo went in the log.
    pub seq: Seq,
}

/// Why an undo did not happen.
#[derive(Debug)]
pub enum UndoError {
    /// There is no such entry.
    NotFound,
    /// The actor may not undo it.
    Denied,
    /// The entry cannot be undone, and why.
    NotUndoable(String),
    /// The database or the log failed.
    Port(PortError),
}

impl From<PortError> for UndoError {
    fn from(error: PortError) -> Self {
        UndoError::Port(error)
    }
}

/// Saves settings and undoes changes.
pub struct SettingsService {
    values: SqliteSettingStore,
    audit: SqliteAuditLog,
    event_log: Arc<dyn EventLog>,
    clock: Arc<dyn Clock>,
    device_owners: Arc<dyn DeviceOwners>,
    /// How many times a household setting was written. It changes after each
    /// committed household write, so another part can follow it.
    household_settings_written: watch::Sender<u64>,
    /// Told which person changed the household devices that may say more.
    say_more_listener: OnceLock<SayMoreListener>,
    /// Moves the household to a new time zone.
    zone_changer: OnceLock<ZoneChanger>,
    /// Held during one write, from its check to its stored value: the log and the
    /// values never end up with a different last write.
    writing: tokio::sync::Mutex<()>,
}

/// Writes the setting of a new time zone in the transaction it is given. `false`: the
/// log did not take it, so nothing may be stored.
pub type ZoneWrite<'a> = &'a mut dyn FnMut(&rusqlite::Transaction<'_>) -> rusqlite::Result<bool>;

/// Moves the household to the zone with this name, with the write of the setting.
type ZoneChanger =
    Box<dyn Fn(Option<&str>, ZoneWrite<'_>) -> Result<bool, PortError> + Send + Sync>;

/// Told the person whose household devices that may say more were written.
type SayMoreListener = Box<dyn Fn(&PersonId) + Send + Sync>;

impl SettingsService {
    /// A service over the database and the event log.
    pub fn new(
        db: Database,
        event_log: Arc<dyn EventLog>,
        clock: Arc<dyn Clock>,
        device_owners: Arc<dyn DeviceOwners>,
    ) -> Self {
        Self {
            values: SqliteSettingStore::new(db.clone()),
            audit: SqliteAuditLog::new(db),
            event_log,
            clock,
            device_owners,
            household_settings_written: watch::Sender::new(0),
            say_more_listener: OnceLock::new(),
            zone_changer: OnceLock::new(),
            writing: tokio::sync::Mutex::new(()),
        }
    }

    /// Say who moves the household to a new time zone, whichever way it is written. They
    /// are given its name and the write of the setting, which goes in their transaction
    /// and says with `false` that nothing may be stored. Set once.
    pub fn change_time_zone_with(
        &self,
        change: impl Fn(Option<&str>, ZoneWrite<'_>) -> Result<bool, PortError> + Send + Sync + 'static,
    ) {
        if self.zone_changer.set(Box::new(change)).is_err() {
            tracing::warn!("who changes the time zone was already set");
        }
    }

    /// Store a new time zone: its event, its value with whether a device named it, and
    /// the audit entry, with the alarms that move, all or nothing. It is in use when
    /// this returns. Gives what the log said and the audit entry's id.
    fn store_time_zone(
        &self,
        event: &NewEvent,
        from_device: bool,
        entry: &SettingChangeEntry,
    ) -> Result<(Appended, i64), PortError> {
        let name = entry.new_value.as_str();
        let at = self.clock.now();
        let mut stored = None;
        let mut write = |transaction: &rusqlite::Transaction<'_>| {
            let appended = append_in(transaction, &LogId::Household, at, event)?;
            let is_new = matches!(appended, Appended::Stored(_));
            let mut audit_id = 0;
            if is_new {
                SqliteSettingStore::put_time_zone_in(transaction, name, from_device)?;
                audit_id = record_in(transaction, entry)?;
            }
            stored = Some((appended, audit_id));
            Ok(is_new)
        };
        match self.zone_changer.get() {
            Some(change) => change(name, &mut write)?,
            None => self.values.in_transaction(&mut write)?,
        };
        stored.ok_or_else(|| PortError::other("the time zone was not written"))
    }

    /// Give a household without a time zone that of a device. One that has a zone keeps
    /// it: whether there is one is checked and written as one step.
    pub async fn fill_household_time_zone(
        &self,
        changed_by: Option<&PersonId>,
        changed_from_device: Option<&DeviceId>,
        time_zone: &str,
    ) -> Result<bool, PortError> {
        let _one_at_a_time = self.writing.lock().await;
        let owner = SettingOwner::Household;
        if self
            .values
            .value(&owner, HOUSEHOLD_TIME_ZONE_SETTING)?
            .is_some()
        {
            return Ok(false);
        }
        let write = SettingWrite {
            change: ChangeId(new_id()),
            owner,
            setting_key: HOUSEHOLD_TIME_ZONE_SETTING.to_owned(),
            value: time_zone.into(),
            based_on: None,
        };
        let mut outcome = SaveOutcome::default();
        self.store_one(
            changed_by,
            changed_from_device,
            &LogId::Household,
            write,
            true,
            &mut outcome,
        )
        .await?;
        Ok(!outcome.applied.is_empty())
    }

    /// Say who is told when a person changed which household devices may say more, by
    /// any path (a save, a device's sync, an undo). Set once.
    pub fn on_say_more_written(&self, listener: impl Fn(&PersonId) + Send + Sync + 'static) {
        if self.say_more_listener.set(Box::new(listener)).is_err() {
            tracing::warn!("the listener for what household devices may say was already set");
        }
    }

    fn note_say_more(&self, owner: &SettingOwner, setting_key: &str) {
        if setting_key == HOUSEHOLD_DEVICES_THAT_SAY_MORE
            && let SettingOwner::Person(person) = owner
        {
            self.tell_say_more(person);
        }
    }

    /// Tell the listener that what household devices may say of a person is another now,
    /// also without a write: the person was removed, or is back.
    pub fn tell_say_more(&self, person: &PersonId) {
        if let Some(listener) = self.say_more_listener.get() {
            listener(person);
        }
    }

    /// Follow the household's settings: the receiver sees a change after each
    /// committed write of a household setting, by any path (a save, a device's
    /// sync, an undo).
    pub fn household_settings_written(&self) -> watch::Receiver<u64> {
        self.household_settings_written.subscribe()
    }

    /// Tell the followers that a value of this owner was written.
    pub fn note_written(&self, owner: &SettingOwner) {
        if matches!(owner, SettingOwner::Household) {
            self.household_settings_written
                .send_modify(|count| *count = count.wrapping_add(1));
        }
    }

    /// The audit log, for listing.
    pub fn audit(&self) -> &SqliteAuditLog {
        &self.audit
    }

    /// The stored values.
    pub fn values(&self) -> &SqliteSettingStore {
        &self.values
    }

    fn is_admin(actor: &Actor) -> bool {
        actor.role == Some(Role::Admin)
    }

    /// The log a value goes to, when the actor may change it.
    ///
    /// On a household device an admin may change everything. Anyone on the device itself
    /// may change its comfort keys and pick its assistant, and any identified person its
    /// glance bar lists. While an admin's confirmation holds there (`admin_confirmed`), its
    /// accent too.
    fn log_if_allowed(
        &self,
        actor: &Actor,
        owner: &SettingOwner,
        setting_key: &str,
        admin_confirmed: bool,
    ) -> Option<LogId> {
        // A wallpaper gallery follows the wallpapers' own rule, for a sync write too.
        if setting_key == "wallpaper_gallery_id" {
            let log = match owner {
                SettingOwner::Household => Some(LogId::Household),
                SettingOwner::Device(device) => self.device_owners.log_of(device),
                SettingOwner::Person(_) => None,
            }?;
            let household = log == LogId::Household;
            return crate::wallpapers::may_assign(actor, owner, household).then_some(log);
        }
        // Fixed by the set-up, which saves it with `save_in_setup`: nobody writes
        // or undoes it otherwise.
        if setting_key == HOUSEHOLD_ADDRESS {
            return None;
        }
        match owner {
            SettingOwner::Household => Self::is_admin(actor).then_some(LogId::Household),
            // What a shared device may say of a person is theirs alone to allow.
            SettingOwner::Person(person) => ((Self::is_admin(actor)
                && setting_key != HOUSEHOLD_DEVICES_THAT_SAY_MORE)
                || actor.person.as_ref() == Some(person))
            .then(|| LogId::Person(person.clone())),
            SettingOwner::Device(device) => match self.device_owners.log_of(device)? {
                // A personal device: the person it belongs to, and an admin. Whether it
                // listens on without the wake word is for its person alone.
                LogId::Person(person) => ((Self::is_admin(actor)
                    && setting_key != CONVERSATION_MODE)
                    || actor.person.as_ref() == Some(&person))
                .then_some(LogId::Person(person)),
                // A household device: an admin, or the open keys below.
                log => {
                    let at_the_device = &actor.device == device;
                    let open = (at_the_device && COMFORT_KEYS.contains(&setting_key))
                        || (at_the_device && setting_key == LAST_PICKED_ASSISTANT_ID)
                        || (at_the_device && admin_confirmed && setting_key == ACCENT)
                        || (setting_key == GLANCE_BAR_LISTS && actor.person.is_some());
                    (Self::is_admin(actor) || open).then_some(log)
                }
            },
        }
    }

    /// Clear a setting that was set, inside the caller's transaction: the stored value, the
    /// `setting.changed` event in the household log and the audit entry commit or fail with
    /// the caller's other work. The caller has checked the permission (an admin, on the
    /// household or a household device) and passes the text value that is cleared. The
    /// value is read again in the transaction: when it has changed meanwhile, nothing is
    /// cleared and the answer is `false`. The audit entry is not undoable, as what the
    /// value pointed at is gone. Call [`Self::note_written`] after the commit.
    pub fn clear_in(
        &self,
        transaction: &rusqlite::Transaction<'_>,
        actor: &Actor,
        owner: &SettingOwner,
        setting_key: &str,
        old_value: &str,
    ) -> rusqlite::Result<bool> {
        if !SqliteSettingStore::column_is_in(transaction, owner, setting_key, old_value)? {
            return Ok(false);
        }
        let old_value = Value::String(old_value.to_owned());
        let at = self.clock.now();
        let change = ChangeId(new_id());
        let data = SettingChanged {
            owner: owner.clone(),
            setting_key: setting_key.to_owned(),
            value: Value::Null,
        };
        let event = NewEvent {
            change: Some(change.clone()),
            kind: SETTING_CHANGED.to_owned(),
            record_key: Some(record_key(owner, setting_key)),
            based_on: None,
            creates_record: false,
            by: actor.person.clone(),
            data: serde_json::to_value(&data).unwrap_or(Value::Null),
        };
        SqliteSettingStore::clear_column_in(transaction, owner, setting_key)?;
        append_in(transaction, &LogId::Household, at, &event)?;
        record_in(
            transaction,
            &SettingChangeEntry {
                setting_change_id: 0,
                change,
                changed_by: actor.person.clone(),
                changed_from_device: Some(actor.device.clone()),
                changed_at: at,
                owner: owner.clone(),
                setting_key: setting_key.to_owned(),
                old_value: Some(old_value),
                new_value: Value::Null,
                undoable: false,
                not_undoable_reason: Some("the gallery was removed".to_owned()),
                undoes: None,
            },
        )?;
        Ok(true)
    }

    /// Save a batch. A refused or denied write does not stop the rest.
    pub async fn save(
        &self,
        actor: &Actor,
        writes: Vec<SettingWrite>,
    ) -> Result<SaveOutcome, PortError> {
        self.save_at_device(actor, writes, false).await
    }

    /// [`Self::save`] for a device's own connection. `admin_confirmed` says that an
    /// admin's confirmation holds on it for the actor's device, a household device.
    pub async fn save_at_device(
        &self,
        actor: &Actor,
        writes: Vec<SettingWrite>,
        admin_confirmed: bool,
    ) -> Result<SaveOutcome, PortError> {
        let mut outcome = SaveOutcome::default();
        for write in writes {
            let Some(log) =
                self.log_if_allowed(actor, &write.owner, &write.setting_key, admin_confirmed)
            else {
                outcome.denied.push(write.change);
                continue;
            };
            self.store_allowed(
                actor.person.as_ref(),
                Some(&actor.device),
                &log,
                write,
                &mut outcome,
            )
            .await?;
        }
        Ok(outcome)
    }

    /// Save a household setting from the first-run set-up, over the value that is stored.
    /// The caller has checked that the set-up is open to the sender. Early in it there is
    /// no person or no device yet, so either may be absent. The value that is stored
    /// already is not written again: a set-up that is started again adds no change.
    pub async fn save_in_setup(
        &self,
        changed_by: Option<&PersonId>,
        changed_from_device: Option<&DeviceId>,
        setting_key: &str,
        value: Value,
    ) -> Result<(), PortError> {
        let owner = SettingOwner::Household;
        // A time zone that a device named is chosen now, though it stays the same.
        let zone_was_guessed = setting_key == HOUSEHOLD_TIME_ZONE_SETTING
            && self.values.value(&owner, TIME_ZONE_FROM_DEVICE_SETTING)? == Some(Value::Bool(true));
        if !zone_was_guessed && self.values.value(&owner, setting_key)?.as_ref() == Some(&value) {
            return Ok(());
        }
        let mut based_on = None;
        loop {
            let write = SettingWrite {
                change: ChangeId(new_id()),
                owner: owner.clone(),
                setting_key: setting_key.to_owned(),
                value: value.clone(),
                based_on,
            };
            let mut outcome = SaveOutcome::default();
            self.store_allowed(
                changed_by,
                changed_from_device,
                &LogId::Household,
                write,
                &mut outcome,
            )
            .await?;
            if let Some(invalid) = outcome.invalid.pop() {
                return Err(PortError::other(invalid.reason));
            }
            match outcome.refused.pop() {
                Some(stale) => based_on = Some(stale.version),
                None => return Ok(()),
            }
        }
    }

    /// Check and store one write that its sender may make, and add what happened to
    /// `outcome`.
    async fn store_allowed(
        &self,
        changed_by: Option<&PersonId>,
        changed_from_device: Option<&DeviceId>,
        log: &LogId,
        write: SettingWrite,
        outcome: &mut SaveOutcome,
    ) -> Result<(), PortError> {
        let _one_at_a_time = self.writing.lock().await;
        self.store_one(changed_by, changed_from_device, log, write, false, outcome)
            .await
    }

    /// [`Self::store_allowed`], with the `writing` lock held. `zone_from_device`: a
    /// device named the time zone, nobody chose it.
    async fn store_one(
        &self,
        changed_by: Option<&PersonId>,
        changed_from_device: Option<&DeviceId>,
        log: &LogId,
        write: SettingWrite,
        zone_from_device: bool,
        outcome: &mut SaveOutcome,
    ) -> Result<(), PortError> {
        let cells = match definition(&write.setting_key) {
            None => Err(format!("unknown setting {}", write.setting_key)),
            // An unknown zone would silently mean UTC.
            Some(_)
                if write.setting_key == HOUSEHOLD_TIME_ZONE_SETTING
                    && write
                        .value
                        .as_str()
                        .is_some_and(|name| !is_known_time_zone(name)) =>
            {
                Err("the time zone is not known".to_owned())
            }
            Some(setting) => setting.cells(write.owner.scope(), &write.value),
        };
        let cells = match cells {
            Ok(cells) => cells,
            Err(reason) => {
                outcome.invalid.push(InvalidSetting {
                    change: write.change,
                    reason,
                });
                return Ok(());
            }
        };
        // Refuse before the append: a delete racing between this check and `put` is the
        // only gap left, as the event log is a separate port with no shared transaction.
        if let Some(reason) = self.values.missing_reference(&write.owner, &cells)? {
            outcome.invalid.push(InvalidSetting {
                reason: format!("{}: {reason}", write.setting_key),
                change: write.change,
            });
            return Ok(());
        }
        let data = SettingChanged {
            owner: write.owner.clone(),
            setting_key: write.setting_key.clone(),
            value: write.value.clone(),
        };
        let event = NewEvent {
            change: Some(write.change.clone()),
            kind: SETTING_CHANGED.to_owned(),
            record_key: Some(record_key(&write.owner, &write.setting_key)),
            // A client that saw no value is based on version 0: refused when one exists.
            based_on: write.based_on.or(Some(Version(0))),
            creates_record: false,
            by: changed_by.cloned(),
            data: serde_json::to_value(&data)
                .map_err(|error| PortError::other(format!("setting data: {error}")))?,
        };
        let old = self.values.value(&write.owner, &write.setting_key)?;
        let undoable = old.is_some() && write.setting_key != HOUSEHOLD_ADDRESS;
        let entry = SettingChangeEntry {
            setting_change_id: 0,
            change: write.change.clone(),
            changed_by: changed_by.cloned(),
            changed_from_device: changed_from_device.cloned(),
            changed_at: self.clock.now(),
            owner: write.owner.clone(),
            setting_key: write.setting_key.clone(),
            old_value: old,
            new_value: write.value,
            undoable,
            not_undoable_reason: (!undoable).then(|| {
                if write.setting_key == HOUSEHOLD_ADDRESS {
                    "the set-up fixes it".to_owned()
                } else {
                    "no earlier value to set it back to".to_owned()
                }
            }),
            undoes: None,
        };
        let is_time_zone = write.setting_key == HOUSEHOLD_TIME_ZONE_SETTING;
        let appended = if is_time_zone {
            self.store_time_zone(&event, zone_from_device, &entry)?.0
        } else {
            self.event_log.append(log, event).await?
        };
        match appended {
            Appended::Stored(seq) => {
                if !is_time_zone {
                    self.values.put(&write.owner, &write.setting_key, &cells)?;
                }
                self.note_written(&write.owner);
                self.note_say_more(&write.owner, &write.setting_key);
                if !is_time_zone {
                    self.audit.record(&entry)?;
                }
                outcome.applied.push((write.change, seq));
            }
            Appended::Duplicate(seq) => outcome.applied.push((write.change, seq)),
            Appended::Refused { current, version } => {
                outcome.refused.push(RefusedSetting {
                    change: write.change,
                    current,
                    version,
                });
            }
        }
        Ok(())
    }

    /// Set a setting back to the value it had before an audit entry's change.
    ///
    /// Allowed for an admin and for the person who made the change. It works
    /// also when the setting changed again since: the undo is based on the
    /// current version, so it is never stale.
    pub async fn undo(
        &self,
        actor: &Actor,
        setting_change_id: i64,
    ) -> Result<UndoOutcome, UndoError> {
        let _one_at_a_time = self.writing.lock().await;
        let entry = self
            .audit
            .entry(setting_change_id)?
            .ok_or(UndoError::NotFound)?;
        let made_by_actor = entry.changed_by.is_some() && entry.changed_by == actor.person;
        if !Self::is_admin(actor) && !made_by_actor {
            return Err(UndoError::Denied);
        }
        if !entry.undoable {
            let reason = entry
                .not_undoable_reason
                .unwrap_or_else(|| "this change cannot be undone".to_owned());
            return Err(UndoError::NotUndoable(reason));
        }
        // MVP: a setting that had no value before is not removed.
        let Some(earlier) = entry.old_value.clone() else {
            return Err(UndoError::NotUndoable("no earlier value".to_owned()));
        };
        // The actor must also be allowed to change the setting now.
        let Some(log) = self.log_if_allowed(actor, &entry.owner, &entry.setting_key, false) else {
            return Err(UndoError::Denied);
        };
        if self.audit.is_undone(setting_change_id)? {
            return Err(UndoError::NotUndoable("it was undone already".to_owned()));
        }
        let cells = match definition(&entry.setting_key) {
            None => Err(format!("unknown setting {}", entry.setting_key)),
            Some(setting) => setting.cells(entry.owner.scope(), &earlier),
        }
        .map_err(UndoError::NotUndoable)?;
        if let Some(reason) = self.values.missing_reference(&entry.owner, &cells)? {
            return Err(UndoError::NotUndoable(format!(
                "{}: {reason}",
                entry.setting_key
            )));
        }
        let current = self.values.value(&entry.owner, &entry.setting_key)?;
        let change = ChangeId(new_id());
        let data = SettingChanged {
            owner: entry.owner.clone(),
            setting_key: entry.setting_key.clone(),
            value: earlier.clone(),
        };
        let event = NewEvent {
            change: Some(change.clone()),
            kind: SETTING_CHANGED.to_owned(),
            record_key: Some(record_key(&entry.owner, &entry.setting_key)),
            // No record version check: the undo is never stale.
            based_on: None,
            creates_record: false,
            by: actor.person.clone(),
            data: serde_json::to_value(&data)
                .map_err(|error| PortError::other(format!("setting data: {error}")))?,
        };
        let undo = SettingChangeEntry {
            setting_change_id: 0,
            change,
            changed_by: actor.person.clone(),
            changed_from_device: Some(actor.device.clone()),
            changed_at: self.clock.now(),
            owner: entry.owner,
            setting_key: entry.setting_key,
            old_value: current,
            new_value: earlier,
            undoable: true,
            not_undoable_reason: None,
            undoes: Some(setting_change_id),
        };
        let is_time_zone = undo.setting_key == HOUSEHOLD_TIME_ZONE_SETTING;
        let (appended, zone_undo_id) = if is_time_zone {
            self.store_time_zone(&event, false, &undo)?
        } else {
            (self.event_log.append(&log, event).await?, 0)
        };
        let seq = match appended {
            Appended::Stored(seq) | Appended::Duplicate(seq) => seq,
            Appended::Refused { .. } => {
                return Err(PortError::other("the setting changed during the undo").into());
            }
        };
        let undo_id = if is_time_zone {
            zone_undo_id
        } else {
            self.values.put(&undo.owner, &undo.setting_key, &cells)?;
            self.audit.record(&undo)?
        };
        self.note_written(&undo.owner);
        self.note_say_more(&undo.owner, &undo.setting_key);
        Ok(UndoOutcome {
            setting_change_id: undo_id,
            seq,
        })
    }
}
