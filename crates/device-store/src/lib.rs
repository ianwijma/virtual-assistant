//! The device store: SQLite on the device, behind the core's typed stores.
//! Each store keeps its state in a table of its own, so the outbox, the read
//! positions, the saved events, the sign-in and the last page survive a restart.

// Must stay the first `mod`: its `eprintln!` shadows the standard one below it.
#[macro_use]
mod log_lines;
pub use log_lines::observe_log_lines;
pub mod batch_timers;
pub mod chosen_microphones;
pub mod clipboard;
mod closed_cards;
mod closed_wake_word_cards;
mod delivered_notifications;
#[cfg(target_os = "linux")]
mod ended_source_requests;
mod figure_packages;
mod heard_microphones;
mod held_screen_layouts;
pub mod installed_applications;
pub mod launcher_action_uses;
pub mod lists;
mod person_photos;
pub mod phone_settings;
pub mod refused_changes;
pub mod refused_values;
pub mod room_light_readings;
mod saved_copy_freshness;
mod server_addresses;
pub use server_addresses::kind_of_address;
pub mod setting_values;
pub mod signed_in_device;
pub mod system_calendar;
pub mod timers;
mod unconfirmed_receipts;
pub mod waiting_feedback_reports;
mod wallpaper_pictures;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use heem_core::ports::PortError;
use heem_core::ports::storage::{
    KeptSignIn, LastPageStore, OutboxStore, ReadPositionStore, SavedEventStore, SignInStore,
    SyncStores,
};
use heem_protocol::ids::{
    ChangeId, Credential, DeviceId, LogId, PersonId, Seq, Timestamp, Version,
};
use heem_protocol::sync::{Change, LogEvent, LogPosition, RefusedChange};
use include_dir::{Dir, include_dir};
use rusqlite::{Connection, OptionalExtension, params};
use rusqlite_migration::Migrations;

static MIGRATION_FILES: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/src/migrations");

/// Every migration, loaded from the `migrations` folder. A new folder is picked up without wiring.
static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| {
    Migrations::from_directory(&MIGRATION_FILES).expect("the migrations folder is valid")
});

