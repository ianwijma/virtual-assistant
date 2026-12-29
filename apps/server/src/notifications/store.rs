//! The hub's records, kept in the server's database.

use heem_core::notifications::{
    AnswerRecord, DeliveryRecord, HubRecords, NotificationRecord, QueuedMessage, QueuedRecord,
    SourceRequestRecord, UnconfirmedMessage, UnconfirmedRecord,
};
use heem_core::ports::PortError;
use heem_protocol::ids::{AssistantId, DeviceId, ListId, PersonId, TimerId, Timestamp};
use heem_protocol::notifications::{
    ApprovalView, ApprovalViewRow, ApprovalViewValue, Arrival, DeliveryId, ForwardOrigin, ListRef,
    Notification, NotificationId, NotificationOwner, SourceActionRequested, SourceRequest,
    TimerRingRef,
};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::db::Database;

const TYPE_DELIVERED: &str = "notifications.delivered";
const TYPE_CHANGED: &str = "notifications.changed";
const TYPE_REMOVED: &str = "notifications.removed";
const TYPE_SOURCE_ACTION: &str = "notifications.source_action";

/// The notification tables of the database.
///
/// `save` rewrites every row each time: simple, and fine while a household has
/// few notifications. A later version may write only what changed.
pub struct SqliteNotificationStore {
    db: Database,
}

impl SqliteNotificationStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Everything that was saved.
    ///
    /// `latest_now` is not stored: the service sets it to the time of loading.
    pub fn load(&self) -> Result<HubRecords, PortError> {
        self.db.with(|connection| {
            Ok(HubRecords {
                notifications: load_notifications(connection)?,
                held: load_held(connection)?,
                unconfirmed: load_unconfirmed(connection)?,
                source_requests: load_source_requests(connection)?,
                queued: load_queued(connection)?,
                latest_now: Timestamp(0),
            })
        })
    }

    /// Replace what is saved with `records`, in one transaction.
    pub fn save(&self, records: &HubRecords) -> Result<(), PortError> {
        self.save_with(records, |_| Ok(()))
    }

    /// The feedback report a notification is about, if it is about one.
    pub fn feedback_report(
        &self,
        notification: &NotificationId,
    ) -> Result<Option<String>, PortError> {
        self.db
            .with(|connection| feedback_report_of(connection, &notification.0))
    }

    /// Replace what is saved with `records`, and run `also` in the same
    /// transaction: both are stored, or neither.
    pub fn save_with(
        &self,
        records: &HubRecords,
        also: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<()>,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            also(&transaction)?;
            // The answers, snoozes, forwarded sources, seen marks, reached people
            // and deliveries go with them (cascade; foreign keys are on).
            transaction.execute("DELETE FROM notifications", [])?;
            transaction.execute("DELETE FROM notification_queued_messages", [])?;
            transaction.execute("DELETE FROM notification_unconfirmed_deliveries", [])?;
            transaction.execute("DELETE FROM notification_source_requests", [])?;
            for SourceRequestRecord { device, action } in &records.source_requests {
                let (request_type, reply_text) = match &action.request {
                    SourceRequest::Open => ("open", None),
                    SourceRequest::Reply { text } => ("reply", Some(text)),
                };
                transaction.execute(
                    "INSERT INTO notification_source_requests \
                     (delivery_id, notification_id, device_id, application_name, source_key, \
                     request_type, reply_text) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        action.delivery_id.0,
                        action.notification_id.0,
                        device.0,
                        action.application,
                        action.source_key,
                        request_type,
                        reply_text
                    ],
                )?;
            }
            for record in &records.notifications {
                insert_notification(&transaction, record)?;
            }
            for held in &records.held {
                transaction.execute(
                    "INSERT INTO notification_deliveries \
                     (notification_id, device_id, delivery_state, arrival) \
                     VALUES (?1, ?2, 'held', ?3)",
                    params![
                        held.notification_id.0,
                        held.device.0,
                        enum_text(&held.arrival)
                    ],
                )?;
            }
            // In the order they were first sent: they are sent again in it.
            for unconfirmed in &records.unconfirmed {
                let (message_type, arrival) = match unconfirmed.message {
                    UnconfirmedMessage::Delivered { arrival } => {
                        ("delivered", Some(enum_text(&arrival)))
                    }
                    UnconfirmedMessage::Changed => ("changed", None),
                    UnconfirmedMessage::Removed => ("removed", None),
                };
                transaction.execute(
                    "INSERT INTO notification_unconfirmed_deliveries \
                     (delivery_id, notification_id, device_id, message_type, arrival, \
                     live_tries) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        unconfirmed.delivery_id.0,
                        unconfirmed.notification_id.0,
                        unconfirmed.device.0,
                        message_type,
                        arrival,
                        unconfirmed.live_tries
                    ],
                )?;
            }
            for queued in &records.queued {
                let (message_type, message_body) = queued_message_json(&queued.message);
                transaction.execute(
                    "INSERT INTO notification_queued_messages \
                     (device_id, message_type, message_body) VALUES (?1, ?2, ?3)",
                    params![queued.device.0, message_type, message_body],
                )?;
            }
            transaction.commit()
        })
    }
}

