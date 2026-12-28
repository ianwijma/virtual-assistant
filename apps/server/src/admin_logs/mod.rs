//! The admin logs: the request timelines, the summoning decisions, the setting
//! changes with their undo, and the admin access log. Only an admin may read
//! them. `connection` hands every `logs.*` message to [`AdminLogs::handle`].

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use heem_core::character::TagStripper;
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::Actor;
use heem_core::ports::permission::Role;
use heem_core::settings::SettingOwner;
use heem_protocol::admin::{AdminRefused, AdminRefusedReason};
use heem_protocol::admin_logs::{
    AdminAccessKind, AdminAccessListed, ListAdminAccess, ListRequestTimelines, ListSettingChanges,
    ListSummoningDecisions, LogFilter, LogPagePosition, RequestTimelineEntry,
    RequestTimelineScreen, RequestTimelineStep, RequestTimelineToolCall, RequestTimelinesListed,
    RequestToolOutcome, RequestWords, SettingChangeLogEntry, SettingChangeUndone,
    SettingChangesListed, SummoningDecisionEntry, SummoningDecisionScore, SummoningDecisionsListed,
    UndoSettingChange,
};
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use rusqlite::{OptionalExtension, params};

use crate::access_log::AccessLog;
use crate::audit::SqliteAuditLog;
use crate::connection::Registry;
use crate::db::Database;
use crate::settings::{SettingsService, UndoError};
use crate::summoning::HEARD_WORDS_KEPT_MS;

/// The most entries one log read returns, newest first.
pub const LOG_PAGE_SIZE: usize = 200;

/// The handlers of the `logs.*` messages.
pub struct AdminLogs {
    clock: Arc<dyn Clock>,
    database: Database,
    settings: Arc<SettingsService>,
    access_log: AccessLog,
    registry: Arc<Registry>,
    audit: SqliteAuditLog,
    ids: Mutex<MessageIds>,
    /// Held around an undo, so the check and the write of two undos of the
    /// same change cannot interleave.
    undo_lock: tokio::sync::Mutex<()>,
    /// How many entries one read returns at most. A test sets a small one.
    page_size: usize,
}