/// The time now.
pub fn now() -> Timestamp {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Timestamp(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

/// A failed SQLite call, as the core's ports report it.
pub fn port_error(error: rusqlite::Error) -> PortError {
    PortError::other(format!("device store: {error}"))
}

fn json_error(error: serde_json::Error) -> PortError {
    PortError::other(format!("device store json: {error}"))
}

fn poisoned<T>(_: T) -> PortError {
    PortError::other("device store lock poisoned")
}

/// The text a log is stored under: `household` or `person:<id>`, as on the server.
fn log_id_text(log: &LogId) -> String {
    match log {
        LogId::Household => "household".to_string(),
        LogId::Person(person) => format!("person:{}", person.0),
    }
}

/// The log a stored text stands for.
fn parse_log_id(text: &str) -> Result<LogId, PortError> {
    if text == "household" {
        return Ok(LogId::Household);
    }
    text.strip_prefix("person:")
        .map(|id| LogId::Person(PersonId(id.to_string())))
        .ok_or_else(|| PortError::other(format!("device store: bad log id {text:?}")))
}

/// A seq or version as SQLite stores it (a signed 64-bit integer).
fn to_sql_integer(number: u64) -> Result<i64, PortError> {
    i64::try_from(number).map_err(|_| PortError::other("device store: number too large"))
}

fn from_sql_integer(number: i64) -> Result<u64, PortError> {
    u64::try_from(number).map_err(|_| PortError::other("device store: negative number"))
}

/// The file keeps the sign-in credential, so only its owner may read it (mode
/// 0600, as `stored_server.rs`). Made before SQLite opens it; the `-wal` and
/// `-shm` files take the mode of the main file.
#[cfg(unix)]
fn make_private(path: &Path) -> std::io::Result<()> {
    use std::fs::{OpenOptions, Permissions};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)?;
    // The mode above holds only for a new file.
    file.set_permissions(Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn make_private(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// The SQLite file on the device. Clones share one connection.
#[derive(Clone)]
pub struct DeviceStore {
    connection: Arc<Mutex<Connection>>,
    /// Where the zips of figure packages are kept: `figures`, next to the file.
    figures_folder: PathBuf,
    /// Where the photos of people are kept: `person_photos`, next to the file.
    person_photos_folder: PathBuf,
    /// Where the wallpaper pictures of the assigned gallery are kept:
    /// `wallpapers`, next to the file.
    wallpapers_folder: PathBuf,
    /// Where the bytes of image and file copies are kept: `clipboard_contents`,
    /// next to the file.
    clipboard_contents_folder: PathBuf,
    /// Counts the resets of the sync state, so a fold that read events before
    /// a reset writes nothing after it.
    reset_generation: Arc<AtomicU64>,
    /// Another person pairs this device: the store answers nothing until the
    /// next start has cleared it. See [`DeviceStore::close`].
    closed: Arc<AtomicBool>,
    /// See [`DeviceStore::keep_person_with_sign_in`]. Taken after the
    /// connection.
    waiting_person: Arc<Mutex<Option<Option<PersonId>>>>,
    /// See [`DeviceStore::keep_device_with_sign_in`]. Taken after the
    /// connection.
    waiting_device: Arc<Mutex<Option<DeviceId>>>,
    /// See [`DeviceStore::timer_fold`]. Taken before the connection.
    timer_folds: Arc<Mutex<()>>,
    /// Told after the outbox got or lost a change.
    outbox_observer: Arc<OnceLock<OutboxObserver>>,
}

type OutboxObserver = Box<dyn Fn() + Send + Sync>;

impl DeviceStore {
    /// Call `observer` after each committed write that adds changes to the
    /// outbox or takes them out. Only the first observer is kept.
    pub fn observe_outbox(&self, observer: impl Fn() + Send + Sync + 'static) {
        let _ = self.outbox_observer.set(Box::new(observer));
    }

    fn outbox_changed(&self) {
        if let Some(observer) = self.outbox_observer.get() {
            observer();
        }
    }

    /// The kept sign-in, read at once. None once home has removed the device,
    /// until somebody pairs it.
    pub fn kept_now(&self) -> Result<Option<KeptSignIn>, PortError> {
        if self.home_removed_device()? {
            return Ok(None);
        }
        self.last_kept_sign_in()
    }

    /// The kept sign-in, also after home removed the device. `SignInStore::kept`
    /// is this: only home can tell that it knows the device again.
    pub fn last_kept_sign_in(&self) -> Result<Option<KeptSignIn>, PortError> {
        self.lock()?
            .query_row(
                "SELECT server_address, server_key_fingerprint, credential \
                 FROM kept_sign_in WHERE id = 1",
                [],
                |row| {
                    Ok(KeptSignIn {
                        address: row.get(0)?,
                        server_key_fingerprint: row.get(1)?,
                        credential: Credential(row.get(2)?),
                    })
                },
            )
            .optional()
            .map_err(port_error)
    }

    /// Open (or create) the file and bring it to the latest migration.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PortError> {
        let path = path.as_ref();
        make_private(path)
            .map_err(|e| PortError::other(format!("device store: private file: {e}")))?;
        let mut connection = Connection::open(path).map_err(port_error)?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(port_error)?;
        // `journal_mode` returns a row, so it is read as a query.
        connection
            .query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))
            .map_err(port_error)?;
        // The lines of a list go with their list.
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(port_error)?;
        MIGRATIONS
            .to_latest(&mut connection)
            .map_err(|e| PortError::other(format!("device store migration: {e}")))?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            figures_folder: path.with_file_name("figures"),
            person_photos_folder: path.with_file_name("person_photos"),
            wallpapers_folder: path.with_file_name("wallpapers"),
            clipboard_contents_folder: path.with_file_name("clipboard_contents"),
            reset_generation: Arc::new(AtomicU64::new(0)),
            closed: Arc::default(),
            waiting_person: Arc::default(),
            waiting_device: Arc::default(),
            timer_folds: Arc::default(),
            outbox_observer: Arc::default(),
        })
    }

    /// The three stores the sync client works on, all backed by this file.
    pub fn sync_stores(self: &Arc<Self>) -> SyncStores {
        SyncStores {
            outbox: self.clone(),
            read_positions: self.clone(),
            saved_events: self.clone(),
        }
    }

    /// The connection. An error once the store is closed.
    pub fn lock(&self) -> Result<MutexGuard<'_, Connection>, PortError> {
        let connection = self.connection.lock().map_err(poisoned)?;
        if self.closed.load(Ordering::SeqCst) {
            return Err(PortError::other("device store: closed"));
        }
        Ok(connection)
    }

    fn waiting_person(&self) -> MutexGuard<'_, Option<Option<PersonId>>> {
        self.waiting_person
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn waiting_device(&self) -> MutexGuard<'_, Option<DeviceId>> {
        self.waiting_device
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Answer nothing from now on, to anybody. What runs now ends first. It is
    /// never opened again in this process.
    pub fn close(&self) {
        let _connection = self.connection.lock();
        self.closed.store(true, Ordering::SeqCst);
    }

    /// On a closed store: put the new sign-in in place of the old one, for the
    /// next start to carry over when it clears everything else.
    pub fn keep_for_next_start(
        &self,
        sign_in: &KeptSignIn,
        device: &DeviceId,
        person: Option<&PersonId>,
        signed_in_at_ms: i64,
    ) -> Result<(), PortError> {
        let mut connection = self.connection.lock().map_err(poisoned)?;
        let transaction = connection.transaction().map_err(port_error)?;
        write_kept_sign_in(&transaction, sign_in)?;
        signed_in_device::write_signed_in_device(&transaction, device, signed_in_at_ms)?;
        signed_in_device::write_signed_in_person(&transaction, person)?;
        // The set-up goes on with the step for recording a voice, which only a
        // person's own device has.
        let page = match person {
            Some(_) => VOICE_STEP_PAGE,
            None => "main",
        };
        write_last_page(&transaction, page)?;
        transaction.commit().map_err(port_error)
    }
}

