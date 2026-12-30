//! What a page asks of the device it runs on: the copy of the household's data
//! the device keeps (settings, timers, people and their photos).
//!
//! These messages go between the page and the core of the same device. They are
//! never sent to the server. The core answers them from the device's own store.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::admin::SettingOwner;
use crate::calendar_date::CalendarDate;
use crate::enrolment::EnrolmentState;
use crate::envelope::Message;
use crate::figure_files::FigurePackageRef;
use crate::ids::{
    AssistantId, ChangeId, DeviceId, GalleryId, ListId, PersonId, PictureId, TimerId, Timestamp,
    Version,
};
use crate::lists::{EndedListShare, HouseholdList};
use crate::notifications::Notification;
use crate::timers::{HouseholdTimer, TimerKind, Weekday};

// ---------------------------------------------------------------------------
// Identity.
// ---------------------------------------------------------------------------

/// Page to core: read the identity the device kept from its last sign-in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceIdentityRead {}

impl Message for DeviceIdentityRead {
    const TYPE: &'static str = "device_copy.identity_read";
}

/// Core to page: the identity the device kept from its last sign-in or session:
/// the device, the person and the assistant assigned to it. It is answered
/// offline. Each field is absent when the device is not signed in or has none.
/// Answers `device_copy.identity_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceIdentity {
    /// The device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device_id: Option<DeviceId>,
    /// The person the device is signed in as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person_id: Option<PersonId>,
    /// The assistant assigned to the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assistant_id: Option<AssistantId>,
    // The server said that this is a household device. A missing person
    // alone does not say so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub household: Option<bool>,
}

impl Message for DeviceIdentity {
    const TYPE: &'static str = "device_copy.identity";
}

// ---------------------------------------------------------------------------
// Settings.
// ---------------------------------------------------------------------------

/// One setting the device holds: whose it is, its key, its value and its version.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingValue {
    /// Whose setting it is.
    pub owner: SettingOwner,
    /// The key of the setting.
    pub setting_key: String,
    /// The value, as JSON.
    #[ts(type = "unknown")]
    pub value: serde_json::Value,
    /// The version of the setting on this device.
    pub version: Version,
}

/// Page to core: read every setting the device holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceSettingsRead {}

impl Message for DeviceSettingsRead {
    const TYPE: &'static str = "device_copy.settings_read";
}

/// Core to page: the settings the device holds. Answers `device_copy.settings_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettings {
    /// The settings.
    pub settings: Vec<DeviceSettingValue>,
    /// Changes kept on the device that the server has not settled yet.
    pub waiting_changes: Vec<DeviceSettingChange>,
}

impl Message for DeviceSettings {
    const TYPE: &'static str = "device_copy.settings";
}

/// One change to a setting: the old value is replaced by a new one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingChange {
    /// Whose setting it is.
    pub owner: SettingOwner,
    /// The key of the setting.
    pub setting_key: String,
    /// The new value, as JSON.
    #[ts(type = "unknown")]
    pub value: serde_json::Value,
    /// The version the new value is based on. Absent when the page has no value yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_version: Option<Version>,
}

/// Page to core: save changes to settings, all in one batch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingsSave {
    /// The changes.
    pub changes: Vec<DeviceSettingChange>,
}

impl Message for DeviceSettingsSave {
    const TYPE: &'static str = "device_copy.settings_save";
}

/// How the save of one setting ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum DeviceSettingSaveOutcome {
    /// The value was saved.
    Applied {
        /// The version of the setting now.
        version: Version,
    },
    /// The change is kept on the device and is sent when the server can be reached.
    Waiting,
    /// The value was not saved: someone changed the setting first.
    Stale {
        /// The value the setting has now.
        #[ts(type = "unknown")]
        current_value: serde_json::Value,
        /// The version of the setting now.
        current_version: Version,
    },
    /// The value was not saved: the setting is unknown or the value is wrong.
    Invalid {
        /// Why the change is not valid.
        reason: String,
    },
    /// The person may not change this setting.
    Denied {
        /// Why not.
        reason: String,
    },
}

/// How the save of one setting ended, with whose setting and which key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingResult {
    /// Whose setting it was.
    pub owner: SettingOwner,
    /// The key of the setting.
    pub setting_key: String,
    /// How the save ended.
    pub outcome: DeviceSettingSaveOutcome,
}

/// Core to page: how each change ended. Answers `device_copy.settings_save`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingsSaved {
    /// The result of each change.
    pub results: Vec<DeviceSettingResult>,
}

impl Message for DeviceSettingsSaved {
    const TYPE: &'static str = "device_copy.settings_saved";
}

/// Core to page: changes that were waiting have been settled. Read the settings
/// again. The results may be empty when they are not known.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingsChanged {
    /// How each settled change ended.
    pub results: Vec<DeviceSettingResult>,
}

impl Message for DeviceSettingsChanged {
    const TYPE: &'static str = "device_copy.settings_changed";
}

/// Core to page: a figure package for this assistant was stored. Read it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceFigurePackageChanged {
    /// The assistant.
    pub assistant_id: AssistantId,
}

impl Message for DeviceFigurePackageChanged {
    const TYPE: &'static str = "device_copy.figure_package_changed";
}

/// Core to page: the answer to a `device_copy.*` read the device store could not
/// answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceCopyReadFailed {
    /// Why the read failed.
    pub reason: String,
}

impl Message for DeviceCopyReadFailed {
    const TYPE: &'static str = "device_copy.read_failed";
}

/// Why the device could not store its copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceCopySaveFailure {
    /// There is no room left.
    Full,
    /// The browser lets this site store nothing, for example in a private window.
    NoStorage,
    /// The copy was opened somewhere else, such as in a newer tab. This one can
    /// not read or write it any more.
    PlaceTaken,
    /// What the browser kept is damaged: nobody can read it any more. Only
    /// clearing it helps.
    Damaged,
    /// Anything else.
    Other,
}

/// Core to page: a change could not be stored, so it is undone. It is told once
/// for changes that failed together, and also for one that nobody waits for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceCopySaveFailed {
    /// Why it could not be stored.
    pub reason: DeviceCopySaveFailure,
}

