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
//! | `commit_probe_keys` | `"added_twice"` | `true`, and only during the probes below |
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
//! All requests of a transaction go out in one step, with `commit()` right
//! after them. So the browser ends it without this tab, also when it pauses the
//! tab, and a newer opener never waits for that.
//!
//! That is safe only where a failed request still undoes the transaction after
//! `commit()`, as the standard says. Firefox undoes it only when the last
//! request failed (`TransactionBase::CommitOrAbort` in its `ActorsParent.cpp`):
//! there an older tab's blocks would be stored after its record was refused,
//! and half a save when the room runs out. So each opening first finds out what
//! this browser does, with two small transactions: one in which an early request
//! fails, and one in which nothing does. `commit()` is only called where the
//! first is undone, not for lack of room, and the second is not.
//!
//! Elsewhere the requests of a transaction that writes go out one by one: the
//! next only when the one before has worked, and none after a failure. When the
//! room runs out in Firefox, SQLite under it undoes the whole transaction at
//! once. Versions without `DatabaseConnection::EnsureInWriteTransaction`, such
//! as 157, still run the requests that wait behind the failed one. Each of those
//! is then stored by itself, before the tab hears of the failure, and the
//! database is damaged. With one by one nothing waits there. The browser ends
//! the transaction once this tab has taken the last result, and any failure
//! undoes it. The price is that a tab that is paused in the middle of a
//! transaction holds a newer opener up until it wakes.
//!
//! Every transaction but those two takes all other stores, so the browser runs
//! those that write one after the other, in the order they were started.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use futures::channel::oneshot;
use futures::future::{Either, select};
use futures_timer::Delay;
use js_sys::{Array, Object, Reflect};
use uuid::Uuid;
use wasm_bindgen::prelude::*;
use web_sys::{
    DomException, Event, IdbDatabase, IdbFactory, IdbIndexParameters, IdbObjectStore, IdbRequest,
    IdbRequestReadyState, IdbTransaction,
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
const COMMIT_PROBE_KEYS: &str = "commit_probe_keys";
const PROBE_KEY: &str = "added_twice";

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

pub type EventCallback = Closure<dyn FnMut(Event)>;

/// Sends the end of a request or a transaction, once.
struct EndSender<E>(RefCell<Option<oneshot::Sender<E>>>);

impl<E> EndSender<E> {
    fn new() -> (Rc<Self>, oneshot::Receiver<E>) {
        let (sender, receiver) = oneshot::channel();
        (Rc::new(Self(RefCell::new(Some(sender)))), receiver)
    }

    fn send(&self, end: E) {
        if let Some(sender) = self.0.borrow_mut().take() {
            let _ = sender.send(end);
        }
    }

    /// Nobody waits for the end any more.
    fn is_given_up(&self) -> bool {
        self.0
            .borrow()
            .as_ref()
            .is_none_or(oneshot::Sender::is_canceled)
    }
}

/// How long the browser may take to open or delete a database. Both wait
/// without a word while another tab stands in the way: a delete for a paused tab
/// that has the database open, and an open for such a delete.
const ANSWER_WAIT: Duration = Duration::from_secs(10);

/// The answer to an open or a delete. `None`: it took too long, and nobody waits
/// for it any more.
async fn answer_in_time(
    end: oneshot::Receiver<Result<(), DatabaseError>>,
) -> Option<Result<(), DatabaseError>> {
    match select(end, Delay::new(ANSWER_WAIT)).await {
        Either::Left((end, _)) => Some(end.unwrap_or_else(stopped)),
        Either::Right(_) => None,
    }
}

fn factory() -> Result<IdbFactory, DatabaseError> {
    Reflect::get(&js_sys::global(), &"indexedDB".into())
        .ok()
        .and_then(|factory| factory.dyn_into().ok())
        .ok_or(DatabaseError::NoStorage)
}

/// Delete the whole IndexedDB database. It is no error when there is none. Run
/// it to the end: the browser calls back into it.
///
/// Every tab that runs closes the database for it. A paused tab does not: after
/// [`ANSWER_WAIT`] this gives up with [`DatabaseError::NoAnswer`]. The browser
/// may still delete the database once that tab wakes or is closed.
pub async fn delete_database(name: &str) -> Result<(), DatabaseError> {
    let request = factory()?.delete_database(name).map_err(from_js_at_open)?;
    let (sender, end) = EndSender::new();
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
    request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
    request.set_onerror(Some(on_error.as_ref().unchecked_ref()));
    let deleted = answer_in_time(end).await;
    // The browser may still call back, and these go now.
    request.set_onsuccess(None);
    request.set_onerror(None);
    deleted.unwrap_or(Err(DatabaseError::NoAnswer))
}

/// Open IndexedDB, and make its stores the first time. Run it to the end: the
/// browser calls back into it. It waits [`ANSWER_WAIT`] at most, and then fails
/// with [`DatabaseError::NoAnswer`].
pub async fn open_database(name: &str) -> Result<IdbDatabase, DatabaseError> {
    let request = factory()?
        .open_with_u32(name, LAYOUT_VERSION)
        .map_err(from_js_at_open)?;
    let (sender, end) = EndSender::new();

    let on_upgrade: EventCallback = Closure::new({
        let request = request.clone();
        let sender = sender.clone();
        move |_| {
            let made = request
                .result()
                .and_then(|database| make_stores(database.unchecked_ref()));
            // Without all stores there is no database: the open then fails. The
            // same when nobody waits for a new one.
            if (made.is_err() || sender.is_given_up())
                && let Some(transaction) = request.transaction()
            {
                let _ = transaction.abort();
            }
        }
    });
    let on_success: EventCallback = Closure::new({
        let request = request.clone();
        let sender = sender.clone();
        move |_| {
            // One that nobody uses would stand in the way of a later delete.
            if sender.is_given_up()
                && let Ok(database) = request.result()
            {
                database.unchecked_ref::<IdbDatabase>().close();
            }
            sender.send(Ok(()));
        }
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

    let Some(opened) = answer_in_time(end).await else {
        // The browser may still open it, and calls these then.
        for callback in [on_upgrade, on_success, on_error] {
            callback.forget();
        }
        return Err(DatabaseError::NoAnswer);
    };
    opened?;
    Ok(request.result().map_err(from_js)?.unchecked_into())
}

fn make_stores(database: &IdbDatabase) -> Result<(), JsValue> {
    for name in STORES.into_iter().chain([COMMIT_PROBE_KEYS]) {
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

/// Who opened the database, and what it found out about the browser.
pub struct Opener {
    /// The key of our record in `database_holder`.
    token: JsValue,
    /// Whether a failed request undoes a transaction after `commit()`. Without
    /// that `commit()` is not called, and writes go out one by one.
    can_commit: bool,
}

impl Opener {
    /// Run it to the end: the browser calls back into it.
    pub async fn new(database: &IdbDatabase) -> Self {
        Self {
            can_commit: failure_undoes_after_commit(database).await,
            ..Self::one_by_one()
        }
    }

    /// One that finds nothing out about the browser, and so never calls
    /// `commit()`. That works everywhere, also in a database with a store
    /// missing.
    pub fn one_by_one() -> Self {
        Self {
            token: Uuid::new_v4().to_string().into(),
            can_commit: false,
        }
    }

    /// The requests that take the place, or check that we still have it. They go
    /// before all others. Only the first one can be refused.
    fn holder_requests(&self, kind: TransactionKind) -> VecDeque<StorageRequest> {
        let token = self.token.clone();
        let put_record = |token: JsValue| {
            request_on(DATABASE_HOLDER, move |holders| {
                let record = Object::new();
                Reflect::set(&record, &HELD_PLACE.into(), &THE_DATABASE.into())?;
                holders.put_with_key(&record, &token)
            })
        };
        match kind {
            TransactionKind::TakePlace => VecDeque::from([
                request_on(DATABASE_HOLDER, |holders| holders.clear()),
                put_record(token),
            ]),
            TransactionKind::Write => VecDeque::from([put_record(token)]),
            TransactionKind::OnlyClear => VecDeque::new(),
            TransactionKind::Read | TransactionKind::MakeRoom => {
                VecDeque::from([request_on(DATABASE_HOLDER, move |holders| {
                    holders.get(&token)
                })])
            }
        }
    }
}

/// A request that is made when its turn comes, in the transaction it gets.
pub type StorageRequest = Box<dyn FnOnce(&IdbTransaction) -> Result<IdbRequest, JsValue>>;

/// A request on the store with this name.
pub fn request_on(
    store_name: &'static str,
    issue: impl FnOnce(&IdbObjectStore) -> Result<IdbRequest, JsValue> + 'static,
) -> StorageRequest {
    Box::new(move |transaction| issue(&transaction.object_store(store_name)?))
}

/// Try it out, with and without a request that is refused. Only the refusal may
/// be what undoes a probe: when the storage is full or fails, the browser undoes
/// one for that reason, which tells nothing. So any doubt counts as no.
async fn failure_undoes_after_commit(database: &IdbDatabase) -> bool {
    let undone_by_refusal = probe_commit(database, true).await.is_some_and(|end| {
        end.was_refused && matches!(end.result, Err(error) if error != DatabaseError::Full)
    });
    undone_by_refusal
        && probe_commit(database, false)
            .await
            .is_some_and(|end| end.result.is_ok())
}

/// A small transaction that ends with `commit()`. With `refusal`, a request in
/// the middle is refused and the last one works. `None` when it cannot be tried,
/// also when there is no `commit`.
async fn probe_commit(database: &IdbDatabase, refusal: bool) -> Option<TransactionEnd> {
    let transaction = begin_transaction(
        database,
        &[COMMIT_PROBE_KEYS],
        "readwrite",
        "relaxed",
        false,
    )
    .ok()?;
    let requests = transaction
        .object_store(COMMIT_PROBE_KEYS)
        .and_then(|store| {
            let mut watched = store.put_with_key(&JsValue::TRUE, &PROBE_KEY.into())?;
            if refusal {
                watched = store.add_with_key(&JsValue::TRUE, &PROBE_KEY.into())?;
            }
            // Works, and leaves the store empty where nothing is undone.
            store.clear()?;
            Ok(watched)
        });
    let Ok(watched) = requests else {
        let _ = transaction.abort();
        return None;
    };
    commit(&transaction).ok()?;
    let (end, _callbacks) = observe_end(&transaction, &watched);
    end.await.ok()
}

fn begin_transaction(
    database: &IdbDatabase,
    stores: &[&str],
    mode: &str,
    durability: &str,
    may_be_cleanup: bool,
) -> Result<IdbTransaction, JsValue> {
    let options = Object::new();
    Reflect::set(&options, &"durability".into(), &durability.into())?;
    let store_names: Array = stores
        .iter()
        .map(|store| JsValue::from_str(store))
        .collect();
    let begin = || {
        database
            .unchecked_ref::<DatabaseWithOptions>()
            .transaction(&store_names, mode, &options)
    };
    let transaction = begin()?;
    if may_be_cleanup || text_field(&transaction, "mode").as_deref() == Some(mode) {
        return Ok(transaction);
    }
    // After a write for which there was no room, Firefox makes the next one of
    // the mode "cleanup", which refuses to put anything. It does that once.
    // One that only clears takes it: that is what the mode is for.
    let _ = transaction.abort();
    begin()
}

/// How a transaction ended.
struct TransactionEnd {
    /// The one request that may be refused was refused, because of a key or an
    /// index.
    was_refused: bool,
    /// Whether the browser stored it.
    result: Result<(), DatabaseError>,
}

/// Call it in the step that made the transaction: the browser calls back after
/// that at the earliest. Keep the callbacks until the end is there.
fn observe_end(
    transaction: &IdbTransaction,
    refusable: &IdbRequest,
) -> (oneshot::Receiver<TransactionEnd>, [EventCallback; 3]) {
    let (sender, end) = EndSender::new();
    let request_was_refused = Rc::new(Cell::new(false));
    // It leaves the event alone, so the error undoes the whole transaction.
    let on_refusable_error: EventCallback = Closure::new({
        let refusable = refusable.clone();
        let request_was_refused = request_was_refused.clone();
        move |_| {
            let error = refusable.error().ok().flatten();
            request_was_refused.set(is_constraint_error(error.as_ref()));
        }
    });
    let on_complete: EventCallback = Closure::new({
        let sender = sender.clone();
        let request_was_refused = request_was_refused.clone();
        move |_| {
            sender.send(TransactionEnd {
                was_refused: request_was_refused.get(),
                result: Ok(()),
            });
        }
    });
    // An error of a request or of the transaction ends in an abort.
    //
    // After `commit` was called, the transaction may name another reason than
    // the refusal. So what the request itself told goes first. The
    // transaction's own reason is as good when it is a refusal: no other
    // request can be refused like that.
    let on_abort: EventCallback = Closure::new({
        let transaction = transaction.clone();
        move |_| {
            let error = transaction.error();
            sender.send(TransactionEnd {
                was_refused: request_was_refused.get() || is_constraint_error(error.as_ref()),
                result: Err(from_js(error.into())),
            });
        }
    });
    refusable.set_onerror(Some(on_refusable_error.as_ref().unchecked_ref()));
    transaction.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
    transaction.set_onabort(Some(on_abort.as_ref().unchecked_ref()));
    (end, [on_refusable_error, on_complete, on_abort])
}

/// Hears when the request has worked, and nothing when it fails. Keep the
/// callback until then, or until the transaction has ended.
fn observe_success(request: &IdbRequest) -> (oneshot::Receiver<()>, EventCallback) {
    let (sender, success) = EndSender::new();
    let on_success: EventCallback = Closure::new(move |_| sender.send(()));
    request.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
    (success, on_success)
}

/// Wait for the result of a request whose transaction is complete. After
/// `commit()` Chromium tells that before it has read a large value: it keeps one
/// in a file of its own, and gives it later. Seen with 2 MB, not with 200 KB.
async fn wait_for_result(request: &IdbRequest) -> Result<(), DatabaseError> {
    if request.ready_state() == IdbRequestReadyState::Done {
        return Ok(());
    }
    let (sender, end) = EndSender::new();
    let on_end: EventCallback = Closure::new(move |_| sender.send(()));
    request.set_onsuccess(Some(on_end.as_ref().unchecked_ref()));
    request.set_onerror(Some(on_end.as_ref().unchecked_ref()));
    end.await.or_else(stopped)?;
    // Such as a file that is gone.
    match request.error().ok().flatten() {
        Some(error) => Err(from_js(error.into())),
        None => Ok(()),
    }
}

fn is_constraint_error(error: Option<&DomException>) -> bool {
    error.is_some_and(|error| error.name() == "ConstraintError")
}

/// End the transaction once its requests are done, without waiting for this
/// tab to take their results. It fails in an old browser, which has none.
// web-sys marks `commit` as deprecated. The IndexedDB standard does not.
#[allow(deprecated)]
fn commit(transaction: &IdbTransaction) -> Result<(), JsValue> {
    transaction.commit()
}

#[derive(Clone, Copy)]
pub enum TransactionKind {
    /// Take the place from whoever has it, and then read or write.
    TakePlace,
    /// Refused when a newer opener has the place.
    Write,
    /// The same, but it changes nothing.
    Read,
    /// Refused as a write is, but it puts nothing, so that it works without any
    /// room: only for requests that delete. The requests go out one by one.
    MakeRoom,
    /// The same without a look at who has the place.
    OnlyClear,
}

impl TransactionKind {
    fn puts_nothing(self) -> bool {
        matches!(self, Self::MakeRoom | Self::OnlyClear)
    }
}

/// Whether the browser does not have our record in `database_holder`, by the
/// request that got it.
fn is_missing(own_record: &IdbRequest) -> Result<bool, DatabaseError> {
    Ok(own_record.result().map_err(from_js)?.is_undefined())
}

/// A transaction that has its place among the others. It calls back into this
/// value, and may still have requests to make: await [`Self::finished`] at once,
/// in a task that no caller can drop.
#[must_use]
pub struct RunningTransaction {
    transaction: IdbTransaction,
    kind: TransactionKind,
    /// How many requests go before those of the caller.
    holder_request_count: usize,
    issued: Vec<IdbRequest>,
    /// They go out one by one.
    waiting: VecDeque<StorageRequest>,
    end: oneshot::Receiver<TransactionEnd>,
    callbacks: [EventCallback; 3],
}

impl RunningTransaction {
    /// Wait until the browser has stored all of it, or none of it. Gives the
    /// requests of the caller, which then have their results.
    pub async fn finished(self) -> Result<Vec<IdbRequest>, DatabaseError> {
        let Self {
            transaction,
            kind,
            holder_request_count,
            mut issued,
            waiting,
            mut end,
            callbacks: _callbacks,
        } = self;

        let mut early_end = None;
        for request in waiting {
            let Some(last) = issued.last() else { break };
            let (success, _on_success) = observe_success(last);
            // The browser keeps the transaction open for what runs right after
            // the callback, as this does.
            if let Either::Right((ended, _)) = select(success, &mut end).await {
                early_end = Some(ended);
                break;
            }
            // Nothing refuses it by itself, as the index does for a write.
            let looked = matches!(kind, TransactionKind::MakeRoom) && issued.len() == 1;
            if looked && is_missing(&issued[0])? {
                let _ = transaction.abort();
                // It still calls back.
                let _ = end.await;
                return Err(DatabaseError::PlaceTaken);
            }
            match request(&transaction) {
                Ok(request) => issued.push(request),
                Err(error) => {
                    let _ = transaction.abort();
                    // It still calls back.
                    let _ = end.await;
                    return Err(from_js(error));
                }
            }
        }
        let end = match early_end {
            Some(ended) => ended,
            None => end.await,
        }
        .or_else(stopped)?;

        // Also when the browser says that it stored the rest all the same: a
        // place that is taken is never told as a save that worked.
        if end.was_refused {
            return Err(DatabaseError::PlaceTaken);
        }
        end.result?;
        for request in &issued {
            wait_for_result(request).await?;
        }
        let requests = issued.split_off(holder_request_count);
        if let (TransactionKind::Read, Some(own_record)) = (kind, issued.first())
            && is_missing(own_record)?
        {
            return Err(DatabaseError::PlaceTaken);
        }
        Ok(requests)
    }
}

/// Start a transaction for this opener, with these requests in this order. When
/// one fails nothing is stored.
pub fn start_transaction(
    database: &IdbDatabase,
    kind: TransactionKind,
    opener: &Opener,
    requests: Vec<StorageRequest>,
) -> Result<RunningTransaction, DatabaseError> {
    let mode = match kind {
        TransactionKind::Read => "readonly",
        _ => "readwrite",
    };
    // Strict: done means on the disk, not only handed to the system.
    let transaction = begin_transaction(database, &STORES, mode, "strict", kind.puts_nothing())
        .map_err(from_js)?;
    // The first request of these has to be looked at before the next one.
    let can_commit = opener.can_commit && !matches!(kind, TransactionKind::MakeRoom);

    let mut waiting = opener.holder_requests(kind);
    let holder_request_count = waiting.len();
    waiting.extend(requests);
    let all_at_once = can_commit || matches!(kind, TransactionKind::Read);
    let count_now = if all_at_once { waiting.len() } else { 1 };
    let issued: Result<Vec<_>, _> = waiting
        .drain(..count_now)
        .map(|request| request(&transaction))
        .collect();
    let issued = match issued {
        Ok(issued) => issued,
        Err(error) => {
            // Fails only when the browser has ended the transaction already.
            let _ = transaction.abort();
            return Err(from_js(error));
        }
    };
    if can_commit {
        // It worked in the probe. If not here, the transaction ends by itself.
        let _ = commit(&transaction);
    }

    let (end, callbacks) = observe_end(&transaction, &issued[0]);
    Ok(RunningTransaction {
        transaction,
        kind,
        holder_request_count,
        issued,
        waiting,
        end,
        callbacks,
    })
}
