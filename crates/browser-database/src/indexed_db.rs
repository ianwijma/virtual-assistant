//! IndexedDB, as far as this crate needs it: opening it, and one transaction
//! that checks who holds the database.
//!
//! Each database has an IndexedDB database of its own name, with these stores:
//!
//! | Store | Key | Value |
//! |---|---|---|
//! | `database_holder` | `"holder_number"` | The number of the newest opener |
//! | `database_size` | `"size_in_bytes"` | The size of the SQLite file |
//! | `database_blocks` | The block's number, from 0 | Its bytes |
//! | `kept_files` | `[folder, file name]` | The file's bytes |
//!
//! Every transaction takes all stores, so the browser runs those that write
//! one after the other, in the order they were started.

use std::cell::RefCell;
use std::rc::Rc;

use futures::channel::oneshot;
use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;
use web_sys::{Event, IdbDatabase, IdbFactory, IdbObjectStore, IdbRequest, IdbTransaction};

use crate::DatabaseError;

pub const DATABASE_BLOCKS: &str = "database_blocks";
pub const DATABASE_SIZE: &str = "database_size";
pub const SIZE_KEY: &str = "size_in_bytes";
pub const KEPT_FILES: &str = "kept_files";
const DATABASE_HOLDER: &str = "database_holder";
const HOLDER_KEY: &str = "holder_number";

const STORES: [&str; 4] = [DATABASE_BLOCKS, DATABASE_HOLDER, DATABASE_SIZE, KEPT_FILES];
const LAYOUT_VERSION: u32 = 1;

#[wasm_bindgen]
extern "C" {
    /// An `IDBDatabase`, for the form of `transaction` with options, which
    /// web-sys still calls unstable.
    type DatabaseWithOptions;

    #[wasm_bindgen(method, catch)]
    fn transaction(
        this: &DatabaseWithOptions,
        store_names: &Array,
        mode: &str,
        options: &Object,
    ) -> Result<IdbTransaction, JsValue>;
}

fn text_field(value: &JsValue, field: &str) -> Option<String> {
    Reflect::get(value, &field.into()).ok()?.as_string()
}

/// What the browser threw, as our error.
pub fn from_js(error: JsValue) -> DatabaseError {
    let name = text_field(&error, "name").unwrap_or_default();
    if name == "QuotaExceededError" {
        return DatabaseError::Full;
    }
    let message = text_field(&error, "message").unwrap_or_default();
    DatabaseError::Other(format!("the browser's storage failed: {name} {message}"))
}

/// The same for opening it, where a refusal means that there is no storage.
fn from_js_at_open(error: JsValue) -> DatabaseError {
    match text_field(&error, "name").as_deref() {
        Some("InvalidStateError" | "NotAllowedError" | "SecurityError") => DatabaseError::NoStorage,
        _ => from_js(error),
    }
}

/// The work stopped without an answer. Only a fault in this crate does that.
pub fn stopped<T>(_: oneshot::Canceled) -> Result<T, DatabaseError> {
    Err(DatabaseError::Other(
        "the work on the browser's storage stopped halfway".into(),
    ))
}

type EventCallback = Closure<dyn FnMut(Event)>;

/// Sends the end of a request or a transaction, once.
struct EndSender(RefCell<Option<oneshot::Sender<Result<(), DatabaseError>>>>);

impl EndSender {
    fn new() -> (Rc<Self>, oneshot::Receiver<Result<(), DatabaseError>>) {
        let (sender, receiver) = oneshot::channel();
        (Rc::new(Self(RefCell::new(Some(sender)))), receiver)
    }

    fn send(&self, end: Result<(), DatabaseError>) {
        if let Some(sender) = self.0.borrow_mut().take() {
            let _ = sender.send(end);
        }
    }
}

/// Open IndexedDB, and make its stores the first time. Run it to the end: the
/// browser calls back into it.
pub async fn open_database(name: &str) -> Result<IdbDatabase, DatabaseError> {
    let factory: IdbFactory = Reflect::get(&js_sys::global(), &"indexedDB".into())
        .ok()
        .and_then(|factory| factory.dyn_into().ok())
        .ok_or(DatabaseError::NoStorage)?;
    let request = factory
        .open_with_u32(name, LAYOUT_VERSION)
        .map_err(from_js_at_open)?;
    let (sender, end) = EndSender::new();

    let on_upgrade: EventCallback = Closure::new({
        let request = request.clone();
        move |_| {
            let made = request.result().and_then(|database| {
                let database: IdbDatabase = database.unchecked_into();
                STORES
                    .iter()
                    .try_for_each(|store| database.create_object_store(store).map(drop))
            });
            // Without all stores there is no database: the open then fails.
            if made.is_err()
                && let Some(transaction) = request.transaction()
            {
                let _ = transaction.abort();
            }
        }
    });
    let on_success: EventCallback = Closure::new({
        let sender = sender.clone();
        move |_| sender.send(Ok(()))
    });
    let on_error: EventCallback = Closure::new({
        let request = request.clone();
        move |_| {
            let error = request.error().ok().flatten();
            sender.send(Err(from_js_at_open(error.into())));
        }
    });
    request.set_onupgradeneeded(Some(on_upgrade.as_ref().unchecked_ref()));
    request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
    request.set_onerror(Some(on_error.as_ref().unchecked_ref()));

    end.await.unwrap_or_else(stopped)?;
    Ok(request.result().map_err(from_js)?.unchecked_into())
}