fn insert_notification(
    transaction: &Transaction<'_>,
    record: &NotificationRecord,
) -> rusqlite::Result<()> {
    let n = &record.notification;
    let owner = match &n.owner {
        NotificationOwner::Person { person } => Some(person.0.as_str()),
        NotificationOwner::Household => None,
    };
    let origin = n.forwarded_from.as_ref();
    transaction.execute(
        "INSERT INTO notifications (notification_id, owner_person_id, notification_kind, \
         source_name, title, body, arrived_at, section, needs_answer) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            n.notification_id.0,
            owner,
            enum_text(&n.kind),
            n.source_name,
            n.title,
            n.body,
            n.arrived_at.0,
            enum_text(&n.section),
            n.needs_answer,
        ],
    )?;
    if let Some(answer_text) = &n.answer_text {
        let (answered_by, answered_at) = match &record.answer {
            Some(answer) => (
                answer.answered_by.as_ref().map(|person| person.0.as_str()),
                answer.answered_at,
            ),
            None => (None, n.arrived_at),
        };
        transaction.execute(
            "INSERT INTO notification_answers \
             (notification_id, answered_by_person_id, answered_at, answer_text) \
             VALUES (?1, ?2, ?3, ?4)",
            params![n.notification_id.0, answered_by, answered_at.0, answer_text],
        )?;
    }
    if let Some(settled_at) = record.settled_at {
        transaction.execute(
            "INSERT INTO notification_settlements (notification_id, settled_at) VALUES (?1, ?2)",
            params![n.notification_id.0, settled_at.0],
        )?;
    }
    if record.may_hold_code {
        transaction.execute(
            "INSERT INTO notification_possible_code_marks (notification_id) VALUES (?1)",
            [&n.notification_id.0],
        )?;
    }
    if let Some(assistant) = &record.sent_by_assistant {
        transaction.execute(
            "INSERT INTO notification_sending_assistants (notification_id, assistant_id) \
             VALUES (?1, ?2)",
            params![n.notification_id.0, assistant.0],
        )?;
    }
    if let Some(until) = n.snoozed_until {
        transaction.execute(
            "INSERT INTO notification_snoozes (notification_id, snoozed_until) VALUES (?1, ?2)",
            params![n.notification_id.0, until.0],
        )?;
    }
    if n.has_login_code {
        transaction.execute(
            "INSERT INTO notification_login_code_marks (notification_id) VALUES (?1)",
            [&n.notification_id.0],
        )?;
    }
    if n.reply_may_have_gone_out {
        transaction.execute(
            "INSERT INTO notification_maybe_sent_reply_marks (notification_id) VALUES (?1)",
            [&n.notification_id.0],
        )?;
    }
    if let Some(ring) = &n.timer_ring {
        transaction.execute(
            "INSERT INTO notification_timer_rings (notification_id, timer_id, due_at) \
             VALUES (?1, ?2, ?3)",
            params![n.notification_id.0, ring.timer_id.0, ring.due_at.0],
        )?;
    }
    if let Some(view) = &n.approval_view {
        transaction.execute(
            "INSERT INTO notification_approval_views (notification_id, assistant_name, \
             tool_name, tool_description) VALUES (?1, ?2, ?3, ?4)",
            params![
                n.notification_id.0,
                view.assistant_name,
                view.tool_name,
                view.tool_description
            ],
        )?;
        for (row_position, row) in view.rows.iter().enumerate() {
            transaction.execute(
                "INSERT INTO notification_approval_view_rows (notification_id, row_position, \
                 row_label, label_is_exact_name) VALUES (?1, ?2, ?3, ?4)",
                params![
                    n.notification_id.0,
                    row_position as i64,
                    row.label,
                    row.label_is_exact_name
                ],
            )?;
            for (value_position, value) in row.values.iter().enumerate() {
                transaction.execute(
                    "INSERT INTO notification_approval_view_values (notification_id, \
                     row_position, value_position, value_kind, value_text) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        n.notification_id.0,
                        row_position as i64,
                        value_position as i64,
                        enum_text(&value.value_kind),
                        value.value_text
                    ],
                )?;
            }
        }
    }
    if let Some(list) = &n.list_ref {
        transaction.execute(
            "INSERT INTO notification_list_refs (notification_id, list_id) VALUES (?1, ?2)",
            params![n.notification_id.0, list.list_id.0],
        )?;
    }
    if let Some(report_key) = &n.feedback_report_key {
        transaction.execute(
            "INSERT INTO notification_feedback_reports (notification_id, report_key) \
             VALUES (?1, ?2)",
            params![n.notification_id.0, report_key],
        )?;
    }
    if let Some(origin) = origin {
        transaction.execute(
            "INSERT INTO notification_forwarded_sources (notification_id, origin_device_id, \
             origin_application, origin_source_key, waiting_for_source) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                n.notification_id.0,
                origin.device.0,
                origin.application,
                origin.source_key,
                n.waiting_for_source,
            ],
        )?;
        if origin.can_reply {
            transaction.execute(
                "INSERT INTO notification_reply_marks (notification_id) VALUES (?1)",
                [&n.notification_id.0],
            )?;
        }
        if let Some(reply) = &origin.undelivered_reply {
            transaction.execute(
                "INSERT INTO notification_undelivered_replies (notification_id, reply_text) \
                 VALUES (?1, ?2)",
                params![n.notification_id.0, reply],
            )?;
        }
    }
    for person in &n.seen_by {
        transaction.execute(
            "INSERT OR IGNORE INTO notification_seen_marks (notification_id, person_id) \
             VALUES (?1, ?2)",
            params![n.notification_id.0, person.0],
        )?;
    }
    for person in &record.reached_people {
        transaction.execute(
            "INSERT INTO notification_reached_people (notification_id, person_id) \
             VALUES (?1, ?2)",
            params![n.notification_id.0, person.0],
        )?;
    }
    for device in &record.delivered_to {
        transaction.execute(
            "INSERT INTO notification_deliveries (notification_id, device_id, delivery_state) \
             VALUES (?1, ?2, 'sent')",
            params![n.notification_id.0, device.0],
        )?;
    }
    Ok(())
}

