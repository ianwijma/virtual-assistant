//! The admin logs: the request timelines, the summoning decisions, the setting
//! changes with their undo, and the admin access log. Only an admin may read
//! them. `connection` hands every `logs.*` message to [`AdminLogs::handle`].

use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_core::ports::permission::Role;
use heem_core::settings::SettingOwner;
use heem_protocol::admin::{AdminRefused, AdminRefusedReason};
use heem_protocol::admin_logs::{
    AdminAccessKind, AdminAccessListed, ListAdminAccess, ListRequestTimelines, ListSettingChanges,
    ListSummoningDecisions, LogFilter, RequestTimelineEntry, RequestTimelineStep,
    RequestTimelinesListed, SettingChangeLogEntry, SettingChangeUndone, SettingChangesListed,
    SummoningDecisionEntry, SummoningDecisionsListed, UndoSettingChange,
};
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use rusqlite::{OptionalExtension, params};

use crate::access_log::AccessLog;
use crate::audit::{AuditFilter, SqliteAuditLog};
use crate::connection::Registry;
use crate::db::Database;
use crate::settings::store::owner_columns;
use crate::settings::{SettingsService, UndoError};

/// The handlers of the `logs.*` messages.
pub struct AdminLogs {
    database: Database,
    settings: Arc<SettingsService>,
    access_log: AccessLog,
    registry: Arc<Registry>,
    audit: SqliteAuditLog,
    ids: Mutex<MessageIds>,
    /// Held around an undo, so the check and the write of two undos of the
    /// same change cannot interleave.
    undo_lock: tokio::sync::Mutex<()>,
}

impl AdminLogs {
    /// The log handlers over the services they read.
    pub fn new(
        database: Database,
        settings: Arc<SettingsService>,
        access_log: AccessLog,
        registry: Arc<Registry>,
    ) -> Self {
        Self {
            audit: SqliteAuditLog::new(database.clone()),
            database,
            settings,
            access_log,
            registry,
            ids: Mutex::new(MessageIds::new()),
            undo_lock: tokio::sync::Mutex::new(()),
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
                let timelines = self.timelines(&message.filter)?;
                self.reply(actor, re, &RequestTimelinesListed { timelines });
            }
            "logs.list_summoning" => {
                let Some(message) = self.admin_message::<ListSummoningDecisions>(actor, envelope)
                else {
                    return Ok(true);
                };
                let decisions = self.summoning_decisions(&message.filter)?;
                self.reply(actor, re, &SummoningDecisionsListed { decisions });
            }
            "logs.list_setting_changes" => {
                let Some(message) = self.admin_message::<ListSettingChanges>(actor, envelope)
                else {
                    return Ok(true);
                };
                let changes =
                    self.setting_changes(&message.filter, message.setting_key.as_deref())?;
                self.reply(actor, re, &SettingChangesListed { changes });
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
                let entries = self.access_log.list(&message.filter)?;
                self.reply(actor, re, &AdminAccessListed { entries });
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

    fn timelines(&self, filter: &LogFilter) -> Result<Vec<RequestTimelineEntry>, PortError> {
        self.database.with(|connection| {
            let mut entries: Vec<RequestTimelineEntry> = {
                let mut select = connection.prepare(
                    "SELECT request_timeline_id, finished_at, device_id, person_id \
                     FROM request_timelines \
                     WHERE (?1 IS NULL OR finished_at >= ?1) \
                     AND (?2 IS NULL OR finished_at <= ?2) \
                     AND (?3 IS NULL OR person_id = ?3) \
                     AND (?4 IS NULL OR device_id = ?4) \
                     ORDER BY request_timeline_id DESC",
                )?;
                let rows = select.query_map(filter_params(filter), |row| {
                    Ok(RequestTimelineEntry {
                        request_timeline_id: row.get(0)?,
                        finished_at: Timestamp(row.get(1)?),
                        device: row.get::<_, Option<String>>(2)?.map(DeviceId),
                        person: row.get::<_, Option<String>>(3)?.map(PersonId),
                        steps: Vec::new(),
                    })
                })?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            let mut steps = connection.prepare(
                "SELECT step_kind, at_ms FROM request_timeline_steps \
                 WHERE request_timeline_id = ?1 ORDER BY step_position",
            )?;
            for entry in &mut entries {
                entry.steps = steps
                    .query_map(params![entry.request_timeline_id], |row| {
                        Ok(RequestTimelineStep {
                            step_kind: row.get(0)?,
                            at_ms: row.get::<_, i64>(1)? as u64,
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
            }
            Ok(entries)
        })
    }

    fn summoning_decisions(
        &self,
        filter: &LogFilter,
    ) -> Result<Vec<SummoningDecisionEntry>, PortError> {
        self.database.with(|connection| {
            let mut select = connection.prepare(
                "SELECT decision_id, decided_at, device_id, assistant_id, person_id, \
                        from_state, to_state, reason_code, reason_text \
                 FROM summoning_decisions \
                 WHERE (?1 IS NULL OR decided_at >= ?1) \
                 AND (?2 IS NULL OR decided_at <= ?2) \
                 AND (?3 IS NULL OR person_id = ?3) \
                 AND (?4 IS NULL OR device_id = ?4) \
                 ORDER BY decision_id DESC",
            )?;
            select
                .query_map(filter_params(filter), |row| {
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
                    })
                })?
                .collect()
        })
    }

    /// The person filter is the person who changed the setting. The device
    /// filter is applied here, on the device the change was made from.
    fn setting_changes(
        &self,
        filter: &LogFilter,
        setting_key: Option<&str>,
    ) -> Result<Vec<SettingChangeLogEntry>, PortError> {
        let entries = self.audit.list(&AuditFilter {
            person: filter.person.clone(),
            setting_key: setting_key.map(str::to_owned),
            since: filter.since,
            until: filter.until,
        })?;
        let mut changes = Vec::new();
        for entry in entries {
            if filter
                .device
                .as_ref()
                .is_some_and(|device| entry.changed_from_device.as_ref() != Some(device))
            {
                continue;
            }
            let (setting_scope, owner_key) = owner_columns(&entry.owner);
            changes.push(SettingChangeLogEntry {
                setting_change_id: entry.setting_change_id,
                changed_at: entry.changed_at,
                changed_by: entry.changed_by,
                changed_from_device: entry.changed_from_device,
                setting_scope: setting_scope.to_owned(),
                owner_key,
                setting_key: entry.setting_key,
                old_value: entry.old_value,
                new_value: entry.new_value,
                undoable: entry.undoable,
                not_undoable_reason: entry.not_undoable_reason,
                undoes_setting_change_id: entry.undoes,
                undone: self.audit.is_undone(entry.setting_change_id)?,
            });
        }
        Ok(changes)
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

/// The four values of a filter, in the order the queries bind them.
fn filter_params(
    filter: &LogFilter,
) -> (Option<i64>, Option<i64>, Option<&String>, Option<&String>) {
    (
        filter.since.map(|time| time.0),
        filter.until.map(|time| time.0),
        filter.person.as_ref().map(|person| &person.0),
        filter.device.as_ref().map(|device| &device.0),
    )
}

#[cfg(test)]
mod tests;