#[derive(Clone, Copy)]
pub enum TransactionMode {
    Read,
    Write,
}

/// A transaction whose requests are issued. The browser finishes it by itself,
/// but it calls back into this value: await [`Self::finished`] in a task that
/// no caller can drop.
#[must_use]
pub struct RunningTransaction<T> {
    issued: Option<T>,
    end: oneshot::Receiver<Result<(), DatabaseError>>,
    _callbacks: [EventCallback; 3],
}

impl<T> RunningTransaction<T> {
    /// Wait until the browser has stored all of it, or none of it.
    pub async fn finished(self) -> Result<T, DatabaseError> {
        self.end.await.unwrap_or_else(stopped)?;
        self.issued
            .ok_or_else(|| DatabaseError::Other("the browser's storage took no request".into()))
    }
}

/// Start a transaction. All requests go out at once: `issue` makes the ones of
/// the caller, and `check_holder` gets the stored holder number. When either
/// fails the whole transaction is undone.
pub fn start_transaction<T>(
    database: &IdbDatabase,
    mode: TransactionMode,
    mut check_holder: impl FnMut(Option<f64>, &HolderStore) -> Result<(), DatabaseError> + 'static,
    issue: impl FnOnce(&IdbTransaction) -> Result<T, JsValue>,
) -> Result<RunningTransaction<T>, DatabaseError> {
    let options = Object::new();
    // Done means on the disk, not only handed to the system.
    Reflect::set(&options, &"durability".into(), &"strict".into()).map_err(from_js)?;
    let store_names: Array = STORES
        .iter()
        .map(|store| JsValue::from_str(store))
        .collect();
    let mode = match mode {
        TransactionMode::Read => "readonly",
        TransactionMode::Write => "readwrite",
    };
    let transaction = database
        .unchecked_ref::<DatabaseWithOptions>()
        .transaction(&store_names, mode, &options)
        .map_err(from_js)?;
    let holder_store = HolderStore(transaction.object_store(DATABASE_HOLDER).map_err(from_js)?);
    let holder_request = holder_store.0.get(&HOLDER_KEY.into()).map_err(from_js)?;

    let (sender, end) = EndSender::new();
    // Why we stopped the transaction ourselves.
    let refusal = Rc::new(RefCell::new(None));

    let on_complete: EventCallback = Closure::new({
        let sender = sender.clone();
        move |_| sender.send(Ok(()))
    });
    // An error of a request or of the transaction always ends in an abort.
    let on_abort: EventCallback = Closure::new({
        let transaction = transaction.clone();
        let refusal = refusal.clone();
        move |_| {
            let error = refusal
                .borrow_mut()
                .take()
                .unwrap_or_else(|| from_js(transaction.error().into()));
            sender.send(Err(error));
        }
    });
    let on_holder: EventCallback = Closure::new({
        let transaction = transaction.clone();
        let refusal = refusal.clone();
        let holder_request = holder_request.clone();
        move |_| {
            let holder = holder_request.result().ok().and_then(|held| held.as_f64());
            match check_holder(holder, &holder_store) {
                Ok(()) => commit(&transaction),
                Err(error) => stop(&transaction, &refusal, error),
            }
        }
    });
    transaction.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
    transaction.set_onabort(Some(on_abort.as_ref().unchecked_ref()));
    holder_request.set_onsuccess(Some(on_holder.as_ref().unchecked_ref()));

    let issued = match issue(&transaction) {
        Ok(issued) => Some(issued),
        Err(error) => {
            stop(&transaction, &refusal, from_js(error));
            None
        }
    };
    Ok(RunningTransaction {
        issued,
        end,
        _callbacks: [on_complete, on_abort, on_holder],
    })
}

/// Saves a round trip. A browser without `commit` commits by itself once no
/// request is left, so a failure here is none.
// web-sys marks `commit` as deprecated. The IndexedDB standard does not.
#[allow(deprecated)]
fn commit(transaction: &IdbTransaction) {
    let _ = transaction.commit();
}

fn stop(
    transaction: &IdbTransaction,
    refusal: &RefCell<Option<DatabaseError>>,
    error: DatabaseError,
) {
    refusal.replace(Some(error));
    // Fails only when the browser has ended the transaction already.
    let _ = transaction.abort();
}

/// Where the number of the newest opener is.
pub struct HolderStore(IdbObjectStore);

impl HolderStore {
    pub fn set(&self, holder_number: f64) -> Result<IdbRequest, DatabaseError> {
        self.0
            .put_with_key(&holder_number.into(), &HOLDER_KEY.into())
            .map_err(from_js)
    }
}