fn load_notifications(connection: &Connection) -> rusqlite::Result<Vec<NotificationRecord>> {
    let mut statement = connection.prepare(
        "SELECT notification_id, owner_person_id, notification_kind, source_name, title, body, \
         arrived_at, section, needs_answer FROM notifications ORDER BY notification_id",
    )?;
    let mut records = Vec::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let owner = match row.get::<_, Option<String>>(1)? {
            Some(person) => NotificationOwner::Person {
                person: PersonId(person),
            },
            None => NotificationOwner::Household,
        };
        let (forwarded_from, waiting_for_source) = forwarded_source_of(connection, &id)?;
        let (answer, answer_text) = latest_answer_of(connection, &id)?;
        let notification = Notification {
            notification_id: NotificationId(id.clone()),
            owner,
            kind: parse_enum(&row.get::<_, String>(2)?, 2)?,
            source_name: row.get(3)?,
            title: row.get(4)?,
            body: row.get(5)?,
            arrived_at: Timestamp(row.get(6)?),
            section: parse_enum(&row.get::<_, String>(7)?, 7)?,
            needs_answer: row.get(8)?,
            seen_by: people_of(connection, "notification_seen_marks", &id)?,
            snoozed_until: snoozed_until_of(connection, &id)?,
            answer_text,
            forwarded_from,
            waiting_for_source,
            timer_ring: timer_ring_of(connection, &id)?,
            has_login_code: has_login_code(connection, &id)?,
            approval_view: approval_view_of(connection, &id)?,
            list_ref: list_ref_of(connection, &id)?,
            feedback_report_key: feedback_report_of(connection, &id)?,
            reply_may_have_gone_out: reply_may_have_gone_out(connection, &id)?,
        };
        records.push(NotificationRecord {
            notification,
            delivered_to: devices_of(connection, &id)?,
            reached_people: people_of(connection, "notification_reached_people", &id)?,
            answer,
            settled_at: settled_at_of(connection, &id)?,
            sent_by_assistant: sending_assistant_of(connection, &id)?,
            may_hold_code: may_hold_code(connection, &id)?,
        });
    }
    Ok(records)
}