impl Message for DeviceCopySaveFailed {
    const TYPE: &'static str = "device_copy.save_failed";
}

// ---------------------------------------------------------------------------
// A household device that waits for an admin.
// ---------------------------------------------------------------------------

/// What a household device announces itself with again while it waits for an
/// admin, also after a restart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WaitingRegistration {
    /// The secret of `signin.waiting`, for the next `signin.register`.
    pub waiting_token: String,
    /// The name the device was given.
    pub device_name: String,
    /// The room it was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room_name: Option<String>,
}

/// Page to core: keep the registration that waits, in place of an earlier one.
/// Answered with [`DeviceWaitingRegistration`] once it is really stored, or with
/// `device_copy.read_failed` when it is not kept, also since the device is
/// signed in by now. It goes by itself with the sign-in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceWaitingRegistrationSave {
    /// The secret of `signin.waiting`.
    pub waiting_token: String,
    /// The name the device was given.
    pub device_name: String,
    /// The room it was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room_name: Option<String>,
}

impl Message for DeviceWaitingRegistrationSave {
    const TYPE: &'static str = "device_copy.waiting_registration_save";
}

/// Page to core: read the registration that waits. Answered with
/// [`DeviceWaitingRegistration`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceWaitingRegistrationRead {}

impl Message for DeviceWaitingRegistrationRead {
    const TYPE: &'static str = "device_copy.waiting_registration_read";
}

/// Page to core: the device waits no more, such as after a refusal. Answered as
/// [`DeviceWaitingRegistrationSave`] is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceWaitingRegistrationForget {}

impl Message for DeviceWaitingRegistrationForget {
    const TYPE: &'static str = "device_copy.waiting_registration_forget";
}

/// Core to page: the registration the device keeps now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceWaitingRegistration {
    /// Absent when none waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub registration: Option<WaitingRegistration>,
}

impl Message for DeviceWaitingRegistration {
    const TYPE: &'static str = "device_copy.waiting_registration";
}

// ---------------------------------------------------------------------------
// Timers, alarms and reminders.
// ---------------------------------------------------------------------------

/// Page to core: read the timers, alarms and reminders the device holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceTimersRead {}

impl Message for DeviceTimersRead {
    const TYPE: &'static str = "device_copy.timers_read";
}

/// Core to page: the timers, alarms and reminders the device holds. Answers
/// `device_copy.timers_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceTimers {
    /// The timers, alarms and reminders, with where each is in its life.
    pub timers: Vec<HouseholdTimer>,
}

impl Message for DeviceTimers {
    const TYPE: &'static str = "device_copy.timers";
}

/// Core to page: a sync changed the timers. Read them again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceTimersChanged {}

impl Message for DeviceTimersChanged {
    const TYPE: &'static str = "device_copy.timers_changed";
}

/// Page to core, in a web app: read what rings on this device. Answered by
/// `device_copy.timer_rings`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceTimerRingsRead {}

impl Message for DeviceTimerRingsRead {
    const TYPE: &'static str = "device_copy.timer_rings_read";
}

/// Where a ring on this device is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceTimerRingState {
    /// It is due, and nobody heard it yet: the page makes the sound if it can.
    Due,
    /// It was heard here, and nobody stopped or snoozed it.
    Ringing,
    /// It is due for so long that another device would have rung it by now. None
    /// did, and it was not heard here.
    Missed,
}

/// An occurrence of a timer or an alarm that rings on this device, or should.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerRing {
    /// The timer.
    pub timer_id: TimerId,
    /// A timer or an alarm, never a reminder.
    pub timer_kind: TimerKind,
    /// What the person called it. May be empty.
    pub label: String,
    /// The occurrence: the time it was due.
    pub due_at: Timestamp,
    /// The minute of the day an alarm is set for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minute_of_day: Option<u16>,
    /// Since when it has to ring: `due_at`, or the end of its snooze.
    pub due_since: Timestamp,
    /// When it was heard here. Absent until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rang_at: Option<Timestamp>,
    /// Where it is.
    pub ring_state: DeviceTimerRingState,
}

/// Core to page, in a web app: everything that rings on this device, or should.
/// Sent on every change, and as the answer to `device_copy.timer_rings_read`.
/// What another device rang, or somebody stopped, is not in it any more.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerRings {
    /// The rings, the oldest first. One for each timer.
    pub rings: Vec<DeviceTimerRing>,
    /// A timer or an alarm is set to ring on this device.
    pub has_timer_to_ring: bool,
}

impl Message for DeviceTimerRings {
    const TYPE: &'static str = "device_copy.timer_rings";
}

/// An occurrence the page makes a sound for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceSoundingRing {
    /// The timer.
    pub timer_id: TimerId,
    /// The occurrence: the time it was due.
    pub due_at: Timestamp,
    /// Since when it is heard. It counts as heard only when that is not before
    /// the `due_since` of the ring.
    pub sounding_since: Timestamp,
}

/// Page to core, in a web app: everything that sounds now. It replaces the
/// list before it. The core rings a timer, and tells the server, only once it is
/// in here. No answer: a change comes as `device_copy.timer_rings`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimersSounding {
    /// What sounds. Empty: nothing.
    pub sounding_rings: Vec<DeviceSoundingRing>,
}

impl Message for DeviceTimersSounding {
    const TYPE: &'static str = "device_copy.timers_sounding";
}

/// Page to core: set a timer, alarm or reminder from the device's copy. The core
/// saves it to the outbox. Answered by `device_copy.timer_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerSet {
    /// What kind it is.
    pub timer_kind: TimerKind,
    /// What it is called. May be empty.
    pub label: String,
    /// How long a timer counts down, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
    /// The local time of an alarm or reminder, in minutes since midnight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minute_of_day: Option<u16>,
    /// The day an alarm or reminder is due, or the first day a repeating one may
    /// ring. Absent: the next time of day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub due_date: Option<CalendarDate>,
    /// The weekdays it repeats on. Empty: it does not repeat.
    #[serde(default)]
    pub repeat_days: Vec<Weekday>,
    /// The device it rings on. Absent: this device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ring_on: Option<DeviceId>,
}

