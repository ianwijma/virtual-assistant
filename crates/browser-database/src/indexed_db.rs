//! IndexedDB, as far as this crate needs it: opening it, and one transaction
//! that is refused when a newer opener holds the database.
//!
//! Each database has an IndexedDB database of its own name, with these stores:
//!
//! | Store | Key | Value |
//! |---|---|---|
//! | `database_holder` | The holder's token, a random UUID | `{ held_place: "database" }` |
//! | `database_size` | `"size_in_bytes"` | The size of the SQLite file |
//! | `database_blocks` | The block's number, from 0 | Its bytes |
//! | `kept_files` | `[folder, file name]` | The file's bytes |
//!
//! `held_place` is the same in every record, and the index
//! `one_holder_per_place` on it is unique, so `database_holder` has one record
//! at most: that of the newest opener. IndexedDB itself does the check with it:
//!
//! - Opening clears the store and puts our record.
//! - A write first puts our record again. That changes nothing while we hold
//!   the place. Next to the record of a newer opener the index refuses it, and
//!   the whole transaction is undone.
//! - A read also gets our record. When it is gone, the place is taken.
//!
//! All requests of a transaction go out in one step, with the commit right
//! after them. So the browser ends it without this tab, also when it pauses the
//! tab, and a newer opener never waits for that.
//!
//! Every transaction takes all stores, so the browser runs those that write
//! one after the other, in the order they were started.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use futures::channel::oneshot;
use js_sys::{Array, Object, Reflect};
use uuid::Uuid;
use wasm_bindgen::prelude::*;
use web_sys::{
    DomException, Event, IdbDatabase, IdbFactory, IdbIndexParameters, IdbRequest, IdbTransaction,
};

use crate::DatabaseError;

pub const DATABASE_BLOCKS: &str = "database_blocks";
pub const DATABASE_SIZE: &str = "database_size";
pub const SIZE_KEY: &str = "size_in_bytes";
pub const KEPT_FILES: &str = "kept_files";
const DATABASE_HOLDER: &str = "database_holder";
const HELD_PLACE: &str = "held_place";
const THE_DATABASE: &str = "database";
const ONE_HOLDER_PER_PLACE: &str = "one_holder_per_place";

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
            let made = request
                .result()
                .and_then(|database| make_stores(database.unchecked_ref()));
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

fn make_stores(database: &IdbDatabase) -> Result<(), JsValue> {
    for name in STORES {
        let store = database.create_object_store(name)?;
        if name == DATABASE_HOLDER {
            let unique = IdbIndexParameters::new();
            unique.set_unique(true);
            store.create_index_with_str_and_optional_parameters(
                ONE_HOLDER_PER_PLACE,
                HELD_PLACE,
                &unique,
            )?;
        }
    }
    Ok(())
}

/// Who opened the database: the key of our record in `database_holder`.
pub struct HolderToken(JsValue);

impl HolderToken {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string().into())
    }

    fn put_record(&self, transaction: &IdbTransaction) -> Result<IdbRequest, JsValue> {
        let record = Object::new();
        Reflect::set(&record, &HELD_PLACE.into(), &THE_DATABASE.into())?;
        transaction
            .object_store(DATABASE_HOLDER)?
            .put_with_key(&record, &self.0)
    }
}

#[derive(Clone, Copy)]
pub enum TransactionKind {
    /// Take the place from whoever has it, and then read or write.
    TakePlace,
    /// Refused when a newer opener has the place.
    Write,
    /// The same, but it changes nothing.
    Read,
}

/// A transaction whose requests are issued. The browser finishes it by itself,
/// but it calls back into this value: await [`Self::finished`] in a task that
/// no caller can drop.
#[must_use]
pub struct RunningTransaction<T> {
    issued: T,
    /// The request for our own record, when only its result tells whether we
    /// still have the place.
    own_record: Option<IdbRequest>,
    end: oneshot::Receiver<Result<(), DatabaseError>>,
    _callbacks: [EventCallback; 3],
}

impl<T> RunningTransaction<T> {
    /// Wait until the browser has stored all of it, or none of it.
    pub async fn finished(self) -> Result<T, DatabaseError> {
        self.end.await.unwrap_or_else(stopped)?;
        if let Some(own_record) = self.own_record
            && own_record.result().map_err(from_js)?.is_undefined()
        {
            return Err(DatabaseError::PlaceTaken);
        }
        Ok(self.issued)
    }
}