/// The page location that opens the voice step of the set-up, until the page
/// says that it was shown or is not needed (`src/setup/followSession.ts`).
pub const VOICE_STEP_PAGE: &str = "setup_voice";
/// What the page says then. The main screens are kept in its place.
const VOICE_STEP_DONE_PAGE: &str = "setup_voice_done";

/// Replaces the kept sign-in, on the caller's connection or transaction.
fn write_kept_sign_in(connection: &Connection, sign_in: &KeptSignIn) -> Result<(), PortError> {
    connection
        .execute(
            "INSERT OR REPLACE INTO kept_sign_in \
             (id, server_address, server_key_fingerprint, credential) VALUES (1, ?1, ?2, ?3)",
            params![
                sign_in.address,
                sign_in.server_key_fingerprint,
                sign_in.credential.0
            ],
        )
        .map(|_| ())
        .map_err(port_error)
}

/// Replaces the last page, on the caller's connection or transaction.
fn write_last_page(connection: &Connection, location: &str) -> Result<(), PortError> {
    connection
        .execute(
            "INSERT OR REPLACE INTO last_page (id, page_location) VALUES (1, ?1)",
            params![location],
        )
        .map(|_| ())
        .map_err(port_error)
}

/// A row of `outbox_changes` as read, before its log id and fields are parsed.
struct OutboxRow {
    change_id: String,
    log_id: String,
    record_key: Option<String>,
    based_on_version: Option<i64>,
    creates_record: bool,
    event_kind: String,
    event_fields_json: String,
}

impl OutboxRow {
    /// The columns, in the order of the struct with `creates_record` last.
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            change_id: row.get(0)?,
            log_id: row.get(1)?,
            record_key: row.get(2)?,
            based_on_version: row.get(3)?,
            event_kind: row.get(4)?,
            event_fields_json: row.get(5)?,
            creates_record: row.get(6)?,
        })
    }

    fn into_change(self) -> Result<Change, PortError> {
        Ok(Change {
            change: ChangeId(self.change_id),
            log: parse_log_id(&self.log_id)?,
            record_key: self.record_key,
            based_on: self
                .based_on_version
                .map(from_sql_integer)
                .transpose()?
                .map(Version),
            creates_record: self.creates_record,
            kind: self.event_kind,
            data: serde_json::from_str(&self.event_fields_json).map_err(json_error)?,
        })
    }
}

/// Adds a change to the end of the outbox, on the caller's connection or transaction.
fn insert_outbox_change(connection: &Connection, change: &Change) -> Result<(), PortError> {
    let based_on = change
        .based_on
        .map(|version| to_sql_integer(version.0))
        .transpose()?;
    let fields = serde_json::to_string(&change.data).map_err(json_error)?;
    connection
        .execute(
            "INSERT INTO outbox_changes \
             (change_id, log_id, record_key, based_on_version, event_kind, event_fields_json, \
             made_at_ms, creates_record) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                change.change.0,
                log_id_text(&change.log),
                change.record_key,
                based_on,
                change.kind,
                fields,
                now().0,
                change.creates_record
            ],
        )
        .map_err(port_error)?;
    refused_changes::forget_replaced(connection, change)
}