impl Message for DeviceTimerSet {
    const TYPE: &'static str = "device_copy.timer_set";
}

/// Page to core: pause a running timer. Answered by `device_copy.timer_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerPause {
    /// The timer.
    pub timer_id: TimerId,
}

impl Message for DeviceTimerPause {
    const TYPE: &'static str = "device_copy.timer_pause";
}

/// Page to core: resume a paused timer. Answered by `device_copy.timer_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerResume {
    /// The timer.
    pub timer_id: TimerId,
}

impl Message for DeviceTimerResume {
    const TYPE: &'static str = "device_copy.timer_resume";
}

/// Page to core: give a timer more time. Answered by `device_copy.timer_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerExtend {
    /// The timer.
    pub timer_id: TimerId,
    /// The time to add, in milliseconds.
    #[ts(type = "number")]
    pub added_ms: u64,
}

impl Message for DeviceTimerExtend {
    const TYPE: &'static str = "device_copy.timer_extend";
}

/// Page to core: cancel a timer, alarm or reminder. Answered by
/// `device_copy.timer_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerCancel {
    /// The timer.
    pub timer_id: TimerId,
}

impl Message for DeviceTimerCancel {
    const TYPE: &'static str = "device_copy.timer_cancel";
}

/// Page to core: restart a timer at its full length. Answered by
/// `device_copy.timer_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerRestart {
    /// The timer.
    pub timer_id: TimerId,
}

impl Message for DeviceTimerRestart {
    const TYPE: &'static str = "device_copy.timer_restart";
}

/// Page to core: edit a timer, alarm or reminder by hand. Only the fields that
/// change are set. Answered by `device_copy.timer_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerChange {
    /// The timer.
    pub timer_id: TimerId,
    /// The new label, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    /// The new length of a timer, in milliseconds, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
    /// The new local time of an alarm or reminder, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minute_of_day: Option<u16>,
    /// The new day of an alarm or reminder, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub due_date: Option<CalendarDate>,
    /// The new repeat days, when they change. Empty: it does not repeat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repeat_days: Option<Vec<Weekday>>,
    /// The new device it rings on, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ring_on: Option<DeviceId>,
    /// Switch an alarm on or off, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub switched_on: Option<bool>,
}

impl Message for DeviceTimerChange {
    const TYPE: &'static str = "device_copy.timer_change";
}

/// Page to core: stop a ringing timer or alarm. Answered by
/// `device_copy.timer_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerStop {
    /// The timer.
    pub timer_id: TimerId,
    /// The occurrence that is stopped: the time it was due.
    pub due_at: Timestamp,
}

impl Message for DeviceTimerStop {
    const TYPE: &'static str = "device_copy.timer_stop";
}

/// Page to core: snooze a ringing timer or alarm. The page sends no time: the
/// device rings it again after its own snooze time. Answered by
/// `device_copy.timer_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerSnooze {
    /// The timer.
    pub timer_id: TimerId,
    /// The occurrence that is snoozed: the time it was due.
    pub due_at: Timestamp,
}

impl Message for DeviceTimerSnooze {
    const TYPE: &'static str = "device_copy.timer_snooze";
}

/// Core to page: whether a timer write was saved to the device's copy. Answers each
/// of the `device_copy.timer_*` writes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerSaved {
    /// The write was saved.
    pub saved: bool,
    /// The timer the write was about. For a new timer: its id.
    pub timer_id: TimerId,
}

impl Message for DeviceTimerSaved {
    const TYPE: &'static str = "device_copy.timer_saved";
}

// ---------------------------------------------------------------------------
// Lists.
// ---------------------------------------------------------------------------

/// Page to core: read the lists the device holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceListsRead {}

impl Message for DeviceListsRead {
    const TYPE: &'static str = "device_copy.lists_read";
}

/// Core to page: the lists the device holds, with their lines, in the order the
/// lines are kept. Answers `device_copy.lists_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceLists {
    /// The lists: those of the household, the private ones of the person signed in, and
    /// those that others share with them.
    pub lists: Vec<HouseholdList>,
    /// The lists that others stopped sharing with the person signed in, which the page
    /// has not told yet.
    #[serde(default)]
    pub ended_shares: Vec<EndedListShare>,
}

impl Message for DeviceLists {
    const TYPE: &'static str = "device_copy.lists";
}

/// Page to core: the ends of the shares of these lists were shown. Answered by
/// `device_copy.lists`, without them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceEndedSharesSeen {
    /// The lists.
    pub list_ids: Vec<ListId>,
}

impl Message for DeviceEndedSharesSeen {
    const TYPE: &'static str = "device_copy.ended_shares_seen";
}

/// Core to page: a sync changed the lists. Read them again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceListsChanged {}

impl Message for DeviceListsChanged {
    const TYPE: &'static str = "device_copy.lists_changed";
}

// ---------------------------------------------------------------------------
// Sync state.
// ---------------------------------------------------------------------------

/// Page to core: read when the copy was last up to date and which changes
/// still wait to be sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceSyncStateRead {}

impl Message for DeviceSyncStateRead {
    const TYPE: &'static str = "device_copy.sync_state_read";
}

/// One change the device made that the server has not settled yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceWaitingChange {
    /// The change.
    pub change_id: ChangeId,
    /// The kind of the event the change makes.
    pub event_kind: String,
    /// The record the change is about, when it is about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub record_key: Option<String>,
}

/// Core to page: how far behind the copy may be. Answers
/// `device_copy.sync_state_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSyncState {
    /// When the copy was last up to date: now while a connection follows home,
    /// which it does once home has sent everything on it and while nothing of
    /// it is missed. Else the last such time that was kept, also from before
    /// the app started. Absent when there never was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub copy_up_to_date_at: Option<Timestamp>,
    /// Every change that waits to be sent, oldest first.
    pub waiting_changes: Vec<DeviceWaitingChange>,
    /// The changes the server refused that wait for the person's choice, one per
    /// record, the newest first.
    pub refused_changes: Vec<DeviceRefusedChange>,
}

impl Message for DeviceSyncState {
    const TYPE: &'static str = "device_copy.sync_state";
}

