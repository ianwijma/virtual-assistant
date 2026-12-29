//! What an admin reads in the logs: the request timelines, the summoning
//! decisions, the setting changes (with undo) and the admin access log.
//!
//! Every message here is for admins only. A refusal for lack of rights is
//! `permission.denied`. Any other failure is `admin.refused`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{AssistantId, DeviceId, PersonId, Timestamp};

// ---------------------------------------------------------------------------
// Shared types.
// ---------------------------------------------------------------------------

/// Which entries of a log to return. Every field is optional. Entries must
/// match all the fields that are set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LogFilter {
    /// Only entries at or after this time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub since: Option<Timestamp>,
    /// Only entries at or before this time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub until: Option<Timestamp>,
    /// Only entries of this person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person: Option<PersonId>,
    /// Only entries of this device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<DeviceId>,
}

/// A place in a log, to ask for the page after it. It is the time and the id
/// of the last entry of the previous page. The id breaks a tie between
/// entries of the same time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LogPagePosition {
    /// The time of the entry.
    pub at: Timestamp,
    /// The id of the entry.
    #[ts(type = "number")]
    pub entry_id: i64,
}

/// One step of a request timeline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RequestTimelineStep {
    /// What the step was, for example `speech_ended`.
    pub step_kind: String,
    /// When the step happened, in milliseconds from the start of the request.
    #[ts(type = "number")]
    pub at_ms: u64,
}

/// A card an assistant showed in a request. It says nothing about what was on
/// the card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RequestTimelineScreen {
    /// 1 for the first card of the request.
    pub screen_number: u32,
    /// How many times the model wrote it before it checked out.
    pub rounds_needed: u32,
    /// When it was shown, in milliseconds from the start of the request.
    #[ts(type = "number")]
    pub shown_at_ms: u64,
}

/// How the use of a tool ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RequestToolOutcome {
    /// It did its work.
    Done,
    /// It gave an error.
    Failed,
    /// A check said no.
    Refused,
    /// It took longer than it may.
    TimedOut,
    /// It needed an approval, and did not run in this request. What became of the
    /// approval is not said here.
    ApprovalNeeded,
    /// The request ended while it ran.
    CutOff,
}

/// A tool an assistant used in a request. It never says what the tool was given
/// or gave back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RequestTimelineToolCall {
    /// The tool's name, such as `timer_set`.
    pub tool_name: String,
    /// When it started, in milliseconds from the start of the request.
    #[ts(type = "number")]
    pub started_at_ms: u64,
    /// When it ended, on the same clock.
    #[ts(type = "number")]
    pub ended_at_ms: u64,
    /// How it ended.
    pub outcome: RequestToolOutcome,
}

/// What was said in a request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RequestWords {
    /// What the person said or typed.
    pub asked_text: String,
    /// What the assistant answered: of a spoken answer the part that was heard.
    /// Empty when it did not.
    pub answer_text: String,
}

/// One finished request, with the time each step took.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RequestTimelineEntry {
    /// The id of the timeline.
    #[ts(type = "number")]
    pub request_timeline_id: i64,
    /// When the request finished.
    pub finished_at: Timestamp,
    /// The device the request came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device: Option<DeviceId>,
    /// The person who made the request, when it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person: Option<PersonId>,
    /// The steps, in the order they happened.
    pub steps: Vec<RequestTimelineStep>,
    /// The cards an assistant showed, in order. Empty when it showed none.
    pub screens: Vec<RequestTimelineScreen>,
    /// The tools an assistant used, in the order they started.
    pub tool_calls: Vec<RequestTimelineToolCall>,
    /// The person typed it.
    pub was_typed: bool,
    /// The words, as long as the conversation has them. Without them for a voice
    /// that was refused, words about an email, and a request from before words
    /// were kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub words: Option<RequestWords>,
}

/// One decision of the summoner: which assistant answers, or why none does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SummoningDecisionEntry {
    /// The id of the decision.
    #[ts(type = "number")]
    pub decision_id: i64,
    /// When it was decided.
    pub decided_at: Timestamp,
    /// The device that was asked.
    pub device: DeviceId,
    /// The assistant that was summoned, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assistant: Option<AssistantId>,
    /// The person who was recognised, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person: Option<PersonId>,
    /// The state before the decision.
    pub from_state: String,
    /// The state after the decision.
    pub to_state: String,
    /// The reason, as a code.
    pub reason_code: String,
    /// The reason, as text an admin can read.
    pub reason_text: String,
    /// How close the wake word or the voice was, when the decision compared one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub score: Option<SummoningDecisionScore>,
}

/// How close a wake word or a voice was, and how close it had to be.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SummoningDecisionScore {
    /// How close it was, in hundredths.
    pub score_percent: u8,
    /// The lowest score that was enough then, in hundredths.
    pub needed_percent: u8,
    /// The few words that were compared with the wake word. Not there for a voice, nor once
    /// the words are 30 days old.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub heard_words: Option<String>,
}

/// One change of a setting, as the log shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SettingChangeLogEntry {
    /// The id of the change.
    #[ts(type = "number")]
    pub setting_change_id: i64,
    /// When the setting changed.
    pub changed_at: Timestamp,
    /// The person who changed it, when it was a person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub changed_by: Option<PersonId>,
    /// The device the change was made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub changed_from_device: Option<DeviceId>,
    /// Whose setting it is: `household`, `person` or `device`.
    pub setting_scope: String,
    /// The person or device the setting belongs to. Empty for the household.
    pub owner_key: String,
    /// The key of the setting.
    pub setting_key: String,
    /// The value before the change. Absent when the setting was not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub old_value: Option<serde_json::Value>,
    /// The value after the change, as JSON.
    #[ts(type = "unknown")]
    pub new_value: serde_json::Value,
    /// Whether the change can be undone.
    pub undoable: bool,
    /// Why it cannot be undone, when it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub not_undoable_reason: Option<String>,
    /// The change this one undoes, when it is an undo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub undoes_setting_change_id: Option<i64>,
    /// Whether a later change undid this one.
    pub undone: bool,
}