/// Delete a notification from the history, when it is there.
pub(super) fn remove_from_history(
    transaction: &Transaction<'_>,
    id: &NotificationId,
) -> rusqlite::Result<()> {
    transaction
        .execute(
            "DELETE FROM past_notifications WHERE notification_id = ?1",
            [&id.0],
        )
        .map(|_| ())
}

/// Keep settled notifications in the history, until their source removes them.
pub(super) fn keep_in_history(
    transaction: &Transaction<'_>,
    records: &[NotificationRecord],
) -> rusqlite::Result<()> {
    let mut statement = transaction.prepare(
        "INSERT OR REPLACE INTO past_notifications (notification_id, owner_person_id, \
         notification_kind, source_name, title, body, arrived_at, settled_at, answer_text, \
         answered_by_person_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?;
    for record in records {
        let n = &record.notification;
        let owner = match &n.owner {
            NotificationOwner::Person { person } => Some(person.0.as_str()),
            NotificationOwner::Household => None,
        };
        let answered_by = record
            .answer
            .as_ref()
            .and_then(|answer| answer.answered_by.as_ref())
            .map(|person| person.0.as_str());
        statement.execute(params![
            n.notification_id.0,
            owner,
            enum_text(&n.kind),
            n.source_name,
            n.title,
            n.body,
            n.arrived_at.0,
            record.settled_at.unwrap_or(n.arrived_at).0,
            n.answer_text,
            answered_by,
        ])?;
    }
    Ok(())
}

/// When a notification was settled, if it is.
fn settled_at_of(connection: &Connection, id: &str) -> rusqlite::Result<Option<Timestamp>> {
    connection
        .query_row(
            "SELECT settled_at FROM notification_settlements WHERE notification_id = ?1",
            [id],
            |row| Ok(Timestamp(row.get(0)?)),
        )
        .optional()
}

/// Whether the text of a new email's notification may hold a login code.
fn may_hold_code(connection: &Connection, id: &str) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM notification_possible_code_marks \
         WHERE notification_id = ?1)",
        [id],
        |row| row.get(0),
    )
}

/// The assistant that sent a notification, if one did.
fn sending_assistant_of(
    connection: &Connection,
    id: &str,
) -> rusqlite::Result<Option<AssistantId>> {
    connection
        .query_row(
            "SELECT assistant_id FROM notification_sending_assistants WHERE notification_id = ?1",
            [id],
            |row| Ok(AssistantId(row.get(0)?)),
        )
        .optional()
}