/// Why the server refused a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceChangeRefusal {
    /// Someone else changed or removed the record first.
    ChangedFirst,
    /// The person may not make this change. The value that stands is not told.
    NotAllowed,
    /// The change does not fit any more, such as an item for a list that is gone.
    NotPossible,
}

/// What a refused change is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceRefusedRecordKind {
    /// A list.
    List,
    /// A line of a list.
    ListItem,
    /// A timer, alarm or reminder.
    Timer,
    /// A setting.
    Setting,
}

/// The parts of a timer a refused change is about. The others are absent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceTimerValue {
    /// What it is called.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    /// How long a timer counts down, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
    /// The local time of an alarm or reminder, in minutes since midnight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minute_of_day: Option<u16>,
    /// The day of an alarm or reminder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub due_date: Option<CalendarDate>,
    /// The weekdays it repeats on. Empty: it does not repeat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repeat_days: Option<Vec<Weekday>>,
}

/// One of the two values of a refused change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DeviceChangeValue {
    /// The text of a line.
    Text {
        /// The text.
        text: String,
    },
    /// Parts of a list. A part the change was not about is absent.
    List {
        /// What it is called.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        list_name: Option<String>,
        /// `checklist` or `note`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        list_kind: Option<String>,
    },
    /// Parts of a timer.
    Timer {
        /// The parts.
        timer: DeviceTimerValue,
    },
    /// The value of a setting.
    Setting {
        /// The value, as the setting stores it.
        #[ts(type = "unknown")]
        setting_value: serde_json::Value,
    },
    /// The record is removed.
    Removed,
}

/// A change of this device the server refused. It waits for the person's choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceRefusedChange {
    /// The change.
    pub change_id: ChangeId,
    /// When the device heard that it was refused.
    pub refused_at: Timestamp,
    /// What the change is about.
    pub record_kind: DeviceRefusedRecordKind,
    /// The name of the record as the person knew it when they changed it. Absent
    /// for a setting, and when the device does not hold it any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub record_name: Option<String>,
    /// Whose setting it is. Only for a setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub setting_owner: Option<SettingOwner>,
    /// Which setting it is. Only for a setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub setting_key: Option<String>,
    /// Why it was refused.
    pub refusal: DeviceChangeRefusal,
    /// The person's own value.
    pub yours: DeviceChangeValue,
    /// The value that stands. Only for a record that was changed first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stands: Option<DeviceChangeValue>,
    /// Who changed it first, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub changed_first_by: Option<PersonId>,
    /// "Use mine" can be offered. Otherwise the change can only be dismissed.
    pub can_use_mine: bool,
}

/// Page to core: make a refused change again, on top of the value that stands.
/// Answered by `device_copy.refused_change_settled`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceRefusedChangeUseMine {
    /// The refused change.
    pub change_id: ChangeId,
}

impl Message for DeviceRefusedChangeUseMine {
    const TYPE: &'static str = "device_copy.refused_change_use_mine";
}

/// Page to core: keep what stands, and forget the refused change. Answered by
/// `device_copy.refused_change_settled`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceRefusedChangeDismiss {
    /// The refused change.
    pub change_id: ChangeId,
}

impl Message for DeviceRefusedChangeDismiss {
    const TYPE: &'static str = "device_copy.refused_change_dismiss";
}

/// Core to page: whether the choice was carried out. When not, the refused
/// change is still there. One that was gone already counts as carried out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceRefusedChangeSettled {
    /// The choice was carried out.
    pub settled: bool,
}

impl Message for DeviceRefusedChangeSettled {
    const TYPE: &'static str = "device_copy.refused_change_settled";
}

/// Core to page: a change was added to or left the outbox, or the connection
/// ended. Read the sync state again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceSyncStateChanged {}

impl Message for DeviceSyncStateChanged {
    const TYPE: &'static str = "device_copy.sync_state_changed";
}

// ---------------------------------------------------------------------------
// Voice enrolment.
// ---------------------------------------------------------------------------

/// Page to core: read the last state of the person's voice the server sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceEnrolmentRead {}

impl Message for DeviceEnrolmentRead {
    const TYPE: &'static str = "device_copy.enrolment_read";
}

/// Core to page: the last `enrolment.state` the server sent. The core keeps it in
/// memory only, and the server sends it again on connect. Answers
/// `device_copy.enrolment_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceEnrolment {
    /// Absent until a state has arrived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub state: Option<EnrolmentState>,
}

impl Message for DeviceEnrolment {
    const TYPE: &'static str = "device_copy.enrolment";
}

/// Core to page: a new `enrolment.state` arrived. Read it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceEnrolmentChanged {}

impl Message for DeviceEnrolmentChanged {
    const TYPE: &'static str = "device_copy.enrolment_changed";
}

/// Page to core: read the cards about the voice that the person closed on this
/// device. Answered with [`DeviceClosedCards`], or with `device_copy.read_failed`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceClosedCardsRead {}

impl Message for DeviceClosedCardsRead {
    const TYPE: &'static str = "device_copy.closed_cards_read";
}

/// Page to core: the person closed a card for good. Answered as
/// [`DeviceClosedCardsRead`] is, once it is really stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceCardClose {
    /// The name of the card, such as `voice_enrolment`.
    pub card_name: String,
}

impl Message for DeviceCardClose {
    const TYPE: &'static str = "device_copy.card_close";
}

/// Page to core: the person closed the card that offers a new wake word.
/// Answered as [`DeviceCardClose`] is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceWakeWordCardClose {
    /// The wake word as spoken, such as `Okay Juno`.
    pub wake_word_phrase: String,
}

impl Message for DeviceWakeWordCardClose {
    const TYPE: &'static str = "device_copy.wake_word_card_close";
}

/// Core to page: the cards that are closed on this device now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceClosedCards {
    /// The cards that are closed for good.
    pub card_names: Vec<String>,
    /// The wake words whose "new wake word" card is closed.
    pub wake_word_phrases: Vec<String>,
}

impl Message for DeviceClosedCards {
    const TYPE: &'static str = "device_copy.closed_cards";
}

/// Page to core: read when this web app hears the wake word. Answered with
/// [`DeviceWebAppListening`], or with `device_copy.read_failed`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceWebAppListeningRead {}