#[async_trait::async_trait]
impl OutboxStore for DeviceStore {
    async fn add(&self, change: Change) -> Result<(), PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        insert_outbox_change(&transaction, &change)?;
        transaction.commit().map_err(port_error)?;
        drop(connection);
        self.outbox_changed();
        Ok(())
    }

    async fn rebase(&self, change_id: &ChangeId, based_on: Version) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "UPDATE outbox_changes SET based_on_version = ?2 WHERE change_id = ?1",
                params![change_id.0, to_sql_integer(based_on.0)?],
            )
            .map(|_| ())
            .map_err(port_error)
    }

    async fn waiting(&self) -> Result<Vec<Change>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT change_id, log_id, record_key, based_on_version, event_kind, \
                 event_fields_json, creates_record FROM outbox_changes ORDER BY outbox_position",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map([], OutboxRow::read)
            .map_err(port_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(port_error)?;
        rows.into_iter().map(OutboxRow::into_change).collect()
    }

    async fn remove(&self, change_ids: Vec<ChangeId>) -> Result<(), PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        for change_id in change_ids {
            transaction
                .execute(
                    "DELETE FROM outbox_changes WHERE change_id = ?1",
                    params![change_id.0],
                )
                .map_err(port_error)?;
        }
        transaction.commit().map_err(port_error)?;
        drop(connection);
        self.outbox_changed();
        Ok(())
    }

    /// The answered changes leave the outbox, the refused ones are kept for the person to
    /// choose, and a timer a refused change was about shows as it stands again, in one
    /// transaction: a stop in between cannot leave a timer hidden, or paused, or lose what
    /// the person wrote.
    async fn remove_answered(
        &self,
        accepted: Vec<ChangeId>,
        refused: Vec<RefusedChange>,
    ) -> Result<(), PortError> {
        let _fold = self.timer_fold();
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        let refused_at = now();
        for answer in &refused {
            refused_changes::keep_refused(&transaction, answer, refused_at)?;
        }
        let refused: Vec<ChangeId> = refused.into_iter().map(|answer| answer.change).collect();
        // The accepted changes are still in the outbox here: their effect stands.
        for (log_id, timer_id) in timers::timers_of_changes(&transaction, &refused)? {
            timers::rebuild_timer(&transaction, &log_id, &timer_id, &refused)?;
        }
        for change_id in accepted.iter().chain(&refused) {
            transaction
                .execute(
                    "DELETE FROM outbox_changes WHERE change_id = ?1",
                    params![change_id.0],
                )
                .map_err(port_error)?;
        }
        for change_id in &refused {
            transaction
                .execute(
                    "UPDATE timers SET cancel_pending_change_id = NULL \
                     WHERE cancel_pending_change_id = ?1",
                    params![change_id.0],
                )
                .map_err(port_error)?;
        }
        transaction.commit().map_err(port_error)?;
        drop(connection);
        self.outbox_changed();
        Ok(())
    }
}

#[async_trait::async_trait]
impl ReadPositionStore for DeviceStore {
    async fn position(&self, log: &LogId) -> Result<Option<Seq>, PortError> {
        let seq: Option<i64> = self
            .lock()?
            .query_row(
                "SELECT stored_up_to_seq FROM log_read_positions WHERE log_id = ?1",
                params![log_id_text(log)],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        seq.map(|seq| from_sql_integer(seq).map(Seq)).transpose()
    }

    async fn all(&self) -> Result<Vec<LogPosition>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT log_id, stored_up_to_seq FROM log_read_positions ORDER BY log_id")
            .map_err(port_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(port_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(port_error)?;
        rows.into_iter()
            .map(|(log_id, seq)| {
                Ok(LogPosition {
                    log: parse_log_id(&log_id)?,
                    after: Seq(from_sql_integer(seq)?),
                })
            })
            .collect()
    }

    async fn set(&self, log: &LogId, seq: Seq) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT INTO log_read_positions (log_id, stored_up_to_seq) \
                 VALUES (?1, ?2) \
                 ON CONFLICT(log_id) DO UPDATE SET stored_up_to_seq = excluded.stored_up_to_seq",
                params![log_id_text(log), to_sql_integer(seq.0)?],
            )
            .map_err(port_error)?;
        Ok(())
    }
}