impl AdminLogs {
    /// The log handlers over the services they read.
    pub fn new(
        database: Database,
        settings: Arc<SettingsService>,
        access_log: AccessLog,
        registry: Arc<Registry>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            clock,
            audit: SqliteAuditLog::new(database.clone()),
            database,
            settings,
            access_log,
            registry,
            ids: Mutex::new(MessageIds::new()),
            undo_lock: tokio::sync::Mutex::new(()),
            page_size: LOG_PAGE_SIZE,
        }
    }

    /// Handle a log message. `false` means it is not one.
    pub async fn handle(&self, actor: &Actor, envelope: &Envelope) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            "logs.list_timelines" => {
                let Some(message) = self.admin_message::<ListRequestTimelines>(actor, envelope)
                else {
                    return Ok(true);
                };
                let (timelines, older_entries_exist) = self.timelines(
                    &message.filter,
                    message.request_timeline_id,
                    message.before.as_ref(),
                )?;
                // Before the reply: without the entries nobody's words go out. A
                // guest is nobody, and has no entry.
                let read_people: BTreeSet<&PersonId> = timelines
                    .iter()
                    .filter(|one| one.words.is_some())
                    .filter_map(|one| one.person.as_ref())
                    .collect();
                self.access_log.note_all(
                    actor,
                    read_people,
                    AdminAccessKind::Read,
                    "logs.list_timelines",
                )?;
                self.reply(
                    actor,
                    re,
                    &RequestTimelinesListed {
                        timelines,
                        older_entries_exist,
                    },
                );
            }
            "logs.list_summoning" => {
                let Some(message) = self.admin_message::<ListSummoningDecisions>(actor, envelope)
                else {
                    return Ok(true);
                };
                let (decisions, older_entries_exist) =
                    self.summoning_decisions(&message.filter, message.before.as_ref())?;
                self.reply(
                    actor,
                    re,
                    &SummoningDecisionsListed {
                        decisions,
                        older_entries_exist,
                    },
                );
            }
            "logs.list_setting_changes" => {
                let Some(message) = self.admin_message::<ListSettingChanges>(actor, envelope)
                else {
                    return Ok(true);
                };
                let (changes, older_entries_exist) = self.setting_changes(
                    &message.filter,
                    message.setting_key.as_deref(),
                    message.setting_scope.as_deref(),
                    message.before.as_ref(),
                )?;
                self.reply(
                    actor,
                    re,
                    &SettingChangesListed {
                        changes,
                        older_entries_exist,
                    },
                );
            }
            "logs.undo_setting_change" => {
                let Some(message) = self.admin_message::<UndoSettingChange>(actor, envelope) else {
                    return Ok(true);
                };
                // One undo at a time, so two undos of the same change cannot
                // both pass the "undone already" check before either writes.
                let undo_guard = self.undo_lock.lock().await;
                // The role may have changed since the message was admitted:
                // check it again, fresh from the people table.
                if !self.is_admin_now(actor)? {
                    drop(undo_guard);
                    self.deny(actor, re, "only an admin may undo a setting change");
                    return Ok(true);
                }
                let undone = self.settings.undo(actor, message.setting_change_id).await;
                drop(undo_guard);
                match undone {
                    Ok(outcome) => {
                        // The undo is committed: a failed access note must not
                        // stop the wake or the reply.
                        if let Err(error) = self.note_undo(actor, message.setting_change_id) {
                            tracing::warn!(%error, "could not note the undo in the access log");
                        }
                        // Like a save from the panel: the connections sync the new value.
                        self.registry.wake_all();
                        self.reply(
                            actor,
                            re,
                            &SettingChangeUndone {
                                setting_change_id: message.setting_change_id,
                                undo_setting_change_id: outcome.setting_change_id,
                            },
                        )
                    }
                    Err(UndoError::NotFound) => self.refuse(
                        actor,
                        re,
                        AdminRefusedReason::NotFound,
                        Some("no such setting change".to_owned()),
                    ),
                    Err(UndoError::NotUndoable(reason)) => {
                        self.refuse(actor, re, AdminRefusedReason::InvalidValue, Some(reason))
                    }
                    Err(UndoError::Denied) => {
                        self.deny(actor, re, "this change may not be undone by you")
                    }
                    Err(UndoError::Port(error)) => return Err(error),
                }
            }
            "logs.list_admin_access" => {
                let Some(message) = self.admin_message::<ListAdminAccess>(actor, envelope) else {
                    return Ok(true);
                };
                let (entries, older_entries_exist) = self.access_log.list(
                    &message.filter,
                    message.before.as_ref(),
                    self.page_size,
                )?;
                self.reply(
                    actor,
                    re,
                    &AdminAccessListed {
                        entries,
                        older_entries_exist,
                    },
                );
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Note an undo in the access log when the setting belongs to another
    /// person, or to a device of another person. Household settings belong to
    /// no person.
    fn note_undo(&self, actor: &Actor, setting_change_id: i64) -> Result<(), PortError> {
        let Some(entry) = self.audit.entry(setting_change_id)? else {
            return Ok(());
        };
        let owner_person = match entry.owner {
            SettingOwner::Household => None,
            SettingOwner::Person(person) => Some(person),
            SettingOwner::Device(device) => self.database.with(|connection| {
                Ok(connection
                    .query_row(
                        "SELECT person_id FROM devices WHERE device_id = ?1",
                        params![device.0],
                        |row| row.get::<_, Option<String>>(0),
                    )
                    .optional()?
                    .flatten()
                    .map(PersonId))
            })?,
        };
        if let Some(person) = owner_person {
            self.access_log.note(
                actor,
                &person,
                AdminAccessKind::Change,
                "logs.undo_setting_change",
            );
        }
        Ok(())
    }

    /// The body of an admin-only message. `None` when the actor is no admin
    /// (the refusal is sent) or the body does not fit (it is logged).
    /// Whether the actor's person is an admin right now, read from the people
    /// table and not from the role captured when the connection was opened.
    fn is_admin_now(&self, actor: &Actor) -> Result<bool, PortError> {
        let Some(person) = &actor.person else {
            return Ok(false);
        };
        self.database.with(|connection| {
            let role = connection
                .query_row(
                    "SELECT role FROM people WHERE person_id = ?1 AND removed_at IS NULL",
                    params![person.0],
                    |row| row.get::<_, String>(0),
                )
                .optional()?;
            Ok(role.as_deref() == Some("admin"))
        })
    }

    fn admin_message<M: Message>(&self, actor: &Actor, envelope: &Envelope) -> Option<M> {
        if actor.role != Some(Role::Admin) {
            self.deny(actor, envelope.id, "only an admin may read the logs");
            return None;
        }
        match envelope.decode::<M>()? {
            Ok(message) => Some(message),
            Err(error) => {
                tracing::warn!("bad {}: {error}", envelope.kind);
                None
            }
        }
    }

    fn timelines(
        &self,
        filter: &LogFilter,
        only_id: Option<i64>,
        before: Option<&LogPagePosition>,
    ) -> Result<(Vec<RequestTimelineEntry>, bool), PortError> {
        let page_size = self.page_size;
        self.database.with(|connection| {
            let entries: Vec<RequestTimelineEntry> = if let Some(id) = only_id {
                // By its key: the filter's query would read the whole table for it.
                connection
                    .query_row(
                        "SELECT request_timeline_id, finished_at, device_id, person_id \
                         FROM request_timelines WHERE request_timeline_id = ?1",
                        params![id],
                        timeline_entry,
                    )
                    .optional()?
                    .into_iter()
                    .collect()
            } else {
                let mut select = connection.prepare(
                    "SELECT request_timeline_id, finished_at, device_id, person_id \
                     FROM request_timelines \
                     WHERE (?1 IS NULL OR finished_at >= ?1) \
                     AND (?2 IS NULL OR finished_at <= ?2) \
                     AND (?3 IS NULL OR person_id = ?3) \
                     AND (?4 IS NULL OR device_id = ?4) \
                     AND (?5 IS NULL OR finished_at < ?5 \
                          OR (finished_at = ?5 AND request_timeline_id < ?6)) \
                     ORDER BY finished_at DESC, request_timeline_id DESC \
                     LIMIT ?7",
                )?;
                let rows =
                    select.query_map(page_params(filter, before, page_size), timeline_entry)?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            let (mut entries, older_entries_exist) = split_page(entries, page_size);
            let mut steps = connection.prepare(
                "SELECT step_kind, at_ms FROM request_timeline_steps \
                 WHERE request_timeline_id = ?1 ORDER BY step_position",
            )?;
            let mut screens = connection.prepare(
                "SELECT screen_number, rounds_needed, shown_at_ms FROM request_timeline_screens \
                 WHERE request_timeline_id = ?1 ORDER BY screen_number",
            )?;
            let mut tool_calls = connection.prepare(
                "SELECT tool_name, started_at_ms, ended_at_ms, call_outcome \
                 FROM request_timeline_tool_calls \
                 WHERE request_timeline_id = ?1 ORDER BY call_number",
            )?;
            for entry in &mut entries {
                entry.words = words_of(connection, entry.request_timeline_id)?;
                entry.tool_calls = tool_calls
                    .query_map(params![entry.request_timeline_id], |row| {
                        Ok(RequestTimelineToolCall {
                            tool_name: row.get(0)?,
                            started_at_ms: row.get::<_, i64>(1)? as u64,
                            ended_at_ms: row.get::<_, i64>(2)? as u64,
                            outcome: tool_outcome(&row.get::<_, String>(3)?),
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                entry.screens = screens
                    .query_map(params![entry.request_timeline_id], |row| {
                        Ok(RequestTimelineScreen {
                            screen_number: row.get(0)?,
                            rounds_needed: row.get(1)?,
                            shown_at_ms: row.get::<_, i64>(2)? as u64,
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                entry.steps = steps
                    .query_map(params![entry.request_timeline_id], |row| {
                        Ok(RequestTimelineStep {
                            step_kind: row.get(0)?,
                            at_ms: row.get::<_, i64>(1)? as u64,
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                // Every spoken request has the end of its speech.
                let has = |kind: &str| entry.steps.iter().any(|step| step.step_kind == kind);
                entry.was_typed = has("assistant_asked") && !has("speech_stopped");
            }
            Ok((entries, older_entries_exist))
        })
    }

    fn summoning_decisions(
        &self,
        filter: &LogFilter,
        before: Option<&LogPagePosition>,
    ) -> Result<(Vec<SummoningDecisionEntry>, bool), PortError> {
        let page_size = self.page_size;
        // Older words are not shown, also when the clean-up has not removed them yet.
        let words_from = self.clock.now().0.saturating_sub(HEARD_WORDS_KEPT_MS);
        self.database.with(|connection| {
            let mut select = connection.prepare(
                "SELECT decision_id, decided_at, device_id, assistant_id, person_id, \
                        from_state, to_state, reason_code, reason_text, \
                        score_percent, needed_percent, heard_words \
                 FROM summoning_decisions \
                 LEFT JOIN summoning_decision_scores USING (decision_id) \
                 WHERE (?1 IS NULL OR decided_at >= ?1) \
                 AND (?2 IS NULL OR decided_at <= ?2) \
                 AND (?3 IS NULL OR person_id = ?3) \
                 AND (?4 IS NULL OR device_id = ?4) \
                 AND (?5 IS NULL OR decided_at < ?5 \
                      OR (decided_at = ?5 AND decision_id < ?6)) \
                 ORDER BY decided_at DESC, decision_id DESC \
                 LIMIT ?7",
            )?;
            let decisions = select
                .query_map(page_params(filter, before, page_size), |row| {
                    let decided_at: i64 = row.get(1)?;
                    let heard_words: Option<String> = row.get(11)?;
                    let score_percent: Option<u8> = row.get(9)?;
                    let score = match score_percent {
                        Some(score_percent) => Some(SummoningDecisionScore {
                            score_percent,
                            needed_percent: row.get(10)?,
                            heard_words: heard_words.filter(|_| decided_at >= words_from),
                        }),
                        None => None,
                    };
                    Ok(SummoningDecisionEntry {
                        decision_id: row.get(0)?,
                        decided_at: Timestamp(row.get(1)?),
                        device: DeviceId(row.get(2)?),
                        assistant: row.get::<_, Option<String>>(3)?.map(AssistantId),
                        person: row.get::<_, Option<String>>(4)?.map(PersonId),
                        from_state: row.get(5)?,
                        to_state: row.get(6)?,
                        reason_code: row.get(7)?,
                        reason_text: row.get(8)?,
                        score,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(split_page(decisions, page_size))
        })
    }

    /// The person filter is the person who changed the setting. The device
    /// filter is the device the change was made from. Read-only over
    /// `setting_changes`, with every filter in SQL so a page is exact.
    fn setting_changes(
        &self,
        filter: &LogFilter,
        setting_key: Option<&str>,
        setting_scope: Option<&str>,
        before: Option<&LogPagePosition>,
    ) -> Result<(Vec<SettingChangeLogEntry>, bool), PortError> {
        let page_size = self.page_size;
        self.database.with(|connection| {
            let mut select = connection.prepare(
                "SELECT setting_change_id, changed_at, changed_by_person_id, \
                        changed_from_device_id, setting_scope, owner_key, setting_key, \
                        old_value_json, new_value_json, undoable, not_undoable_reason, \
                        undoes_setting_change_id, \
                        EXISTS (SELECT 1 FROM setting_changes later \
                                WHERE later.undoes_setting_change_id = \
                                      setting_changes.setting_change_id) \
                 FROM setting_changes \
                 WHERE (?1 IS NULL OR changed_at >= ?1) \
                 AND (?2 IS NULL OR changed_at <= ?2) \
                 AND (?3 IS NULL OR changed_by_person_id = ?3) \
                 AND (?4 IS NULL OR changed_from_device_id = ?4) \
                 AND (?5 IS NULL OR changed_at < ?5 \
                      OR (changed_at = ?5 AND setting_change_id < ?6)) \
                 AND (?8 IS NULL OR setting_key = ?8) \
                 AND (?9 IS NULL OR setting_scope = ?9) \
                 ORDER BY changed_at DESC, setting_change_id DESC \
                 LIMIT ?7",
            )?;
            let (since, until, person, device, before_at, before_id, limit) =
                page_params(filter, before, page_size);
            let changes = select
                .query_map(
                    params![
                        since,
                        until,
                        person,
                        device,
                        before_at,
                        before_id,
                        limit,
                        setting_key,
                        setting_scope
                    ],
                    |row| {
                        Ok(SettingChangeLogEntry {
                            setting_change_id: row.get(0)?,
                            changed_at: Timestamp(row.get(1)?),
                            changed_by: row.get::<_, Option<String>>(2)?.map(PersonId),
                            changed_from_device: row.get::<_, Option<String>>(3)?.map(DeviceId),
                            setting_scope: row.get(4)?,
                            owner_key: row.get(5)?,
                            setting_key: row.get(6)?,
                            old_value: json_column(row, 7)?,
                            new_value: json_column(row, 8)?.unwrap_or(serde_json::Value::Null),
                            undoable: row.get(9)?,
                            not_undoable_reason: row.get(10)?,
                            undoes_setting_change_id: row.get(11)?,
                            undone: row.get(12)?,
                        })
                    },
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(split_page(changes, page_size))
        })
    }

    /// Send a reply to the device that asked.
    fn reply<M: Message>(&self, actor: &Actor, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_device(&actor.device, envelope);
        }
    }

    fn refuse(
        &self,
        actor: &Actor,
        re: MessageId,
        reason: AdminRefusedReason,
        detail: Option<String>,
    ) {
        self.reply(actor, re, &AdminRefused { reason, detail });
    }

    fn deny(&self, actor: &Actor, re: MessageId, reason: &str) {
        self.reply(
            actor,
            re,
            &PermissionDenied {
                reason: reason.to_string(),
            },
        );
    }
}

/// A row of `request_timelines`, without what its other tables hold.
fn timeline_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<RequestTimelineEntry> {
    Ok(RequestTimelineEntry {
        request_timeline_id: row.get(0)?,
        finished_at: Timestamp(row.get(1)?),
        device: row.get::<_, Option<String>>(2)?.map(DeviceId),
        person: row.get::<_, Option<String>>(3)?.map(PersonId),
        steps: Vec::new(),
        screens: Vec::new(),
        tool_calls: Vec::new(),
        was_typed: false,
        words: None,
    })
}

/// The most characters of what was asked, and of the answer, that the request list gets.
const WORDS_CHARS_MAX: usize = 2_000;

/// The words of a request, read from its conversation: what the person said, and what the
/// assistant said until the person's next words. None when the conversation does not have
/// them, and while the person is removed: a restore brings them back.
fn words_of(
    connection: &rusqlite::Connection,
    request_timeline_id: i64,
) -> rusqlite::Result<Option<RequestWords>> {
    let found = connection
        .query_row(
            // What the person saw as their words. A press on a card showed none: the list
            // then has what the model was told of it.
            "SELECT entry.conversation_id, entry.entry_number, \
                    coalesce(nullif(entry.shown_text, ''), entry.entry_text), \
                    (SELECT min(later.entry_number) FROM conversation_entries later \
                     WHERE later.conversation_id = entry.conversation_id \
                     AND later.entry_number > entry.entry_number AND later.role = 'user') \
             FROM request_timeline_conversations place \
             JOIN conversation_entries entry \
                 ON entry.conversation_id = place.conversation_id \
                 AND entry.entry_number = place.words_entry_number \
             WHERE place.request_timeline_id = ?1 \
             AND NOT EXISTS (SELECT 1 FROM request_timelines timeline \
                             JOIN people ON people.person_id = timeline.person_id \
                             WHERE timeline.request_timeline_id = ?1 \
                             AND people.removed_at IS NOT NULL)",
            params![request_timeline_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((conversation_id, entry_number, asked, next_words)) = found else {
        return Ok(None);
    };
    let answers = connection
        .prepare(
            "SELECT entry_text FROM conversation_entries \
             WHERE conversation_id = ?1 AND entry_number > ?2 \
             AND (?3 IS NULL OR entry_number < ?3) \
             AND role = 'assistant' AND entry_text <> '' ORDER BY entry_number",
        )?
        .query_map(params![conversation_id, entry_number, next_words], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let cut = |text: &str| text.trim().chars().take(WORDS_CHARS_MAX).collect();
    Ok(Some(RequestWords {
        asked_text: cut(&asked),
        answer_text: cut(&without_tags(&answers.join(" "))),
    }))
}

/// The answer as it was shown: a typed one is saved with its reply tags, such as `[[smile]]`.
pub(crate) fn without_tags(answer: &str) -> String {
    let mut stripper = TagStripper::new();
    let mut shown = stripper.push(answer).text;
    shown.push_str(&stripper.finish().text);
    shown
}

/// A stored outcome of a tool. The table allows no other.
fn tool_outcome(stored: &str) -> RequestToolOutcome {
    match stored {
        "done" => RequestToolOutcome::Done,
        "refused" => RequestToolOutcome::Refused,
        "timed_out" => RequestToolOutcome::TimedOut,
        "approval_needed" => RequestToolOutcome::ApprovalNeeded,
        "cut_off" => RequestToolOutcome::CutOff,
        _ => RequestToolOutcome::Failed,
    }
}

/// A column that holds JSON text, or nothing.
fn json_column(
    row: &rusqlite::Row<'_>,
    column: usize,
) -> rusqlite::Result<Option<serde_json::Value>> {
    let text: Option<String> = row.get(column)?;
    text.map(|text| {
        serde_json::from_str(&text).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                column,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })
    })
    .transpose()
}

/// The bound values of [`page_params`].
pub(crate) type PageParams<'a> = (
    Option<i64>,
    Option<i64>,
    Option<&'a String>,
    Option<&'a String>,
    Option<i64>,
    Option<i64>,
    i64,
);

/// The values of a filter and a page, in the order the queries bind them: the
/// four filter values, the time and the id of the `before` position, and one
/// more than the page size, so that an extra row shows older entries exist.
pub(crate) fn page_params<'a>(
    filter: &'a LogFilter,
    before: Option<&LogPagePosition>,
    page_size: usize,
) -> PageParams<'a> {
    (
        filter.since.map(|time| time.0),
        filter.until.map(|time| time.0),
        filter.person.as_ref().map(|person| &person.0),
        filter.device.as_ref().map(|device| &device.0),
        before.map(|position| position.at.0),
        before.map(|position| position.entry_id),
        page_size as i64 + 1,
    )
}

/// Cut the extra row a page was fetched with. The flag says whether older
/// entries exist.
pub(crate) fn split_page<T>(mut rows: Vec<T>, page_size: usize) -> (Vec<T>, bool) {
    let older_entries_exist = rows.len() > page_size;
    rows.truncate(page_size);
    (rows, older_entries_exist)
}

#[cfg(test)]
mod tests;