impl Message for DeviceWebAppListeningRead {
    const TYPE: &'static str = "device_copy.web_app_listening_read";
}

/// Page to core: the person chose when this web app hears the wake word. Answered
/// as [`DeviceWebAppListeningRead`] is, once it is really stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceWebAppListeningChoose {
    /// It hears the wake word while its page is open and in view.
    pub while_page_in_view: bool,
}

impl Message for DeviceWebAppListeningChoose {
    const TYPE: &'static str = "device_copy.web_app_listening_choose";
}

/// Core to page: when this web app hears the wake word now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceWebAppListening {
    /// It hears the wake word while its page is open and in view.
    pub while_page_in_view: bool,
}

impl Message for DeviceWebAppListening {
    const TYPE: &'static str = "device_copy.web_app_listening";
}

/// Page to core: make a list in the device's copy. The core saves it to the outbox.
/// Answered by `device_copy.list_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListCreate {
    /// The name of the new list.
    pub list_name: String,
    /// `checklist` or `note`.
    pub list_kind: String,
    /// The list is private to the person the device is signed in as.
    pub private: bool,
}

impl Message for DeviceListCreate {
    const TYPE: &'static str = "device_copy.list_create";
}

/// Page to core: give a list a new name. Answered by `device_copy.list_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListRename {
    /// The list.
    pub list_id: ListId,
    /// Its new name.
    pub list_name: String,
}

impl Message for DeviceListRename {
    const TYPE: &'static str = "device_copy.list_rename";
}

/// Page to core: turn a list into a checklist or a note. Answered by
/// `device_copy.list_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListKindChange {
    /// The list.
    pub list_id: ListId,
    /// `checklist` or `note`.
    pub list_kind: String,
}

impl Message for DeviceListKindChange {
    const TYPE: &'static str = "device_copy.list_kind_change";
}

/// Page to core: delete a list with its items. Answered by `device_copy.list_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListDelete {
    /// The list that is deleted.
    pub list_id: ListId,
}

impl Message for DeviceListDelete {
    const TYPE: &'static str = "device_copy.list_delete";
}

/// Page to core: add an item to a list. Answered by `device_copy.list_saved`, with
/// the id of the new item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListItemAdd {
    /// The list the item is added to.
    pub list_id: ListId,
    /// The text.
    pub item_text: String,
}

impl Message for DeviceListItemAdd {
    const TYPE: &'static str = "device_copy.list_item_add";
}

/// Page to core: change the tick or the text of an item. Answered by
/// `device_copy.list_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListItemChange {
    /// The list of the item.
    pub list_id: ListId,
    /// The item.
    pub item_id: String,
    /// The new tick, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ticked: Option<bool>,
    /// The new text, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub item_text: Option<String>,
}

impl Message for DeviceListItemChange {
    const TYPE: &'static str = "device_copy.list_item_change";
}

/// Page to core: remove an item from a list. Answered by `device_copy.list_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListItemRemove {
    /// The list of the item.
    pub list_id: ListId,
    /// The item that is removed.
    pub item_id: String,
}

impl Message for DeviceListItemRemove {
    const TYPE: &'static str = "device_copy.list_item_remove";
}

/// Page to core: make a household list private to the person the device is signed
/// in as. It keeps its id and its items. Answered by `device_copy.list_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListMakePrivate {
    /// The list.
    pub list_id: ListId,
}

impl Message for DeviceListMakePrivate {
    const TYPE: &'static str = "device_copy.list_make_private";
}

/// Page to core: share a private list with the household again. It keeps its id and
/// its items. Answered by `device_copy.list_saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListShare {
    /// The list.
    pub list_id: ListId,
}

impl Message for DeviceListShare {
    const TYPE: &'static str = "device_copy.list_share";
}

/// Core to page: whether a list write was saved to the device's copy. Answers each
/// of the `device_copy.list_*` writes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceListSaved {
    /// The write was saved.
    pub saved: bool,
    /// The list the write was about. For a new list: its id.
    pub list_id: ListId,
    /// For an added item: the id of the new item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub item_id: Option<String>,
}

impl Message for DeviceListSaved {
    const TYPE: &'static str = "device_copy.list_saved";
}

// ---------------------------------------------------------------------------
// Screen layouts.
// ---------------------------------------------------------------------------

/// Page to core: read the layout the device holds of one of our screens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceLayoutRead {
    /// Our screen's name, for example `timers` or `lists`.
    pub screen: String,
}

impl Message for DeviceLayoutRead {
    const TYPE: &'static str = "device_copy.layout_read";
}

/// Core to page: the layout the device holds of one screen: the newer of the
/// bundled one and the one the server sent. Answers `device_copy.layout_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceLayout {
    /// Our screen's name.
    pub screen: String,
    /// The version of the layout.
    pub layout_version: u32,
    /// The layout, as A2UI 1.0 messages.
    #[ts(type = "unknown")]
    pub a2ui_layout: serde_json::Value,
}

impl Message for DeviceLayout {
    const TYPE: &'static str = "device_copy.layout";
}

/// Core to page: a newer layout of one screen was kept. Read it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceLayoutsChanged {
    /// Our screen's name.
    pub screen: String,
}

impl Message for DeviceLayoutsChanged {
    const TYPE: &'static str = "device_copy.layouts_changed";
}

// ---------------------------------------------------------------------------
// Notifications.
// ---------------------------------------------------------------------------

/// Page to core: read the notifications delivered to the device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceNotificationsRead {}

impl Message for DeviceNotificationsRead {
    const TYPE: &'static str = "device_copy.notifications_read";
}

/// Core to page: the notifications delivered to the device, the oldest arrival
/// first, as the server last told them. Answers `device_copy.notifications_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceNotifications {
    /// The notifications.
    pub notifications: Vec<Notification>,
}

impl Message for DeviceNotifications {
    const TYPE: &'static str = "device_copy.notifications";
}

// ---------------------------------------------------------------------------
// People and their photos.
// ---------------------------------------------------------------------------

