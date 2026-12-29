//! Household devices that wait for an admin's approval.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::MessageId;
use heem_protocol::devices::WaitingDevice;
use heem_protocol::ids::{Credential, DeviceId, Timestamp};
use heem_protocol::session::Capabilities;
use heem_protocol::signin::DeviceForm;
use rusqlite::{OptionalExtension, Row, params};
use tokio::sync::mpsc::UnboundedSender;

use crate::connection::Command;
use crate::db::Database;
use crate::identity::secrets::{hash_credential, new_credential};
use crate::identity::{form_from_text, form_text};

/// The connection a waiting device is on now. It cannot be stored, so it is
/// kept in memory and is gone after a restart.
#[derive(Clone)]
pub struct LiveConnection {
    /// The way to send to the device's connection.
    pub connection: UnboundedSender<Command>,
    /// The id of the device's `signin.register`, which the grant answers.
    pub register_message: MessageId,
}

/// A request to join, as it is stored.
#[derive(Clone)]
pub struct WaitingRequest {
    /// The id the device gets when it is approved.
    pub device: DeviceId,
    /// The name of the device.
    pub name: String,
    /// The room the device is in.
    pub room: Option<String>,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// What the device is.
    pub form: DeviceForm,
    /// The invite code the device used, if any.
    pub invite: Option<String>,
    /// Whether an admin approved it. It stays until the device says hello with its
    /// credential, also when the device was connected.
    pub approved: bool,
    /// Whether an admin rejected it. It stays until its device announces itself with
    /// the token, or for 90 days: also when a connected device was told, as the server
    /// cannot know that the answer arrived.
    pub rejected: bool,
}

impl WaitingRequest {
    /// Whether no admin has decided on it yet.
    pub fn is_waiting(&self) -> bool {
        !self.approved && !self.rejected
    }
}

const COLUMNS: &str = "device_id, device_name, room, capabilities_json, invite_code, approved_at, \
     device_form, rejected_at";

fn read_request(row: &Row<'_>) -> rusqlite::Result<WaitingRequest> {
    let capabilities_json: String = row.get(3)?;
    let capabilities = serde_json::from_str(&capabilities_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let text: String = row.get(6)?;
    let form = form_from_text(&text).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            6,
            rusqlite::types::Type::Text,
            format!("unknown device form: {text}").into(),
        )
    })?;
    Ok(WaitingRequest {
        form,
        device: DeviceId(row.get(0)?),
        name: row.get(1)?,
        room: row.get(2)?,
        capabilities,
        invite: row.get(4)?,
        approved: row.get::<_, Option<i64>>(5)?.is_some(),
        rejected: row.get::<_, Option<i64>>(7)?.is_some(),
    })
}

/// The requests that wait for approval, kept in the database. Only the live
/// connections are in memory.
pub struct WaitingDevices {
    db: Database,
    clock: Arc<dyn Clock>,
    live: Mutex<HashMap<DeviceId, LiveConnection>>,
}