/// A row of `saved_log_events` as read, before its fields are parsed.
struct SavedEventRow {
    seq: i64,
    event_kind: String,
    record_key: Option<String>,
    by_person_id: Option<String>,
    stored_at_ms: i64,
    event_fields_json: String,
}

impl SavedEventRow {
    /// The columns, in the order of the struct.
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            seq: row.get(0)?,
            event_kind: row.get(1)?,
            record_key: row.get(2)?,
            by_person_id: row.get(3)?,
            stored_at_ms: row.get(4)?,
            event_fields_json: row.get(5)?,
        })
    }

    fn into_event(self) -> Result<LogEvent, PortError> {
        Ok(LogEvent {
            seq: Seq(from_sql_integer(self.seq)?),
            kind: self.event_kind,
            record_key: self.record_key,
            by: self.by_person_id.map(PersonId),
            at: Timestamp(self.stored_at_ms),
            data: serde_json::from_str(&self.event_fields_json).map_err(json_error)?,
        })
    }
}

#[async_trait::async_trait]
impl SavedEventStore for DeviceStore {
    async fn save(&self, log: &LogId, events: Vec<LogEvent>) -> Result<(), PortError> {
        let log_id = log_id_text(log);
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        setting_values::apply_setting_events(&transaction, &events)?;
        for event in events {
            let fields = serde_json::to_string(&event.data).map_err(json_error)?;
            transaction
                .execute(
                    "INSERT OR REPLACE INTO saved_log_events \
                     (log_id, seq, event_kind, record_key, by_person_id, stored_at_ms, \
                     event_fields_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        log_id,
                        to_sql_integer(event.seq.0)?,
                        event.kind,
                        event.record_key,
                        event.by.map(|person| person.0),
                        event.at.0,
                        fields
                    ],
                )
                .map_err(port_error)?;
        }
        transaction.commit().map_err(port_error)
    }

    async fn after(&self, log: &LogId, after: Seq) -> Result<Vec<LogEvent>, PortError> {
        // A seq above the SQLite range cannot be stored, so nothing lies after it.
        let Ok(after) = i64::try_from(after.0) else {
            return Ok(Vec::new());
        };
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT seq, event_kind, record_key, by_person_id, stored_at_ms, \
                 event_fields_json FROM saved_log_events \
                 WHERE log_id = ?1 AND seq > ?2 ORDER BY seq",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map(params![log_id_text(log), after], SavedEventRow::read)
            .map_err(port_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(port_error)?;
        rows.into_iter().map(SavedEventRow::into_event).collect()
    }

    async fn drop_record(&self, log: &LogId, record_key: &str) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "DELETE FROM saved_log_events WHERE log_id = ?1
                 AND (record_key = ?2 OR substr(record_key, 1, length(?2) + 1) = ?2 || '/')",
                params![log_id_text(log), record_key],
            )
            .map_err(port_error)?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl SignInStore for DeviceStore {
    async fn kept(&self) -> Result<Option<KeptSignIn>, PortError> {
        self.last_kept_sign_in()
    }

    /// Replaces the sign-in. Pairing with a server whose address or pinned key
    /// differs from the kept one empties the sync state, in the same transaction.
    /// With no kept sign-in, or the same server and key, the state stays. The
    /// person of the sign-in, told just before, is written with it and stays.
    async fn keep(&self, sign_in: KeptSignIn) -> Result<(), PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        let previous: Option<(String, Option<String>)> = transaction
            .query_row(
                "SELECT server_address, server_key_fingerprint FROM kept_sign_in WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(port_error)?;
        let switched = previous.is_some_and(|(address, fingerprint)| {
            let same_key = match (&fingerprint, &sign_in.server_key_fingerprint) {
                (Some(kept), Some(new)) => kept.eq_ignore_ascii_case(new),
                (None, None) => true,
                _ => false,
            };
            address != sign_in.address || !same_key
        });
        let waiting = self.waiting_person().clone();
        let person = match waiting {
            Some(person) => Some(person),
            // The empty id is a household device.
            None => signed_in_device::kept_person_id_in(&transaction)?
                .map(|id| (!id.is_empty()).then_some(PersonId(id))),
        };
        if switched {
            empty_sync_state(&transaction)?;
            self.reset_generation.fetch_add(1, Ordering::SeqCst);
        }
        write_kept_sign_in(&transaction, &sign_in)?;
        if let Some(person) = person {
            signed_in_device::write_signed_in_person(&transaction, person.as_ref())?;
        }
        let device = self.waiting_device().clone();
        if let Some(device) = &device {
            let now = now().0;
            signed_in_device::write_signed_in_device(&transaction, device, now)?;
        }
        transaction.commit().map_err(port_error)?;
        *self.waiting_person() = None;
        *self.waiting_device() = None;
        drop(connection);
        if switched {
            self.outbox_changed();
            self.remove_person_photo_files();
            self.remove_wallpaper_picture_files();
            self.remove_clipboard_content_files();
        }
        Ok(())
    }

    /// Forgets the sign-in and empties the sync state, in one transaction.
    async fn forget(&self) -> Result<(), PortError> {
        {
            let mut connection = self.lock()?;
            let transaction = connection.transaction().map_err(port_error)?;
            transaction
                .execute("DELETE FROM kept_sign_in", [])
                .map_err(port_error)?;
            empty_sync_state(&transaction)?;
            self.reset_generation.fetch_add(1, Ordering::SeqCst);
            transaction.commit().map_err(port_error)?;
            *self.waiting_person() = None;
            *self.waiting_device() = None;
        }
        self.outbox_changed();
        self.remove_person_photo_files();
        self.remove_wallpaper_picture_files();
        self.remove_clipboard_content_files();
        Ok(())
    }
}