/// One person of the household, as the device holds them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicePerson {
    /// The id of the person.
    pub person_id: PersonId,
    /// The name of the person. Absent when no name is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// The accent of the person: the value of their `accent` setting. Absent when
    /// they have not chosen one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub accent: Option<serde_json::Value>,
    /// Whether the person has a photo.
    pub has_photo: bool,
}

/// Page to core: read the people of the household.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DevicePeopleRead {}

impl Message for DevicePeopleRead {
    const TYPE: &'static str = "device_copy.people_read";
}

/// Core to page: the people of the household. Answers `device_copy.people_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicePeople {
    /// The people.
    pub people: Vec<DevicePerson>,
}

impl Message for DevicePeople {
    const TYPE: &'static str = "device_copy.people";
}

/// Core to page: somebody was invited, renamed, removed or restored. Read the people
/// again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DevicePeopleChanged {}

impl Message for DevicePeopleChanged {
    const TYPE: &'static str = "device_copy.people_changed";
}

/// Page to core: read the photo of one person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicePersonPhotoRead {
    /// The person.
    pub person_id: PersonId,
}

impl Message for DevicePersonPhotoRead {
    const TYPE: &'static str = "device_copy.person_photo_read";
}

/// Core to page: the photo of one person. Answers `device_copy.person_photo_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicePersonPhoto {
    /// The person.
    pub person_id: PersonId,
    /// The media type of the photo. Absent when the person has no photo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub content_type: Option<String>,
    /// The bytes of the photo, in base64. Absent when the person has no photo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub photo_base64: Option<String>,
}

impl Message for DevicePersonPhoto {
    const TYPE: &'static str = "device_copy.person_photo";
}

/// Page to core: read the figure package the device keeps for one assistant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceFigurePackageRead {
    /// The assistant.
    pub assistant_id: AssistantId,
}

impl Message for DeviceFigurePackageRead {
    const TYPE: &'static str = "device_copy.figure_package_read";
}

/// Core to page: the kept figure package of one assistant. Answers
/// `device_copy.figure_package_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceFigurePackage {
    /// The assistant.
    pub assistant_id: AssistantId,
    /// Which figure it is, with the choices made for its options. Absent when no package is
    /// kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub figure: Option<FigurePackageRef>,
    /// The bytes of the package (a zip), in base64. Absent when no package is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub package_base64: Option<String>,
}

impl Message for DeviceFigurePackage {
    const TYPE: &'static str = "device_copy.figure_package";
}

/// Page to core: read the wallpaper gallery this device shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceWallpaperRead {}

impl Message for DeviceWallpaperRead {
    const TYPE: &'static str = "device_copy.wallpaper_read";
}

/// One picture of the wallpaper gallery of this device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceWallpaperPictureRef {
    /// The picture. Read its bytes with `device_copy.wallpaper_picture_read`.
    pub picture_id: PictureId,
}

/// The wallpaper gallery this device shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceWallpaperGallery {
    /// The gallery.
    pub gallery_id: GalleryId,
    /// How often the picture changes, in minutes.
    pub change_every_minutes: u32,
    /// The pictures, in the order they are shown.
    pub pictures: Vec<DeviceWallpaperPictureRef>,
}

/// Core to page: the wallpaper gallery of this device. Answers
/// `device_copy.wallpaper_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceWallpaper {
    /// The gallery the device shows. Absent when no gallery is assigned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gallery: Option<DeviceWallpaperGallery>,
}

impl Message for DeviceWallpaper {
    const TYPE: &'static str = "device_copy.wallpaper";
}

/// Core to page: the assigned gallery, or a picture of it, changed. Read it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceWallpaperChanged {}

impl Message for DeviceWallpaperChanged {
    const TYPE: &'static str = "device_copy.wallpaper_changed";
}

/// Page to core: read the bytes of one wallpaper picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceWallpaperPictureRead {
    /// The picture.
    pub picture_id: PictureId,
}

impl Message for DeviceWallpaperPictureRead {
    const TYPE: &'static str = "device_copy.wallpaper_picture_read";
}

/// Core to page: one wallpaper picture. Answers `device_copy.wallpaper_picture_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceWallpaperPictureBytes {
    /// The picture.
    pub picture_id: PictureId,
    /// The media type of the picture. Absent when the picture is not available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub media_type: Option<String>,
    /// The bytes of the picture, in base64. Absent when the picture is not available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub picture_base64: Option<String>,
}

impl Message for DeviceWallpaperPictureBytes {
    const TYPE: &'static str = "device_copy.wallpaper_picture";
}

// ---------------------------------------------------------------------------
// Room light.
// ---------------------------------------------------------------------------

/// Page to core: keep one reading of the room light. The device keeps the
/// lowest and highest reading of each hour for seven days, and answers with
/// them as `device_copy.room_light_readings`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceRoomLightReadingSave {
    /// The light now, in lux.
    pub lux: f64,
}

impl Message for DeviceRoomLightReadingSave {
    const TYPE: &'static str = "device_copy.room_light_reading_save";
}

/// Page to core: read the hourly room light readings the device kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceRoomLightReadingsRead {}

impl Message for DeviceRoomLightReadingsRead {
    const TYPE: &'static str = "device_copy.room_light_readings_read";
}

/// The lowest and highest room light of one hour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceRoomLightHourlyReading {
    /// The start of the hour, in milliseconds since the epoch.
    #[ts(type = "number")]
    pub reading_hour_start_ms: i64,
    /// The lowest reading of the hour, in lux.
    pub lowest_lux: f64,
    /// The highest reading of the hour, in lux.
    pub highest_lux: f64,
}

/// Core to page: the hourly room light readings of the last seven days,
/// oldest first. Answers `device_copy.room_light_reading_save` and
/// `device_copy.room_light_readings_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceRoomLightReadings {
    /// One entry per hour with a reading.
    pub readings: Vec<DeviceRoomLightHourlyReading>,
}

impl Message for DeviceRoomLightReadings {
    const TYPE: &'static str = "device_copy.room_light_readings";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MessageIds;
    use crate::envelope::Envelope;
    use crate::ids::{TimerId, Timestamp};
    use crate::timers::{TimerKind, TimerSet, TimerState, Weekday};