impl WaitingDevices {
    /// Requests on top of the database, with no live connections.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self {
            db,
            clock,
            live: Mutex::new(HashMap::new()),
        }
    }

    fn link(&self, device: &DeviceId, live: LiveConnection) {
        self.live.lock().unwrap().insert(device.clone(), live);
    }

    /// Store a new request and link its connection. Gives the secret waiting
    /// token, which is not kept.
    pub fn add(&self, request: &WaitingRequest, live: LiveConnection) -> Result<String, PortError> {
        let capabilities = serde_json::to_string(&request.capabilities)
            .map_err(|error| PortError::other(format!("capabilities: {error}")))?;
        let token = new_credential().0;
        let hash = hash_credential(&Credential(token.clone()));
        let now = self.clock.now().0;
        self.db.with(|c| {
            c.execute(
                "INSERT INTO waiting_devices
                     (device_id, device_name, room, capabilities_json, invite_code,
                      waiting_token_hash, requested_at, device_form)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    request.device.0,
                    request.name,
                    request.room,
                    capabilities,
                    request.invite,
                    hash,
                    now,
                    form_text(request.form)
                ],
            )
        })?;
        self.link(&request.device, live);
        Ok(token)
    }

    /// Take over the request that belongs to a waiting token. The token stays
    /// the same, so a reply that is lost on the way strands nothing. `None`
    /// when no request has this token.
    pub fn take_over(
        &self,
        token: &str,
        live: LiveConnection,
    ) -> Result<Option<WaitingRequest>, PortError> {
        let request = self.request_of_token(token)?;
        Ok(request.inspect(|request| self.link(&request.device, live)))
    }

    /// A copy of the request that belongs to a waiting token, without taking it over.
    pub fn request_of_token(&self, token: &str) -> Result<Option<WaitingRequest>, PortError> {
        let hash = hash_credential(&Credential(token.to_string()));
        self.db.with(|c| {
            c.query_row(
                &format!("SELECT {COLUMNS} FROM waiting_devices WHERE waiting_token_hash = ?1"),
                [&hash],
                read_request,
            )
            .optional()
        })
    }

    /// A copy of a request, when it is stored.
    pub fn get(&self, device: &DeviceId) -> Result<Option<WaitingRequest>, PortError> {
        self.db.with(|c| {
            c.query_row(
                &format!("SELECT {COLUMNS} FROM waiting_devices WHERE device_id = ?1"),
                [&device.0],
                read_request,
            )
            .optional()
        })
    }

    /// The connection the device is on now, when it is connected.
    pub fn live_connection(&self, device: &DeviceId) -> Option<LiveConnection> {
        self.live.lock().unwrap().get(device).cloned()
    }

    /// The connection ended. Drops the link when it is still this connection's.
    /// The request stays.
    pub fn disconnect(&self, device: &DeviceId, connection: &UnboundedSender<Command>) {
        let mut live = self.live.lock().unwrap();
        if live
            .get(device)
            .is_some_and(|linked| linked.connection.same_channel(connection))
        {
            live.remove(device);
        }
    }

    /// Mark a request as approved. `false` when none waits for this device.
    pub fn mark_approved(&self, device: &DeviceId) -> Result<bool, PortError> {
        let now = self.clock.now().0;
        self.db
            .with(|c| {
                c.execute(
                    "UPDATE waiting_devices SET approved_at = ?2
                     WHERE device_id = ?1 AND approved_at IS NULL AND rejected_at IS NULL",
                    params![device.0, now],
                )
            })
            .map(|changed| changed > 0)
    }

    /// Mark a request as rejected and drop its live link. The request stays, for a
    /// device that did not hear it. `false` when none waits for this device.
    pub fn reject(&self, device: &DeviceId) -> Result<bool, PortError> {
        let now = self.clock.now().0;
        let rejected = self.db.with(|c| {
            c.execute(
                "UPDATE waiting_devices SET rejected_at = ?2
                 WHERE device_id = ?1 AND approved_at IS NULL AND rejected_at IS NULL",
                params![device.0, now],
            )
        })? > 0;
        if rejected {
            self.live.lock().unwrap().remove(device);
        }
        Ok(rejected)
    }

    /// Remove rejected requests from before `limit`, at most `rows` of them: nobody came
    /// back for those. Says how many went.
    pub fn remove_rejected_before(
        &self,
        limit: Timestamp,
        rows: usize,
    ) -> Result<usize, PortError> {
        self.db.with(|c| {
            c.execute(
                "DELETE FROM waiting_devices WHERE device_id IN
                     (SELECT device_id FROM waiting_devices WHERE rejected_at < ?1 LIMIT ?2)",
                params![limit.0, rows as i64],
            )
        })
    }

    /// Take a request out, with its live link, when it is stored.
    pub fn remove(&self, device: &DeviceId) -> Result<Option<WaitingRequest>, PortError> {
        let request = self.db.with(|c| {
            let request = c
                .query_row(
                    &format!("SELECT {COLUMNS} FROM waiting_devices WHERE device_id = ?1"),
                    [&device.0],
                    read_request,
                )
                .optional()?;
            c.execute(
                "DELETE FROM waiting_devices WHERE device_id = ?1",
                [&device.0],
            )?;
            Ok(request)
        })?;
        self.live.lock().unwrap().remove(device);
        Ok(request)
    }

    /// The devices that wait for a decision, as the list message shows them.
    /// An approved or rejected request is not in it.
    pub fn list(&self) -> Result<Vec<WaitingDevice>, PortError> {
        self.db.with(|c| {
            let mut statement = c.prepare(&format!(
                "SELECT {COLUMNS} FROM waiting_devices
                 WHERE approved_at IS NULL AND rejected_at IS NULL ORDER BY device_id"
            ))?;
            let requests = statement.query_map([], read_request)?;
            requests
                .map(|request| {
                    request.map(|request| WaitingDevice {
                        device: request.device,
                        name: request.name,
                        room: request.room,
                        capabilities: request.capabilities,
                        form: request.form,
                    })
                })
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;

    fn store(db: &Database) -> WaitingDevices {
        WaitingDevices::new(db.clone(), Arc::new(FakeClock::new(Timestamp(1_000))))
    }

    fn live() -> LiveConnection {
        let (connection, _receiver) = unbounded_channel();
        LiveConnection {
            connection,
            register_message: MessageId(1),
        }
    }

    fn request() -> WaitingRequest {
        WaitingRequest {
            device: DeviceId("kitchen-tablet".to_string()),
            name: "Kitchen tablet".to_string(),
            room: Some("Kitchen".to_string()),
            capabilities: Capabilities::default(),
            form: DeviceForm::WebApp,
            invite: None,
            approved: false,
            rejected: false,
        }
    }

    #[test]
    fn a_waiting_device_is_still_waiting_after_a_restart() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("heem.db");
        let db = Database::open(&path).unwrap();
        let waiting = store(&db);
        let token = waiting.add(&request(), live()).unwrap();
        drop(waiting);
        drop(db);

        let db = Database::open(&path).unwrap();
        let waiting = store(&db);
        let listed = waiting.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].device, DeviceId("kitchen-tablet".to_string()));
        assert_eq!(listed[0].form, DeviceForm::WebApp);
        let taken = waiting.take_over(&token, live()).unwrap().unwrap();
        assert_eq!(taken.device, DeviceId("kitchen-tablet".to_string()));
        assert!(!taken.approved);
    }

    #[test]
    fn an_approved_request_goes_only_to_its_own_token() {
        let db = Database::open_in_memory().unwrap();
        let waiting = store(&db);
        let first = live();
        let token = waiting.add(&request(), first.clone()).unwrap();
        let device = request().device;
        waiting.disconnect(&device, &first.connection);
        assert!(waiting.live_connection(&device).is_none());
        assert!(waiting.mark_approved(&device).unwrap());
        assert!(waiting.list().unwrap().is_empty());

        assert!(waiting.take_over("wrong", live()).unwrap().is_none());
        let taken = waiting.take_over(&token, live()).unwrap().unwrap();
        assert!(taken.approved);
        // The token stays the same, so a lost reply strands nothing.
        assert!(waiting.take_over(&token, live()).unwrap().is_some());
    }
}