/// Deletes every saved event, read position, outbox change, timer, timer apply
/// position, person photo row, figure assignment and the kept device id. The caller's transaction decides when it
/// becomes final. Repeat days go before their timers, so this does not rely on
/// the foreign-key pragma.
fn empty_sync_state(transaction: &rusqlite::Transaction<'_>) -> Result<(), PortError> {
    for table in [
        "saved_log_events",
        "device_setting_values",
        "delivered_notifications",
        "unconfirmed_receipts",
        "ended_source_requests",
        // A report that waits is dropped, like every waiting change.
        "waiting_feedback_report_log_lines",
        "waiting_feedback_report_pictures",
        "waiting_feedback_reports",
        "log_read_positions",
        "outbox_changes",
        "refused_changes",
        "saved_copy_freshness",
        "timer_repeat_days",
        "timer_snoozes",
        "timer_device_rings",
        "timers",
        "timer_applied_positions",
        "signed_in_device",
        "signed_in_person",
        "own_voice_recorded",
        "sign_in_refusals",
        // The server tells them again after the next sign-in.
        "server_addresses",
        "person_photos",
        "device_wallpaper_pictures",
        // The assistants' figure assignments belong to the household of the
        // sign-in; the packages (by hash) may stay.
        "assistant_figure_choices",
        "assistant_figures",
        // Private lists belong to the person who signed in.
        "list_items",
        "lists",
        "list_shares",
        "ended_list_shares",
        // The copy history is the person's: pins go before their items.
        "device_clipboard_applied_positions",
        "device_clipboard_history_limits",
        "device_clipboard_local_only_items",
        "device_clipboard_item_contents",
        "device_clipboard_item_pins",
        "device_clipboard_items",
    ] {
        transaction
            .execute(&format!("DELETE FROM {table}"), [])
            .map_err(port_error)?;
    }
    Ok(())
}

#[async_trait::async_trait]
impl LastPageStore for DeviceStore {
    /// None once home has removed the device: the page then starts with the
    /// set-up. It is still there for the same person.
    async fn kept(&self) -> Result<Option<String>, PortError> {
        let connection = self.lock()?;
        if signed_in_device::home_removed_device_in(&connection)? {
            return Ok(None);
        }
        connection
            .query_row(
                "SELECT page_location FROM last_page WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)
    }

    /// A voice step that is left stays so while the page is elsewhere, such as
    /// when home could not be reached, until the page says that it is done.
    async fn keep(&self, location: String) -> Result<(), PortError> {
        let connection = self.lock()?;
        if location == VOICE_STEP_DONE_PAGE {
            return write_last_page(&connection, "main");
        }
        let step_is_left: bool = connection
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM last_page WHERE page_location = ?1)",
                [VOICE_STEP_PAGE],
                |row| row.get(0),
            )
            .map_err(port_error)?;
        if step_is_left {
            return Ok(());
        }
        write_last_page(&connection, &location)
    }

    async fn forget(&self) -> Result<(), PortError> {
        self.lock()?
            .execute("DELETE FROM last_page", [])
            .map_err(port_error)?;
        Ok(())
    }
}