/// Start a transaction for the opener with this token. `issue` makes the
/// requests of the caller. When it fails nothing is stored.
pub fn start_transaction<T>(
    database: &IdbDatabase,
    kind: TransactionKind,
    token: &HolderToken,
    issue: impl FnOnce(&IdbTransaction) -> Result<T, JsValue>,
) -> Result<RunningTransaction<T>, DatabaseError> {
    let options = Object::new();
    // Done means on the disk, not only handed to the system.
    Reflect::set(&options, &"durability".into(), &"strict".into()).map_err(from_js)?;
    let store_names: Array = STORES
        .iter()
        .map(|store| JsValue::from_str(store))
        .collect();
    let mode = match kind {
        TransactionKind::Read => "readonly",
        TransactionKind::TakePlace | TransactionKind::Write => "readwrite",
    };
    let transaction = database
        .unchecked_ref::<DatabaseWithOptions>()
        .transaction(&store_names, mode, &options)
        .map_err(from_js)?;

    let requests = issue_holder_request(&transaction, kind, token)
        .and_then(|holder_request| Ok((holder_request, issue(&transaction)?)));
    let (holder_request, issued) = match requests {
        Ok(requests) => requests,
        Err(error) => {
            // Fails only when the browser has ended the transaction already.
            let _ = transaction.abort();
            return Err(from_js(error));
        }
    };
    commit(&transaction);

    // The browser calls back after this step at the earliest.
    let (sender, end) = EndSender::new();
    let holder_refused = Rc::new(Cell::new(false));
    // It leaves the event alone, so the error undoes the whole transaction.
    let on_holder_error: EventCallback = Closure::new({
        let holder_request = holder_request.clone();
        let holder_refused = holder_refused.clone();
        move |_| {
            let error = holder_request.error().ok().flatten();
            holder_refused.set(is_refused_by_index(error.as_ref()));
        }
    });
    let on_complete: EventCallback = Closure::new({
        let sender = sender.clone();
        move |_| sender.send(Ok(()))
    });
    // An error of a request or of the transaction always ends in an abort.
    //
    // The refusal of our record comes after `commit` was called, and then the
    // transaction may name another reason. So what the request itself told goes
    // first. The transaction's own reason is as good when it is a refusal by an
    // index: `database_holder` has the only one.
    let on_abort: EventCallback = Closure::new({
        let transaction = transaction.clone();
        move |_| {
            let error = transaction.error();
            let place_taken = holder_refused.get() || is_refused_by_index(error.as_ref());
            sender.send(Err(if place_taken {
                DatabaseError::PlaceTaken
            } else {
                from_js(error.into())
            }));
        }
    });
    holder_request.set_onerror(Some(on_holder_error.as_ref().unchecked_ref()));
    transaction.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
    transaction.set_onabort(Some(on_abort.as_ref().unchecked_ref()));

    Ok(RunningTransaction {
        issued,
        own_record: matches!(kind, TransactionKind::Read).then_some(holder_request),
        end,
        _callbacks: [on_holder_error, on_complete, on_abort],
    })
}

/// The request that takes the place, or checks that we still have it. It goes
/// before all others.
fn issue_holder_request(
    transaction: &IdbTransaction,
    kind: TransactionKind,
    token: &HolderToken,
) -> Result<IdbRequest, JsValue> {
    match kind {
        TransactionKind::TakePlace => {
            transaction.object_store(DATABASE_HOLDER)?.clear()?;
            token.put_record(transaction)
        }
        TransactionKind::Write => token.put_record(transaction),
        TransactionKind::Read => transaction.object_store(DATABASE_HOLDER)?.get(&token.0),
    }
}

fn is_refused_by_index(error: Option<&DomException>) -> bool {
    error.is_some_and(|error| error.name() == "ConstraintError")
}

/// End the transaction once its requests are done, without waiting for this
/// tab to take their results. An old browser has no `commit`: it commits by
/// itself once the tab has taken them, so a failure here is none.
// web-sys marks `commit` as deprecated. The IndexedDB standard does not.
#[allow(deprecated)]
fn commit(transaction: &IdbTransaction) {
    let _ = transaction.commit();
}