/// The latest reply to a notification, if any.
fn latest_answer_of(
    connection: &Connection,
    id: &str,
) -> rusqlite::Result<(Option<AnswerRecord>, Option<String>)> {
    let found = connection
        .query_row(
            "SELECT answered_by_person_id, answered_at, answer_text FROM notification_answers \
             WHERE notification_id = ?1 ORDER BY notification_answer_id DESC LIMIT 1",
            [id],
            |row| {
                Ok((
                    AnswerRecord {
                        answered_by: row.get::<_, Option<String>>(0)?.map(PersonId),
                        answered_at: Timestamp(row.get(1)?),
                    },
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    Ok(match found {
        Some((answer, text)) => (Some(answer), Some(text)),
        None => (None, None),
    })
}

/// When a notification is hidden until, if it is snoozed.
fn snoozed_until_of(connection: &Connection, id: &str) -> rusqlite::Result<Option<Timestamp>> {
    let until = connection
        .query_row(
            "SELECT snoozed_until FROM notification_snoozes WHERE notification_id = ?1 \
             ORDER BY snoozed_until DESC LIMIT 1",
            [id],
            |row| row.get::<_, i64>(0),
        )
        .optional()?;
    Ok(until.map(Timestamp))
}

/// Whether a reply to the email of this notification may have gone out.
fn reply_may_have_gone_out(connection: &Connection, id: &str) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM notification_maybe_sent_reply_marks \
         WHERE notification_id = ?1)",
        [id],
        |row| row.get(0),
    )
}

/// Whether a new email's notification is marked as holding a login code.
fn has_login_code(connection: &Connection, id: &str) -> rusqlite::Result<bool> {
    connection
        .query_row(
            "SELECT 1 FROM notification_login_code_marks WHERE notification_id = ?1",
            [id],
            |_| Ok(()),
        )
        .optional()
        .map(|found| found.is_some())
}

/// The timer occurrence a notification rings for, if it is a ring.
fn timer_ring_of(connection: &Connection, id: &str) -> rusqlite::Result<Option<TimerRingRef>> {
    connection
        .query_row(
            "SELECT timer_id, due_at FROM notification_timer_rings WHERE notification_id = ?1",
            [id],
            |row| {
                Ok(TimerRingRef {
                    timer_id: TimerId(row.get(0)?),
                    due_at: Timestamp(row.get(1)?),
                })
            },
        )
        .optional()
}

/// The view of the call an approval item waits for, if it has one.
fn approval_view_of(connection: &Connection, id: &str) -> rusqlite::Result<Option<ApprovalView>> {
    let Some((assistant_name, tool_name, tool_description)) = connection
        .query_row(
            "SELECT assistant_name, tool_name, tool_description \
             FROM notification_approval_views WHERE notification_id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };
    let mut values_of_rows: Vec<Vec<ApprovalViewValue>> = Vec::new();
    let mut statement = connection.prepare(
        "SELECT row_position, value_kind, value_text FROM notification_approval_view_values \
         WHERE notification_id = ?1 ORDER BY row_position, value_position",
    )?;
    let mut found = statement.query([id])?;
    while let Some(row) = found.next()? {
        let row_position = row.get::<_, i64>(0)? as usize;
        if values_of_rows.len() <= row_position {
            values_of_rows.resize_with(row_position + 1, Vec::new);
        }
        values_of_rows[row_position].push(ApprovalViewValue {
            value_kind: parse_enum(&row.get::<_, String>(1)?, 1)?,
            value_text: row.get(2)?,
        });
    }
    let mut statement = connection.prepare(
        "SELECT row_position, row_label, label_is_exact_name \
         FROM notification_approval_view_rows WHERE notification_id = ?1 ORDER BY row_position",
    )?;
    let rows = statement
        .query_map([id], |row| {
            let row_position = row.get::<_, i64>(0)? as usize;
            Ok(ApprovalViewRow {
                label: row.get(1)?,
                label_is_exact_name: row.get(2)?,
                values: values_of_rows
                    .get(row_position)
                    .cloned()
                    .unwrap_or_default(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Some(ApprovalView {
        assistant_name,
        tool_name,
        tool_description,
        rows,
    }))
}

/// The feedback report a notification is about, if it is about one.
fn feedback_report_of(connection: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    connection
        .query_row(
            "SELECT report_key FROM notification_feedback_reports WHERE notification_id = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()
}

/// The list a notification opens, if a list was sent.
fn list_ref_of(connection: &Connection, id: &str) -> rusqlite::Result<Option<ListRef>> {
    connection
        .query_row(
            "SELECT list_id FROM notification_list_refs WHERE notification_id = ?1",
            [id],
            |row| {
                Ok(ListRef {
                    list_id: ListId(row.get(0)?),
                })
            },
        )
        .optional()
}

/// Where a notification was forwarded from, and whether an action for that
/// source waits.
fn forwarded_source_of(
    connection: &Connection,
    id: &str,
) -> rusqlite::Result<(Option<ForwardOrigin>, bool)> {
    let found = connection
        .query_row(
            "SELECT origin_device_id, origin_application, origin_source_key, waiting_for_source, \
             EXISTS (SELECT 1 FROM notification_reply_marks WHERE notification_id = ?1), \
             (SELECT reply_text FROM notification_undelivered_replies \
              WHERE notification_id = ?1) \
             FROM notification_forwarded_sources WHERE notification_id = ?1",
            [id],
            |row| {
                Ok((
                    ForwardOrigin {
                        device: DeviceId(row.get(0)?),
                        application: row.get(1)?,
                        source_key: row.get(2)?,
                        can_reply: row.get(4)?,
                        undelivered_reply: row.get(5)?,
                    },
                    row.get::<_, bool>(3)?,
                ))
            },
        )
        .optional()?;
    Ok(match found {
        Some((origin, waiting)) => (Some(origin), waiting),
        None => (None, false),
    })
}

/// The people in one of the two tables that hold a person per notification.
fn people_of(connection: &Connection, table: &str, id: &str) -> rusqlite::Result<Vec<PersonId>> {
    let mut statement = connection.prepare(&format!(
        "SELECT person_id FROM {table} WHERE notification_id = ?1 ORDER BY person_id"
    ))?;
    let people = statement.query_map([id], |row| Ok(PersonId(row.get(0)?)))?;
    people.collect()
}

fn devices_of(connection: &Connection, id: &str) -> rusqlite::Result<Vec<DeviceId>> {
    let mut statement = connection.prepare(
        "SELECT device_id FROM notification_deliveries \
         WHERE notification_id = ?1 AND delivery_state = 'sent' ORDER BY device_id",
    )?;
    let devices = statement.query_map([id], |row| Ok(DeviceId(row.get(0)?)))?;
    devices.collect()
}

fn load_held(connection: &Connection) -> rusqlite::Result<Vec<DeliveryRecord>> {
    let mut statement = connection.prepare(
        "SELECT notification_id, device_id, arrival FROM notification_deliveries \
         WHERE delivery_state = 'held' ORDER BY rowid",
    )?;
    let mut held = Vec::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        held.push(DeliveryRecord {
            notification_id: NotificationId(row.get(0)?),
            device: DeviceId(row.get(1)?),
            arrival: parse_enum(&row.get::<_, String>(2)?, 2)?,
            // A held delivery was never sent: it has no delivery id yet.
            delivery_id: None,
        });
    }
    Ok(held)
}

fn load_unconfirmed(connection: &Connection) -> rusqlite::Result<Vec<UnconfirmedRecord>> {
    let mut statement = connection.prepare(
        "SELECT delivery_id, notification_id, device_id, message_type, arrival, live_tries \
         FROM notification_unconfirmed_deliveries ORDER BY rowid",
    )?;
    let mut unconfirmed = Vec::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let message = match row.get::<_, String>(3)?.as_str() {
            "delivered" => UnconfirmedMessage::Delivered {
                arrival: parse_enum(&row.get::<_, String>(4)?, 4)?,
            },
            "changed" => UnconfirmedMessage::Changed,
            "removed" => UnconfirmedMessage::Removed,
            other => {
                return Err(rusqlite::Error::FromSqlConversionFailure(
                    3,
                    Type::Text,
                    format!("unknown message type {other}").into(),
                ));
            }
        };
        unconfirmed.push(UnconfirmedRecord {
            delivery_id: DeliveryId(row.get(0)?),
            notification_id: NotificationId(row.get(1)?),
            device: DeviceId(row.get(2)?),
            message,
            live_tries: row.get(5)?,
        });
    }
    Ok(unconfirmed)
}

fn load_source_requests(connection: &Connection) -> rusqlite::Result<Vec<SourceRequestRecord>> {
    let mut statement = connection.prepare(
        "SELECT delivery_id, notification_id, device_id, application_name, source_key, reply_text \
         FROM notification_source_requests ORDER BY rowid",
    )?;
    let rows = statement.query_map([], |row| {
        // Only a reply has words: the table checks it.
        let request = match row.get::<_, Option<String>>(5)? {
            Some(text) => SourceRequest::Reply { text },
            None => SourceRequest::Open,
        };
        Ok(SourceRequestRecord {
            device: DeviceId(row.get(2)?),
            action: SourceActionRequested {
                delivery_id: DeliveryId(row.get(0)?),
                notification_id: NotificationId(row.get(1)?),
                application: row.get(3)?,
                source_key: row.get(4)?,
                request,
            },
        })
    })?;
    rows.collect()
}

fn load_queued(connection: &Connection) -> rusqlite::Result<Vec<QueuedRecord>> {
    let mut statement = connection.prepare(
        "SELECT device_id, message_type, message_body FROM notification_queued_messages \
         ORDER BY queued_message_id",
    )?;
    let mut queued = Vec::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let message_type: String = row.get(1)?;
        let body: String = row.get(2)?;
        queued.push(QueuedRecord {
            device: DeviceId(row.get(0)?),
            message: queued_message_from_json(&message_type, &body).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(2, Type::Text, Box::new(error))
            })?,
        });
    }
    Ok(queued)
}

fn queued_message_json(message: &QueuedMessage) -> (&'static str, String) {
    match message {
        QueuedMessage::Delivered {
            notification_id,
            arrival,
        } => (
            TYPE_DELIVERED,
            json!({ "notification_id": notification_id.0, "arrival": enum_text(arrival) })
                .to_string(),
        ),
        QueuedMessage::Changed { notification_id } => (
            TYPE_CHANGED,
            json!({ "notification_id": notification_id.0 }).to_string(),
        ),
        QueuedMessage::Removed { notification_id } => (
            TYPE_REMOVED,
            json!({ "notification_id": notification_id.0 }).to_string(),
        ),
        QueuedMessage::SourceAction(action) => (
            TYPE_SOURCE_ACTION,
            serde_json::to_string(action).expect("a source action is plain JSON"),
        ),
    }
}

fn queued_message_from_json(
    message_type: &str,
    body: &str,
) -> Result<QueuedMessage, serde_json::Error> {
    if message_type == TYPE_SOURCE_ACTION {
        return Ok(QueuedMessage::SourceAction(serde_json::from_str::<
            SourceActionRequested,
        >(body)?));
    }
    let value: Value = serde_json::from_str(body)?;
    let notification_id = NotificationId(serde_json::from_value(value["notification_id"].clone())?);
    Ok(match message_type {
        TYPE_DELIVERED => QueuedMessage::Delivered {
            notification_id,
            arrival: serde_json::from_value::<Arrival>(value["arrival"].clone())?,
        },
        TYPE_CHANGED => QueuedMessage::Changed { notification_id },
        _ => QueuedMessage::Removed { notification_id },
    })
}

/// The snake case name an enum is stored under.
fn enum_text<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(text)) => text,
        _ => unreachable!("these enums serialise to a string"),
    }
}

/// The enum a stored name stands for.
fn parse_enum<T: DeserializeOwned>(text: &str, column: usize) -> rusqlite::Result<T> {
    serde_json::from_value(Value::String(text.to_owned())).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(error))
    })
}