/// What an admin did to another person's things.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AdminAccessKind {
    /// The admin looked at it.
    Read,
    /// The admin changed it.
    Change,
}

/// One time an admin looked at or changed another person's things.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminAccessEntry {
    /// The id of the entry.
    #[ts(type = "number")]
    pub admin_access_entry_id: i64,
    /// When it happened.
    pub accessed_at: Timestamp,
    /// The admin who acted.
    pub admin_person: PersonId,
    /// The device the admin acted from.
    pub admin_device: DeviceId,
    /// The person whose things were read or changed.
    pub accessed_person: PersonId,
    /// Whether the admin read or changed.
    pub access_kind: AdminAccessKind,
    /// The message the admin sent, for example `people.get`.
    pub request_type: String,
}

// ---------------------------------------------------------------------------
// Request timelines.
// ---------------------------------------------------------------------------

/// Device to server: the request timelines that match the filter, newest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ListRequestTimelines {
    /// Which timelines to return.
    pub filter: LogFilter,
    /// Only this one, for the page of a request that is not in the list yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub request_timeline_id: Option<i64>,
    /// Only timelines older than this position: the last entry of the
    /// previous page. Without it the newest page is returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<LogPagePosition>,
}

impl Message for ListRequestTimelines {
    const TYPE: &'static str = "logs.list_timelines";
}

/// Server to device: the request timelines. Answers `logs.list_timelines`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RequestTimelinesListed {
    /// The timelines.
    pub timelines: Vec<RequestTimelineEntry>,
    /// Whether older timelines exist than the last one returned.
    pub older_entries_exist: bool,
}

impl Message for RequestTimelinesListed {
    const TYPE: &'static str = "logs.timelines";
}

// ---------------------------------------------------------------------------
// Summoning decisions.
// ---------------------------------------------------------------------------

/// Device to server: the summoning decisions that match the filter, newest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ListSummoningDecisions {
    /// Which decisions to return.
    pub filter: LogFilter,
    /// Only decisions older than this position: the last entry of the
    /// previous page. Without it the newest page is returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<LogPagePosition>,
}

impl Message for ListSummoningDecisions {
    const TYPE: &'static str = "logs.list_summoning";
}

/// Server to device: the summoning decisions. Answers `logs.list_summoning`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SummoningDecisionsListed {
    /// The decisions.
    pub decisions: Vec<SummoningDecisionEntry>,
    /// Whether older decisions exist than the last one returned.
    pub older_entries_exist: bool,
}

impl Message for SummoningDecisionsListed {
    const TYPE: &'static str = "logs.summoning";
}

// ---------------------------------------------------------------------------
// Setting changes.
// ---------------------------------------------------------------------------

/// Device to server: the setting changes that match the filter, newest first.
/// The person filter matches the person who changed the setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ListSettingChanges {
    /// Which changes to return.
    pub filter: LogFilter,
    /// Only changes of the setting with this key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub setting_key: Option<String>,
    /// Only changes of settings that belong to this: `household`, `person` or
    /// `device`, as in [`SettingChangeLogEntry::setting_scope`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub setting_scope: Option<String>,
    /// Only changes older than this position: the last entry of the
    /// previous page. Without it the newest page is returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<LogPagePosition>,
}

impl Message for ListSettingChanges {
    const TYPE: &'static str = "logs.list_setting_changes";
}

/// Server to device: the setting changes. Answers `logs.list_setting_changes`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SettingChangesListed {
    /// The changes.
    pub changes: Vec<SettingChangeLogEntry>,
    /// Whether older changes exist than the last one returned.
    pub older_entries_exist: bool,
}

impl Message for SettingChangesListed {
    const TYPE: &'static str = "logs.setting_changes";
}

/// Device to server: undo a setting change. The setting gets its old value
/// back, and the undo is logged as a change of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UndoSettingChange {
    /// The change to undo.
    #[ts(type = "number")]
    pub setting_change_id: i64,
}

impl Message for UndoSettingChange {
    const TYPE: &'static str = "logs.undo_setting_change";
}

/// Server to device: the change was undone. Answers `logs.undo_setting_change`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SettingChangeUndone {
    /// The change that was undone.
    #[ts(type = "number")]
    pub setting_change_id: i64,
    /// The new change that holds the undo.
    #[ts(type = "number")]
    pub undo_setting_change_id: i64,
}

impl Message for SettingChangeUndone {
    const TYPE: &'static str = "logs.setting_change_undone";
}

// ---------------------------------------------------------------------------
// Admin access.
// ---------------------------------------------------------------------------

/// Device to server: the admin access entries that match the filter, newest
/// first. The person filter matches the admin who acted and the person whose
/// things were read or changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ListAdminAccess {
    /// Which entries to return.
    pub filter: LogFilter,
    /// Only entries older than this position: the last entry of the
    /// previous page. Without it the newest page is returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<LogPagePosition>,
}

impl Message for ListAdminAccess {
    const TYPE: &'static str = "logs.list_admin_access";
}

/// Server to device: the admin access entries. Answers `logs.list_admin_access`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AdminAccessListed {
    /// The entries.
    pub entries: Vec<AdminAccessEntry>,
    /// Whether older entries exist than the last one returned.
    pub older_entries_exist: bool,
}

impl Message for AdminAccessListed {
    const TYPE: &'static str = "logs.admin_access";
}
