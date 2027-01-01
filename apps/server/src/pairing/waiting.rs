//! Household devices that ask to join: they wait for an admin's approval, and register with
//! their name and their room after it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::MessageId;
use heem_protocol::devices::WaitingDevice;
use heem_protocol::ids::{Credential, DeviceId, Timestamp};
use heem_protocol::session::Capabilities;
use heem_protocol::signin::DeviceForm;
use rusqlite::{Connection, OptionalExtension, Row, params};
use tokio::sync::mpsc::UnboundedSender;

use crate::connection::Command;
use crate::db::Database;
use crate::identity::secrets::{hash_credential, new_credential, random_below};
use crate::identity::{form_from_text, form_text};

/// The numbers of two digits that tell requests apart.
const MATCH_NUMBERS: std::ops::RangeInclusive<u8> = 10..=99;

/// The connection a waiting device is on now. It cannot be stored, so it is
/// kept in memory and is gone after a restart.
#[derive(Clone)]
pub struct LiveConnection {
    /// The way to send to the device's connection.
    pub connection: UnboundedSender<Command>,
    /// The id of the device's `signin.ask_to_join`, which a refusal answers.
    pub ask_message: MessageId,
}

/// A new request to join.
#[derive(Clone)]
pub struct NewRequest {
    /// The id of the request, which a new device gets as its own.
    pub device: DeviceId,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// What the device is.
    pub form: DeviceForm,
    /// The invite code the device used, if any.
    pub invite: Option<String>,
}

/// A request to join, as it is stored.
#[derive(Clone)]
pub struct WaitingRequest {
    /// The id of the request, which a new device gets as its own.
    pub device: DeviceId,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// What the device is.
    pub form: DeviceForm,
    /// The invite code the device used, if any.
    pub invite: Option<String>,
    /// The number of two digits that the device and the admin panel show.
    pub match_number: u8,
    /// When the device first asked.
    pub requested_at: Timestamp,
    /// Whether an admin approved it. It stays until the device says hello with its
    /// credential.
    pub approved: bool,
    /// Whether an admin rejected it. It stays until its device announces itself with
    /// the token, or for 90 days: also when a connected device was told, as the server
    /// cannot know that the answer arrived.
    pub rejected: bool,
    /// The device it became, once it registered. Another id than [`Self::device`] when it
    /// took the place of that device.
    pub registered_device: Option<DeviceId>,
}

impl WaitingRequest {
    /// Whether no admin has decided on it yet.
    pub fn is_waiting(&self) -> bool {
        !self.approved && !self.rejected
    }

    /// The device a connection with this request is or waits to be.
    pub fn becomes(&self) -> &DeviceId {
        self.registered_device.as_ref().unwrap_or(&self.device)
    }

    /// Whether it took the place of a device that was there already.
    pub fn took_a_place(&self) -> bool {
        self.becomes() != &self.device
    }
}

/// What came of approving a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval {
    /// It is approved, and its invite counted.
    Done,
    /// No request waits under this id.
    NotWaiting,
    /// Its invite was withdrawn, ran out or is used up. Nothing changed.
    InviteEnded,
}

const COLUMNS: &str = "device_id, capabilities_json, device_form, invite_code, match_number, \
     requested_at, approved_at, rejected_at, registered_device_id";

fn read_request(row: &Row<'_>) -> rusqlite::Result<WaitingRequest> {
    let capabilities_json: String = row.get(1)?;
    let capabilities = serde_json::from_str(&capabilities_json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(error))
    })?;
    let text: String = row.get(2)?;
    let form = form_from_text(&text).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            2,
            rusqlite::types::Type::Text,
            format!("unknown device form: {text}").into(),
        )
    })?;
    Ok(WaitingRequest {
        device: DeviceId(row.get(0)?),
        capabilities,
        form,
        invite: row.get(3)?,
        // Only one that was rejected before there were numbers has none, and nothing
        // shows it.
        match_number: row.get::<_, Option<u8>>(4)?.unwrap_or_default(),
        requested_at: Timestamp(row.get(5)?),
        approved: row.get::<_, Option<i64>>(6)?.is_some(),
        rejected: row.get::<_, Option<i64>>(7)?.is_some(),
        registered_device: row.get::<_, Option<String>>(8)?.map(DeviceId),
    })
}

