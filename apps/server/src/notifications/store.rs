//! The hub's records, kept in the server's database.

use heem_core::notifications::{
    DeliveryRecord, HubRecords, NotificationRecord, QueuedMessage, QueuedRecord,
};
use heem_core::ports::PortError;
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{
    Arrival, ForwardOrigin, Notification, NotificationId, NotificationOwner, SourceActionRequested,
};
use rusqlite::types::Type;
use rusqlite::{Connection, Transaction, params};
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
                queued: load_queued(connection)?,
                latest_now: Timestamp(0),
            })
        })
    }

    /// Replace what is saved with `records`, in one transaction.
    pub fn save(&self, records: &HubRecords) -> Result<(), PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            // The seen marks, reached people and deliveries go with them (cascade).
            transaction.execute("DELETE FROM notifications", [])?;
            transaction.execute("DELETE FROM notification_queued_messages", [])?;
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
         source_name, title, body, arrived_at, section, needs_answer, snoozed_until, \
         answer_text, origin_device_id, origin_application, origin_source_key, \
         waiting_for_source) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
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
            n.snoozed_until.map(|until| until.0),
            n.answer_text,
            origin.map(|origin| origin.device.0.as_str()),
            origin.map(|origin| origin.application.as_str()),
            origin.map(|origin| origin.source_key.as_str()),
            n.waiting_for_source,
        ],
    )?;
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
         arrived_at, section, needs_answer, snoozed_until, answer_text, origin_device_id, \
         origin_application, origin_source_key, waiting_for_source \
         FROM notifications ORDER BY notification_id",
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
        let forwarded_from = match row.get::<_, Option<String>>(11)? {
            Some(device) => Some(ForwardOrigin {
                device: DeviceId(device),
                application: row.get(12)?,
                source_key: row.get(13)?,
            }),
            None => None,
        };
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
            snoozed_until: row.get::<_, Option<i64>>(9)?.map(Timestamp),
            answer_text: row.get(10)?,
            forwarded_from,
            waiting_for_source: row.get(14)?,
        };
        records.push(NotificationRecord {
            notification,
            delivered_to: devices_of(connection, &id)?,
            reached_people: people_of(connection, "notification_reached_people", &id)?,
        });
    }
    Ok(records)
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
        });
    }
    Ok(held)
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