    fn round_trip<M>(message: M)
    where
        M: Message + PartialEq + std::fmt::Debug,
    {
        let envelope = Envelope::new(MessageIds::new().next(), &message).unwrap();
        let json = envelope.to_json().unwrap();
        assert!(json.contains(&format!(r#""type":"{}""#, M::TYPE)));
        let back = Envelope::from_json(&json).unwrap();
        assert_eq!(back.decode::<M>().unwrap().unwrap(), message);
    }

    fn owner() -> SettingOwner {
        SettingOwner::Person {
            person: PersonId("p1".into()),
        }
    }

    #[test]
    fn settings_messages_round_trip() {
        round_trip(DeviceSettingsRead {});
        round_trip(DeviceSettings {
            settings: vec![DeviceSettingValue {
                owner: owner(),
                setting_key: "accent".into(),
                value: serde_json::json!({"accent_name": "tide"}),
                version: Version(4),
            }],
            waiting_changes: vec![],
        });
    }

    #[test]
    fn a_failed_save_round_trips() {
        round_trip(DeviceCopySaveFailed {
            reason: DeviceCopySaveFailure::PlaceTaken,
        });
    }

    #[test]
    fn settings_save_and_outcomes_round_trip() {
        round_trip(DeviceSettingsSave {
            changes: vec![DeviceSettingChange {
                owner: owner(),
                setting_key: "accent".into(),
                value: serde_json::json!("ember"),
                based_on_version: Some(Version(4)),
            }],
        });
        let results: Vec<DeviceSettingResult> = [
            DeviceSettingSaveOutcome::Applied {
                version: Version(5),
            },
            DeviceSettingSaveOutcome::Waiting,
            DeviceSettingSaveOutcome::Stale {
                current_value: serde_json::json!("tide"),
                current_version: Version(6),
            },
            DeviceSettingSaveOutcome::Invalid {
                reason: "unknown setting".into(),
            },
            DeviceSettingSaveOutcome::Denied {
                reason: "not yours".into(),
            },
        ]
        .into_iter()
        .map(|outcome| DeviceSettingResult {
            owner: owner(),
            setting_key: "accent".into(),
            outcome,
        })
        .collect();
        round_trip(DeviceSettingsSaved {
            results: results.clone(),
        });
        round_trip(DeviceSettingsChanged { results });
        round_trip(DeviceSettingsChanged { results: vec![] });
        round_trip(DeviceFigurePackageChanged {
            assistant_id: AssistantId("a1".into()),
        });
        round_trip(DeviceCopyReadFailed {
            reason: "store closed".into(),
        });
        round_trip(DeviceSettings {
            settings: vec![],
            waiting_changes: vec![DeviceSettingChange {
                owner: owner(),
                setting_key: "accent".into(),
                value: serde_json::json!("ember"),
                based_on_version: None,
            }],
        });
        let json = serde_json::to_string(&DeviceSettingSaveOutcome::Applied {
            version: Version(5),
        })
        .unwrap();
        assert_eq!(json, r#"{"type":"applied","version":5}"#);
    }

    #[test]
    fn layout_messages_round_trip() {
        round_trip(DeviceLayoutRead {
            screen: "timers".into(),
        });
        round_trip(DeviceLayoutsChanged {
            screen: "timers".into(),
        });
        round_trip(DeviceLayout {
            screen: "timers".into(),
            layout_version: 1,
            a2ui_layout: serde_json::json!([]),
        });
    }

    #[test]
    fn lists_messages_round_trip() {
        use crate::ids::ListId;
        use crate::lists::{HouseholdListLine, ListSharedWith};
        round_trip(DeviceListsRead {});
        round_trip(DeviceListsChanged {});
        round_trip(DevicePeopleChanged {});
        round_trip(DeviceEndedSharesSeen {
            list_ids: vec![ListId("l1".into())],
        });
        round_trip(DeviceLists {
            lists: vec![HouseholdList {
                list_id: ListId("l1".into()),
                list_name: "Shopping".into(),
                list_kind: "checklist".into(),
                owner: None,
                may_make_private: true,
                shared_by_owner: false,
                may_change: true,
                shared_with: vec![ListSharedWith {
                    person_id: PersonId("p2".into()),
                    may_change: false,
                }],
                lines: vec![HouseholdListLine {
                    item_id: "i1".into(),
                    item_text: "milk".into(),
                    ticked: true,
                    added_by: Some(PersonId("p1".into())),
                    added_at: Timestamp(5),
                }],
            }],
            ended_shares: vec![EndedListShare {
                list_id: ListId("l2".into()),
                owner: PersonId("p1".into()),
                list_name: "Gifts".into(),
            }],
        });
    }

    #[test]
    fn timers_messages_round_trip() {
        round_trip(DeviceTimersRead {});
        round_trip(DeviceTimersChanged {});
        let message = DeviceTimers {
            timers: vec![HouseholdTimer {
                timer: TimerSet {
                    timer_id: TimerId("t1".into()),
                    kind: TimerKind::Alarm,
                    label: "wake".into(),
                    set_by: None,
                    set_on: DeviceId("d1".into()),
                    ring_on: Some(DeviceId("d1".into())),
                    duration_ms: None,
                    minute_of_day: Some(420),
                    due_date: None,
                    repeat_days: vec![Weekday::Monday],
                    started_at: None,
                    next_due_at: Some(Timestamp(9)),
                },
                state: TimerState::Running,
                remaining_ms: None,
                rang_due_at: None,
                switched_on: true,
                snoozed_until: None,
            }],
        };
        round_trip(message);
    }

    #[test]
    fn notifications_messages_round_trip() {
        use crate::notifications::{NotificationId, NotificationKind, NotificationOwner, Section};

        round_trip(DeviceNotificationsRead {});
        round_trip(DeviceNotifications {
            notifications: vec![Notification {
                notification_id: NotificationId("n1".into()),
                owner: NotificationOwner::Household,
                kind: NotificationKind::Notification,
                source_name: "assistant".into(),
                title: "Hello".into(),
                body: "World".into(),
                arrived_at: Timestamp(5),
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
            }],
        });
        round_trip(DeviceNotifications {
            notifications: vec![],
        });
    }

    #[test]
    fn people_and_photo_messages_round_trip() {
        round_trip(DevicePeopleRead {});
        round_trip(DevicePeople {
            people: vec![DevicePerson {
                person_id: PersonId("p1".into()),
                name: Some("Sam".into()),
                accent: Some(serde_json::json!("tide")),
                has_photo: true,
            }],
        });
        let nameless: DevicePerson =
            serde_json::from_str(r#"{"person_id":"p1","has_photo":false}"#).unwrap();
        assert_eq!(nameless.name, None);
        round_trip(DevicePersonPhotoRead {
            person_id: PersonId("p1".into()),
        });
        round_trip(DevicePersonPhoto {
            person_id: PersonId("p1".into()),
            content_type: Some("image/jpeg".into()),
            photo_base64: Some("AAEC".into()),
        });
        let none: DevicePersonPhoto =
            serde_json::from_str(r#"{"person_id":"p1","extra":1}"#).unwrap();
        assert_eq!(none.photo_base64, None);
    }

    #[test]
    fn wallpaper_messages_round_trip() {
        round_trip(DeviceWallpaperRead {});
        round_trip(DeviceWallpaperChanged {});
        round_trip(DeviceWallpaper {
            gallery: Some(DeviceWallpaperGallery {
                gallery_id: GalleryId("g1".into()),
                change_every_minutes: 5,
                pictures: vec![DeviceWallpaperPictureRef {
                    picture_id: PictureId("pic1".into()),
                }],
            }),
        });
        let none: DeviceWallpaper = serde_json::from_str(r#"{"extra":1}"#).unwrap();
        assert_eq!(none.gallery, None);
        round_trip(DeviceWallpaperPictureRead {
            picture_id: PictureId("pic1".into()),
        });
        round_trip(DeviceWallpaperPictureBytes {
            picture_id: PictureId("pic1".into()),
            media_type: Some("image/jpeg".into()),
            picture_base64: Some("AAEC".into()),
        });
    }

    #[test]
    fn room_light_messages_round_trip() {
        round_trip(DeviceRoomLightReadingSave { lux: 120.5 });
        round_trip(DeviceRoomLightReadingsRead {});
        round_trip(DeviceRoomLightReadings {
            readings: vec![DeviceRoomLightHourlyReading {
                reading_hour_start_ms: 1_700_000_000_000,
                lowest_lux: 3.0,
                highest_lux: 80.0,
            }],
        });
    }

    #[test]
    fn identity_messages_round_trip() {
        round_trip(DeviceIdentityRead {});
        round_trip(DeviceIdentity {
            device_id: Some(DeviceId("d1".into())),
            person_id: Some(PersonId("p1".into())),
            assistant_id: Some(AssistantId("a1".into())),
            household: Some(true),
        });
        let none: DeviceIdentity = serde_json::from_str(r#"{"extra":1}"#).unwrap();
        assert_eq!(none.device_id, None);
        assert_eq!(none.assistant_id, None);
    }

    #[test]
    fn figure_package_messages_round_trip() {
        round_trip(DeviceFigurePackageRead {
            assistant_id: AssistantId("a1".into()),
        });
        round_trip(DeviceFigurePackage {
            assistant_id: AssistantId("a1".into()),
            figure: Some(FigurePackageRef {
                figure_id: "bee".into(),
                figure_version: "1".into(),
                package_hash: "abc".into(),
                choices: [("kind".to_string(), "bumble".to_string())].into(),
            }),
            package_base64: Some("AAEC".into()),
        });
        let none: DeviceFigurePackage =
            serde_json::from_str(r#"{"assistant_id":"a1","extra":1}"#).unwrap();
        assert_eq!(none.figure, None);
        assert_eq!(none.package_base64, None);
    }

    #[test]
    fn list_and_timer_writes_round_trip() {
        round_trip(DeviceListCreate {
            list_name: "Shopping".into(),
            list_kind: "checklist".into(),
            private: true,
        });
        round_trip(DeviceListRename {
            list_id: ListId("l1".into()),
            list_name: "Food".into(),
        });
        round_trip(DeviceListItemChange {
            list_id: ListId("l1".into()),
            item_id: "i1".into(),
            ticked: Some(true),
            item_text: None,
        });
        round_trip(DeviceListMakePrivate {
            list_id: ListId("l1".into()),
        });
        round_trip(DeviceListShare {
            list_id: ListId("l1".into()),
        });
        round_trip(DeviceListSaved {
            saved: true,
            list_id: ListId("l1".into()),
            item_id: Some("i1".into()),
        });
        round_trip(DeviceTimerSet {
            timer_kind: TimerKind::Reminder,
            label: "Bins".into(),
            duration_ms: None,
            minute_of_day: Some(480),
            due_date: "2027-01-15".parse().ok(),
            repeat_days: vec![Weekday::Monday],
            ring_on: None,
        });
        round_trip(DeviceTimerExtend {
            timer_id: TimerId("t1".into()),
            added_ms: 60_000,
        });
        round_trip(DeviceTimerSnooze {
            timer_id: TimerId("t1".into()),
            due_at: Timestamp(9),
        });
        round_trip(DeviceTimerSaved {
            saved: false,
            timer_id: TimerId("t1".into()),
        });
        round_trip(DeviceTimerRingsRead {});
        round_trip(DeviceTimerRings {
            rings: vec![DeviceTimerRing {
                timer_id: TimerId("t1".into()),
                timer_kind: TimerKind::Alarm,
                label: "Work".into(),
                due_at: Timestamp(9),
                minute_of_day: Some(420),
                due_since: Timestamp(9),
                rang_at: None,
                ring_state: DeviceTimerRingState::Missed,
            }],
            has_timer_to_ring: true,
        });
        round_trip(DeviceTimersSounding {
            sounding_rings: vec![DeviceSoundingRing {
                timer_id: TimerId("t1".into()),
                due_at: Timestamp(9),
                sounding_since: Timestamp(10),
            }],
        });
        let change: DeviceTimerChange =
            serde_json::from_str(r#"{"timer_id":"t1","label":"x"}"#).unwrap();
        assert_eq!(change.repeat_days, None);
    }
}