/// A random number that no request that waits has, and when there is one, that no approved
/// request that still has to register has either. Any one when 90 wait.
fn free_match_number(c: &Connection) -> rusqlite::Result<u8> {
    let mut statement = c.prepare(
        "SELECT match_number, approved_at IS NULL FROM waiting_devices
         WHERE rejected_at IS NULL AND registered_device_id IS NULL",
    )?;
    let taken = statement
        .query_map([], |row| Ok((row.get::<_, Option<u8>>(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(Option<u8>, bool)>>>()?;
    let free_of = |only_waiting: bool| -> Vec<u8> {
        MATCH_NUMBERS
            .filter(|number| {
                !taken
                    .iter()
                    .any(|(taken, waits)| *taken == Some(*number) && (*waits || !only_waiting))
            })
            .collect()
    };
    let free = [free_of(false), free_of(true), MATCH_NUMBERS.collect()]
        .into_iter()
        .find(|free| !free.is_empty())
        .unwrap_or_default();
    Ok(free[random_below(free.len())])
}

/// Give an invite its use back.
pub(crate) fn return_invite_use(c: &Connection, invite: Option<&str>) -> rusqlite::Result<()> {
    if let Some(code) = invite {
        c.execute(
            "UPDATE device_invites SET devices_added = devices_added - 1
             WHERE invite_code = ?1 AND devices_added > 0",
            [code],
        )?;
    }
    Ok(())
}

/// The requests to join, kept in the database. Only the live connections are in memory.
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
    /// token, which is not kept, and the number that tells the request apart.
    pub fn add(
        &self,
        request: &NewRequest,
        live: LiveConnection,
    ) -> Result<(String, u8), PortError> {
        let capabilities = serde_json::to_string(&request.capabilities)
            .map_err(|error| PortError::other(format!("capabilities: {error}")))?;
        let token = new_credential().0;
        let hash = hash_credential(&Credential(token.clone()));
        let now = self.clock.now().0;
        let match_number = self.db.with(|c| {
            let tx = c.transaction()?;
            let match_number = free_match_number(&tx)?;
            tx.execute(
                "INSERT INTO waiting_devices
                     (device_id, capabilities_json, invite_code, waiting_token_hash,
                      requested_at, device_form, match_number)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    request.device.0,
                    capabilities,
                    request.invite,
                    hash,
                    now,
                    form_text(request.form),
                    match_number
                ],
            )?;
            tx.commit()?;
            Ok(match_number)
        })?;
        self.link(&request.device, live);
        Ok((token, match_number))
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
        self.find("waiting_token_hash", &hash)
    }

    /// A copy of a request, when it is stored.
    pub fn get(&self, device: &DeviceId) -> Result<Option<WaitingRequest>, PortError> {
        self.find("device_id", &device.0)
    }

    fn find(&self, column: &str, value: &str) -> Result<Option<WaitingRequest>, PortError> {
        self.db.with(|c| {
            c.query_row(
                &format!("SELECT {COLUMNS} FROM waiting_devices WHERE {column} = ?1"),
                [value],
                read_request,
            )
            .optional()
        })
    }

    /// Whether a request that became this device is still kept: the device has not said
    /// hello with its credential.
    pub fn is_kept_for_device(&self, device: &DeviceId) -> Result<bool, PortError> {
        Ok(self.find("registered_device_id", &device.0)?.is_some())
    }

    /// The request that became this device has done its work, or its device is removed.
    pub fn remove_of_device(&self, device: &DeviceId) -> Result<(), PortError> {
        if let Some(request) = self.find("registered_device_id", &device.0)? {
            self.remove(&request.device)?;
        }
        Ok(())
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

    /// Approve a request. In one transaction its invite is checked again (not withdrawn,
    /// not expired, uses left) and counted, and the request marked.
    pub fn approve(&self, device: &DeviceId) -> Result<Approval, PortError> {
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            let invite: Option<Option<String>> = tx
                .query_row(
                    "SELECT invite_code FROM waiting_devices
                     WHERE device_id = ?1 AND approved_at IS NULL AND rejected_at IS NULL",
                    [&device.0],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(invite) = invite else {
                return Ok(Approval::NotWaiting);
            };
            if let Some(code) = invite {
                let counted = tx.execute(
                    "UPDATE device_invites SET devices_added = devices_added + 1
                     WHERE invite_code = ?1 AND withdrawn_at IS NULL
                       AND (valid_until IS NULL OR valid_until >= ?2)
                       AND (max_devices IS NULL OR devices_added < max_devices)",
                    params![code, now],
                )?;
                if counted == 0 {
                    return Ok(Approval::InviteEnded);
                }
            }
            tx.execute(
                "UPDATE waiting_devices SET approved_at = ?2 WHERE device_id = ?1",
                params![device.0, now],
            )?;
            tx.commit()?;
            Ok(Approval::Done)
        })
    }

    /// Mark a request as rejected and drop its live link. The request stays, for a
    /// device that did not hear it. One that another admin just approved and that did not
    /// register yet is rejected too, and its invite gets its use back. `false` when there
    /// is no such request.
    pub fn reject(&self, device: &DeviceId) -> Result<bool, PortError> {
        let now = self.clock.now().0;
        let rejected = self.db.with(|c| {
            let tx = c.transaction()?;
            let request = tx
                .query_row(
                    &format!(
                        "SELECT {COLUMNS} FROM waiting_devices
                         WHERE device_id = ?1 AND rejected_at IS NULL
                           AND registered_device_id IS NULL"
                    ),
                    [&device.0],
                    read_request,
                )
                .optional()?;
            let Some(request) = request else {
                return Ok(false);
            };
            if request.approved {
                return_invite_use(&tx, request.invite.as_deref())?;
            }
            tx.execute(
                "UPDATE waiting_devices SET rejected_at = ?2, approved_at = NULL
                 WHERE device_id = ?1",
                params![device.0, now],
            )?;
            tx.commit()?;
            Ok(true)
        })?;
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
    pub fn remove(&self, device: &DeviceId) -> Result<(), PortError> {
        self.db.with(|c| {
            c.execute(
                "DELETE FROM waiting_devices WHERE device_id = ?1",
                [&device.0],
            )
        })?;
        self.live.lock().unwrap().remove(device);
        Ok(())
    }

    /// The devices that wait for a decision, as the list message shows them, the first
    /// that asked first. An approved or rejected request is not in it.
    pub fn list(&self) -> Result<Vec<WaitingDevice>, PortError> {
        self.db.with(|c| {
            let mut statement = c.prepare(&format!(
                "SELECT {COLUMNS} FROM waiting_devices
                 WHERE approved_at IS NULL AND rejected_at IS NULL
                 ORDER BY requested_at, rowid"
            ))?;
            let requests = statement.query_map([], read_request)?;
            requests
                .map(|request| {
                    request.map(|request| WaitingDevice {
                        device: request.device,
                        capabilities: request.capabilities,
                        form: request.form,
                        match_number: request.match_number,
                        requested_at: request.requested_at,
                    })
                })
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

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
            ask_message: MessageId(1),
        }
    }

    fn request(device: &str) -> NewRequest {
        NewRequest {
            device: DeviceId(device.to_string()),
            capabilities: Capabilities::default(),
            form: DeviceForm::WebApp,
            invite: None,
        }
    }

    #[test]
    fn a_waiting_device_is_still_waiting_after_a_restart() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("heem.db");
        let db = Database::open(&path).unwrap();
        let waiting = store(&db);
        let (token, match_number) = waiting.add(&request("tablet"), live()).unwrap();
        drop(waiting);
        drop(db);

        let db = Database::open(&path).unwrap();
        let waiting = store(&db);
        let listed = waiting.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].device, DeviceId("tablet".to_string()));
        assert_eq!(listed[0].form, DeviceForm::WebApp);
        assert_eq!(listed[0].match_number, match_number);
        assert_eq!(listed[0].requested_at, Timestamp(1_000));
        let taken = waiting.take_over(&token, live()).unwrap().unwrap();
        assert_eq!(taken.device, DeviceId("tablet".to_string()));
        assert!(!taken.approved);
    }

    #[test]
    fn an_approved_request_goes_only_to_its_own_token() {
        let db = Database::open_in_memory().unwrap();
        let waiting = store(&db);
        let first = live();
        let (token, _) = waiting.add(&request("tablet"), first.clone()).unwrap();
        let device = request("tablet").device;
        waiting.disconnect(&device, &first.connection);
        assert!(waiting.live_connection(&device).is_none());
        assert_eq!(waiting.approve(&device).unwrap(), Approval::Done);
        assert_eq!(waiting.approve(&device).unwrap(), Approval::NotWaiting);
        assert!(waiting.list().unwrap().is_empty());

        assert!(waiting.take_over("wrong", live()).unwrap().is_none());
        let taken = waiting.take_over(&token, live()).unwrap().unwrap();
        assert!(taken.approved);
        // The token stays the same, so a lost reply strands nothing.
        assert!(waiting.take_over(&token, live()).unwrap().is_some());
    }

    #[test]
    fn requests_have_numbers_of_their_own_until_all_are_taken() {
        let db = Database::open_in_memory().unwrap();
        let waiting = store(&db);
        let mut approved = BTreeSet::new();
        let numbers: BTreeSet<u8> = (0..90)
            .map(|index| {
                let request = request(&format!("tablet-{index}"));
                let (_, match_number) = waiting.add(&request, live()).unwrap();
                // An approved one that did not register yet keeps its number.
                if index % 2 == 0 {
                    waiting.approve(&request.device).unwrap();
                    approved.insert(match_number);
                }
                match_number
            })
            .collect();
        assert_eq!(numbers, MATCH_NUMBERS.collect());
        // Only 45 wait: the next 45 share a number with an approved one, never with one
        // that waits.
        let shared: BTreeSet<u8> = (0..45)
            .map(|index| {
                let request = request(&format!("later-{index}"));
                waiting.add(&request, live()).unwrap().1
            })
            .collect();
        assert_eq!(shared, approved);
        let (_, again) = waiting.add(&request("one-more"), live()).unwrap();
        assert!(numbers.contains(&again));
    }
}
