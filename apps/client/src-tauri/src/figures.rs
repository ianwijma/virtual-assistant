//! The figure files service of the app: it takes the figures the server tells
//! (`figure_files.assistant_figures`), and fetches each package it does not
//! have over HTTPS, pinned to the server's key, with the device credential.
//!
//! The observer decodes a frame, and only the figures become a snapshot: the
//! figures plus the connection the app was on, captured once. The newest
//! snapshot waits in one slot for the worker, a thread of its own so the disk
//! and database work of the store does not block the async runtime.
//!
//! A download is made by a fetcher built from the snapshot's own connection:
//! its pinned key and credential never change, so a request cannot go
//! to another server than the one the figures came from. The worker owns the
//! map of downloads under way, keyed by connection and package hash. A task is
//! aborted when its entry leaves the map, so none runs detached.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex, MutexGuard};
use std::time::Duration;

use futures::channel::mpsc;
use futures::future::BoxFuture;
use futures::{FutureExt, StreamExt};
use heem_bridge::native_network::pinned_client_config;
use heem_core::figures::port::{
    FetchError, FigurePackageFetch, FigurePackageStore, StoredFigurePackage,
};
use heem_core::figures::{FigureFiles, ShippedFigures, package_hash};
use heem_core::ports::PortError;
use heem_core::ports::storage::KeptSignIn;
use heem_protocol::Envelope;
use heem_protocol::figure_files::{
    AssistantFigures, FIGURE_PACKAGE_MAX_BYTES, FigurePackageRef, figure_package_path,
};
use heem_protocol::ids::AssistantId;

use crate::storage::DeviceStore;
use crate::stored_server::StoredServer;

/// The figure zips that ship with the app. None: the app ships no figures
/// (decision 1413). The one place to fill in if that changes.
fn shipped_figures() -> ShippedFigures {
    ShippedFigures::default()
}

/// How long the app waits to connect to the server for a package.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long one package request may take in all.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// Which connection the app is on: the one normalised form every comparison
/// uses, built in one place from what the app stores. The address is kept as the
/// page wrote it in `server.json` (`home.local:8443`) and as the relay wrote it
/// with the sign-in (`wss://home.local:8443/connection`); both give one origin.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ConnectionIdentity {
    /// The server as `host:port`, lower case, without scheme or path.
    pub origin: String,
    /// The fingerprint of the server's key it is pinned to, lower case.
    pub pinned_key: String,
    /// Which credential the device is signed in with: a hash, so the secret is
    /// not kept in a queue. A new pairing with the same server is another one.
    pub credential_id: u64,
}

/// A stable id of a credential, within one run of the app.
fn credential_id_of(credential: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    credential.hash(&mut hasher);
    hasher.finish()
}

/// The origin of an address in either stored form.
fn origin_of(address: &str) -> String {
    let address = address.trim();
    let address = address
        .strip_prefix("wss://")
        .or_else(|| address.strip_prefix("ws://"))
        .unwrap_or(address);
    let host_and_port = address.split('/').next().unwrap_or(address);
    host_and_port.to_ascii_lowercase()
}

/// The connection of the app now: its identity, and the credential it is signed
/// in with.
#[derive(Clone, PartialEq, Eq)]
pub struct CurrentConnection {
    pub identity: ConnectionIdentity,
    pub credential: String,
    /// The `host:port` the server is reached at now. It is another one than the
    /// identity's when the device is away, and it says nothing about who the
    /// server is: the pinned key does.
    pub reached_at: String,
    /// Which connection of this run it is: a new one has another number, also
    /// at the same address.
    pub number: u64,
}

/// Reads the connection the app is on now. `None` when there is none, it has no
/// pinned key yet, or the kept sign-in is not for it: a figure is never fetched
/// from an unpinned server, or with a credential from another one.
pub type ConnectionSource = Arc<dyn Fn() -> Option<CurrentConnection> + Send + Sync>;

/// The connection, from the server the app chose (`server.json`) and the kept
/// sign-in of the device store. The one place the two stored forms meet.
pub fn current_connection(
    chosen: &StoredServer,
    signed_in: Option<KeptSignIn>,
) -> Option<CurrentConnection> {
    let signed_in = signed_in?;
    let pinned_key = chosen.pin.as_deref()?.to_ascii_lowercase();
    let origin = origin_of(&chosen.address);
    let signed_in_key = signed_in.server_key_fingerprint.as_deref()?;
    if origin_of(&signed_in.address) != origin || signed_in_key.to_ascii_lowercase() != pinned_key {
        return None;
    }
    Some(CurrentConnection {
        reached_at: origin.clone(),
        number: 0,
        identity: ConnectionIdentity {
            origin,
            pinned_key,
            credential_id: credential_id_of(&signed_in.credential.0),
        },
        credential: signed_in.credential.0,
    })
}

/// The source of the connection of the app: the server it chose, the device
/// store it is signed in in, and the address it reached the server at last.
pub fn connection_source(
    chosen: Arc<StdMutex<StoredServer>>,
    store: Arc<DeviceStore>,
    reached: impl Fn() -> Option<(String, u64)> + Send + Sync + 'static,
) -> ConnectionSource {
    Arc::new(move || {
        let signed_in = store.kept_now().ok().flatten();
        let mut current = current_connection(&lock(&chosen), signed_in)?;
        if let Some((address, number)) = reached() {
            current.reached_at = address;
            current.number = number;
        }
        Some(current)
    })
}

fn lock<T>(state: &StdMutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// Gets packages from one server. What implements it is built from one
/// connection and never changes.
pub trait PackageGet: Send + Sync {
    /// The zip with this hash. The future owns what it needs.
    fn get(&self, package_hash: &str) -> BoxFuture<'static, Result<Vec<u8>, FetchError>>;
}

/// Builds the fetcher of a snapshot from the connection it was captured on.
pub type FetcherBuilder =
    Arc<dyn Fn(&CurrentConnection) -> Result<Arc<dyn PackageGet>, PortError> + Send + Sync>;

/// Fetches packages from one server: `GET /figures/{hash}.zip` over TLS that
/// trusts only the pinned key, with the credential. Built once from the
/// connection of a snapshot; nothing in it is changed after.
pub struct SnapshotFetcher {
    origin: String,
    credential: String,
    client: reqwest::Client,
}

impl SnapshotFetcher {
    pub fn new(connection: &CurrentConnection) -> Result<Self, PortError> {
        let client = reqwest::Client::builder()
            .use_preconfigured_tls(pinned_client_config(Some(
                connection.identity.pinned_key.clone(),
            ))?)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|e| PortError::other(e.to_string()))?;
        Ok(Self {
            origin: connection.reached_at.clone(),
            credential: connection.credential.clone(),
            client,
        })
    }
}

/// The largest photo the server keeps: 2 MB.
const PHOTO_MAX_BYTES: usize = 2 * 1024 * 1024;

impl SnapshotFetcher {
    /// One wallpaper picture: `GET /wallpapers/pictures/{picture_id}` with the
    /// credential. Its media type and bytes, or none when the server has no
    /// such picture.
    pub async fn wallpaper_picture(
        &self,
        picture_id: &str,
    ) -> Result<Option<(String, Vec<u8>)>, PortError> {
        // An id is a plain token: nothing that could change the path.
        if picture_id.is_empty()
            || !picture_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Ok(None);
        }
        let mut response = self
            .client
            .get(format!(
                "https://{}/wallpapers/pictures/{picture_id}",
                self.origin
            ))
            .bearer_auth(&self.credential)
            .send()
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if response.status() != reqwest::StatusCode::OK {
            return Err(PortError::other(format!(
                "the server answered {} for the wallpaper picture",
                response.status()
            )));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_owned();
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?
        {
            if body.len() + chunk.len() > heem_protocol::wallpapers::WALLPAPER_PICTURE_MAX_BYTES {
                return Err(PortError::other("the wallpaper picture is too large"));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Some((content_type, body)))
    }

    /// The photo of a person: `GET /people/{person_id}/photo` over the same
    /// pinned connection, with the credential. Its media type and bytes, or
    /// none when the person has no photo.
    pub async fn person_photo(
        &self,
        person_id: &str,
    ) -> Result<Option<(String, Vec<u8>)>, PortError> {
        // An id is a plain token: nothing that could change the path.
        if person_id.is_empty()
            || !person_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Ok(None);
        }
        let mut response = self
            .client
            .get(format!("https://{}/people/{person_id}/photo", self.origin))
            .bearer_auth(&self.credential)
            .send()
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if response.status() != reqwest::StatusCode::OK {
            return Err(PortError::other(format!(
                "the server answered {} for the photo",
                response.status()
            )));
        }
        check_length(response.content_length(), PHOTO_MAX_BYTES)?;
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_owned();
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?
        {
            push_chunk(&mut body, &chunk, PHOTO_MAX_BYTES)?;
        }
        Ok(Some((content_type, body)))
    }
}

impl SnapshotFetcher {
    /// The address of the bytes of a clipboard item. The id is a plain token.
    fn clipboard_content_url(&self, clipboard_item_id: &str) -> Result<String, PortError> {
        if clipboard_item_id.is_empty()
            || !clipboard_item_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(PortError::other("clipboard content: not an id"));
        }
        Ok(format!(
            "https://{}{}",
            self.origin,
            heem_protocol::clipboard::CLIPBOARD_CONTENT_ROUTE
                .replace("{clipboard_item_id}", clipboard_item_id)
        ))
    }

    /// Send the bytes of a clipboard item: `PUT /clipboard/contents/{id}` with the
    /// media type, over the same pinned connection and credential.
    pub async fn put_clipboard_content(
        &self,
        clipboard_item_id: &str,
        media_type: &str,
        content_bytes: Vec<u8>,
    ) -> Result<(), PortError> {
        let response = self
            .client
            .put(self.clipboard_content_url(clipboard_item_id)?)
            .bearer_auth(&self.credential)
            .header(reqwest::header::CONTENT_TYPE, media_type)
            .body(content_bytes)
            .send()
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?;
        if response.status().is_success() {
            return Ok(());
        }
        Err(PortError::other(format!(
            "the server answered {} for the clipboard content",
            response.status()
        )))
    }

    /// Get the bytes of a clipboard item: `GET /clipboard/contents/{id}`. None
    /// while the server does not hold them yet.
    pub async fn get_clipboard_content(
        &self,
        clipboard_item_id: &str,
    ) -> Result<Option<Vec<u8>>, PortError> {
        let limit = usize::try_from(heem_protocol::clipboard::MAX_CLIPBOARD_CONTENT_BYTES)
            .unwrap_or(usize::MAX);
        let mut response = self
            .client
            .get(self.clipboard_content_url(clipboard_item_id)?)
            .bearer_auth(&self.credential)
            .send()
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if response.status() != reqwest::StatusCode::OK {
            return Err(PortError::other(format!(
                "the server answered {} for the clipboard content",
                response.status()
            )));
        }
        check_length(response.content_length(), limit)?;
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| PortError::unavailable(e.to_string()))?
        {
            push_chunk(&mut body, &chunk, limit)?;
        }
        Ok(Some(body))
    }
}

impl PackageGet for SnapshotFetcher {
    fn get(&self, package_hash: &str) -> BoxFuture<'static, Result<Vec<u8>, FetchError>> {
        let url = format!(
            "https://{}{}",
            self.origin,
            figure_package_path(package_hash)
        );
        download(self.client.clone(), url, self.credential.clone()).boxed()
    }
}

/// The builder of the app: the real fetcher.
fn https_builder() -> FetcherBuilder {
    Arc::new(|connection| Ok(Arc::new(SnapshotFetcher::new(connection)?) as Arc<dyn PackageGet>))
}

/// Get a package, reading the body by chunks and refusing it over the limit.
async fn download(
    client: reqwest::Client,
    url: String,
    credential: String,
) -> Result<Vec<u8>, FetchError> {
    let mut response = client
        .get(url)
        .bearer_auth(credential)
        .send()
        .await
        .map_err(|e| PortError::unavailable(e.to_string()))?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(PortError::other(format!(
            "the server answered {} for the figure package",
            response.status()
        )));
    }
    check_length(response.content_length(), FIGURE_PACKAGE_MAX_BYTES)?;
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| PortError::unavailable(e.to_string()))?
    {
        push_chunk(&mut body, &chunk, FIGURE_PACKAGE_MAX_BYTES)?;
    }
    Ok(body)
}

/// Refuse a package at once when the server says it is over the limit.
fn check_length(content_length: Option<u64>, limit: usize) -> Result<(), PortError> {
    match content_length {
        Some(length) if length > limit as u64 => Err(PortError::other(
            "the figure package is over the 50 MB limit",
        )),
        _ => Ok(()),
    }
}

/// Add a chunk of the body, and refuse as soon as the body is over the limit.
fn push_chunk(body: &mut Vec<u8>, chunk: &[u8], limit: usize) -> Result<(), PortError> {
    if body.len() + chunk.len() > limit {
        return Err(PortError::other(
            "the figure package is over the 50 MB limit",
        ));
    }
    body.extend_from_slice(chunk);
    Ok(())
}

/// A fetch that never fetches: the figure files of the service only look up
/// what is shipped or kept; downloads are made by the service itself.
struct NoFetch;

#[async_trait::async_trait]
impl FigurePackageFetch for NoFetch {
    async fn fetch(&self, _package_hash: &str) -> Result<Vec<u8>, FetchError> {
        Err(PortError::unavailable("the package is not kept"))
    }
}

/// The figures the server told, and the connection the app was on when they
/// came. Immutable: it is only taken or replaced as a whole.
struct Snapshot {
    told: AssistantFigures,
    connection: CurrentConnection,
}

/// A download that ended, on the task that made it.
struct Finished {
    key: DownloadKey,
    generation: u64,
    result: Result<Vec<u8>, FetchError>,
}

/// A package from one connection: a download of a connection that is over does
/// not stand in for a new one.
#[derive(Clone, PartialEq, Eq, Hash)]
struct DownloadKey {
    identity: ConnectionIdentity,
    connection_number: u64,
    package_hash: String,
}

/// A download under way. Dropping it aborts the request.
struct Download {
    generation: u64,
    record: StoredFigurePackage,
    task: tauri::async_runtime::JoinHandle<()>,
}

impl Drop for Download {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The figure files service of the app. One worker owns it.
pub struct FigureService {
    source: ConnectionSource,
    build_fetcher: FetcherBuilder,
    store: DeviceStore,
    files: FigureFiles<NoFetch, DeviceStore>,
    in_flight: HashMap<DownloadKey, Download>,
    next_generation: u64,
    finished: mpsc::UnboundedSender<Finished>,
    finished_queue: Option<mpsc::UnboundedReceiver<Finished>>,
    /// Told, for each assistant, when a package for it was stored.
    on_stored: Option<Arc<crate::device_copy::Notice<AssistantId>>>,
}

impl FigureService {
    /// Fire `notice` for each assistant whose package was just stored.
    pub fn with_stored_notice(
        mut self,
        notice: Arc<crate::device_copy::Notice<AssistantId>>,
    ) -> Self {
        self.on_stored = Some(notice);
        self
    }

    pub fn new(source: ConnectionSource, store: &DeviceStore) -> Self {
        Self::with_fetcher_builder(source, store, https_builder())
    }

    /// A service whose fetchers come from `build_fetcher`.
    pub fn with_fetcher_builder(
        source: ConnectionSource,
        store: &DeviceStore,
        build_fetcher: FetcherBuilder,
    ) -> Self {
        let (finished, finished_queue) = mpsc::unbounded();
        Self {
            source,
            build_fetcher,
            store: store.clone(),
            files: FigureFiles::new(NoFetch, store.clone(), shipped_figures()),
            in_flight: HashMap::new(),
            next_generation: 0,
            finished,
            finished_queue: Some(finished_queue),
            on_stored: None,
        }
    }

    /// Act on a snapshot: keep the figures at once, then start a download for
    /// each package that is not kept and not already coming from this
    /// connection. Downloads of packages no longer wanted, or from a connection
    /// the app has left, are dropped. A snapshot of a connection the app has
    /// left is dropped whole.
    async fn handle(&mut self, snapshot: Snapshot) {
        let Snapshot { told, connection } = snapshot;
        let still_here = (self.source)().is_some_and(|now| now.identity == connection.identity);
        if !still_here {
            eprintln!(
                "heem: figures from {} dropped: the connection changed",
                connection.identity.origin
            );
            return;
        }
        let with_figure: Vec<(AssistantId, FigurePackageRef)> = told
            .assistants
            .iter()
            .filter_map(|entry| Some((entry.assistant_id.clone(), entry.figure.clone()?)))
            .collect();
        let readable_before = self.store.readable_figure_packages();
        self.files.apply(told);
        // On the worker thread, like the store work above and below.
        // Packages being downloaded or written are never removed.
        let in_flight_hashes: HashSet<String> = self
            .in_flight
            .keys()
            .map(|key| key.package_hash.clone())
            .collect();
        self.store
            .remove_unused_figure_packages(&in_flight_hashes)
            .await;
        // An assistant whose read now returns another package, other choices
        // for the same one, or none is told, though nothing was downloaded: a kept package was assigned, or
        // an assignment was removed.
        if let Some(notice) = &self.on_stored {
            let readable_after = self.store.readable_figure_packages();
            let assistants: HashSet<&AssistantId> = readable_before
                .keys()
                .chain(readable_after.keys())
                .collect();
            for assistant_id in assistants {
                if readable_before.get(assistant_id) != readable_after.get(assistant_id) {
                    notice.fire(assistant_id.clone());
                }
            }
        }
        let mut wanted: BTreeMap<String, FigurePackageRef> = BTreeMap::new();
        for (assistant_id, figure) in with_figure {
            if self.files.package_for(&assistant_id).await.is_err() {
                wanted.entry(figure.package_hash.clone()).or_insert(figure);
            }
        }
        self.in_flight.retain(|key, _| {
            key.identity == connection.identity
                && key.connection_number == connection.number
                && wanted.contains_key(&key.package_hash)
        });
        let mut fetcher: Option<Arc<dyn PackageGet>> = None;
        for (hash, figure) in wanted {
            let key = DownloadKey {
                identity: connection.identity.clone(),
                connection_number: connection.number,
                package_hash: hash.clone(),
            };
            if self.in_flight.contains_key(&key) {
                continue;
            }
            if fetcher.is_none() {
                match (self.build_fetcher)(&connection) {
                    Ok(built) => fetcher = Some(built),
                    Err(error) => {
                        eprintln!("heem: no figure fetcher: {error}");
                        return;
                    }
                }
            }
            let Some(fetcher) = &fetcher else { return };
            self.next_generation += 1;
            let generation = self.next_generation;
            let request = fetcher.get(&hash);
            let finished = self.finished.clone();
            let finished_key = key.clone();
            let task = tauri::async_runtime::spawn(async move {
                let result = request.await;
                let _ = finished.unbounded_send(Finished {
                    key: finished_key,
                    generation,
                    result,
                });
            });
            self.in_flight.insert(
                key,
                Download {
                    generation,
                    record: StoredFigurePackage {
                        package_hash: hash,
                        figure_id: figure.figure_id,
                        figure_version: figure.figure_version,
                    },
                    task,
                },
            );
        }
    }

    /// A download ended: check it and keep it. One that was dropped from the map
    /// meanwhile is ignored.
    async fn finish(&mut self, finished: Finished) {
        let Finished {
            key,
            generation,
            result,
        } = finished;
        if self
            .in_flight
            .get(&key)
            .is_none_or(|download| download.generation != generation)
        {
            return;
        }
        let Some(download) = self.in_flight.remove(&key) else {
            return;
        };
        let package_bytes = match result {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("heem: figure package {}: {error}", key.package_hash);
                return;
            }
        };
        if package_bytes.len() > FIGURE_PACKAGE_MAX_BYTES {
            eprintln!(
                "heem: figure package {} is over the 50 MB limit",
                key.package_hash
            );
        } else if package_hash(&package_bytes) != key.package_hash {
            eprintln!(
                "heem: figure package {} does not match its hash",
                key.package_hash
            );
        } else {
            // On the worker thread, which is not the async runtime.
            self.store
                .keep(download.record.clone(), package_bytes)
                .await;
            if let Some(notice) = &self.on_stored {
                use heem_core::figures::port::AssistantFigureStore;
                for figure in self.store.assistant_figures() {
                    let wanted = figure.figure.as_ref().map(|f| f.package_hash.as_str());
                    if wanted == Some(key.package_hash.as_str()) {
                        notice.fire(figure.assistant_id);
                    }
                }
            }
        }
    }

    /// Take the newest snapshot each time the worker is woken, and keep the
    /// downloads that end, until the queue is dropped.
    async fn run(mut self, pending: Arc<Pending>, mut wake: mpsc::Receiver<()>) {
        let Some(mut finished_queue) = self.finished_queue.take() else {
            return;
        };
        loop {
            futures::select! {
                woken = wake.next() => {
                    if woken.is_none() {
                        break;
                    }
                    while let Some(snapshot) = pending.take() {
                        self.handle(snapshot).await;
                    }
                }
                finished = finished_queue.next() => {
                    if let Some(finished) = finished {
                        self.finish(finished).await;
                    }
                }
            }
        }
    }
}

/// The newest snapshot that waits for the worker. Each snapshot is the full
/// list of figures, so a newer one replaces an older one not taken yet.
#[derive(Default)]
struct Pending(StdMutex<Option<Snapshot>>);

impl Pending {
    fn put(&self, snapshot: Snapshot) {
        *lock(&self.0) = Some(snapshot);
    }

    fn take(&self) -> Option<Snapshot> {
        lock(&self.0).take()
    }
}

/// Where the observer of the server's messages puts them.
pub struct FigureQueue {
    pending: Arc<Pending>,
    wake: StdMutex<mpsc::Sender<()>>,
    source: ConnectionSource,
    /// Whether the dead worker is reported already.
    reported_dead: AtomicBool,
}

impl FigureQueue {
    fn new(source: ConnectionSource, pending: Arc<Pending>, wake: mpsc::Sender<()>) -> Self {
        Self {
            pending,
            wake: StdMutex::new(wake),
            source,
            reported_dead: AtomicBool::new(false),
        }
    }

    /// Queue a message from the server. Only a frame that decodes as the
    /// assistants' figures is kept; every other frame is ignored. The snapshot
    /// takes the connection the app is on now, and is dropped when the app is
    /// not signed in to a pinned server. It does not block.
    pub fn push(&self, text: &str) {
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        let Some(Ok(told)) = envelope.decode::<AssistantFigures>() else {
            return;
        };
        let Some(connection) = (self.source)() else {
            eprintln!("heem: figures dropped: the app is not signed in to a pinned server");
            return;
        };
        self.pending.put(Snapshot { told, connection });
        // A full channel already holds a wake-up the worker has not seen.
        let woken = lock(&self.wake).try_send(());
        if woken.is_err_and(|error| error.is_disconnected())
            && !self.reported_dead.swap(true, Ordering::SeqCst)
        {
            eprintln!("heem: the figure files worker has stopped; figures are not kept");
        }
    }
}

/// Start the one worker of the service, and give the queue that feeds it. The
/// worker ends when the queue is dropped. A worker that did not start or has
/// stopped is reported once, on the first push after.
pub fn start(service: FigureService) -> FigureQueue {
    let pending = Arc::new(Pending::default());
    let (wake, woken) = mpsc::channel(1);
    let source = service.source.clone();
    let worker = std::thread::Builder::new()
        .name("figure-files".to_owned())
        .spawn({
            let pending = pending.clone();
            move || futures::executor::block_on(service.run(pending, woken))
        });
    if let Err(error) = worker {
        eprintln!("heem: the figure files worker did not start: {error}");
    }
    FigureQueue::new(source, pending, wake)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use futures::executor::block_on;
    use heem_core::figures::port::{AssistantFigureStore, FigurePackageStore};
    use heem_core::ports::storage::SignInStore;
    use heem_protocol::MessageId;
    use heem_protocol::figure_files::AssistantFigure;

    use super::*;

    const AXOLOTL: &[u8] = include_bytes!("../../../../figures/axolotl/package/axolotl.zip");

    /// What a request asked: (origin, credential, package hash).
    type Request = (String, String, String);

    /// A fake network: records every request with the connection of the fetcher
    /// that made it, and may stall the first one for ever.
    struct FakeNetwork {
        requests: StdMutex<Vec<Request>>,
        stall_first: bool,
        /// The zip every request is answered with.
        served: Vec<u8>,
    }

    impl FakeNetwork {
        fn new(stall_first: bool) -> Arc<Self> {
            Self::serving(stall_first, AXOLOTL.to_vec())
        }

        fn serving(stall_first: bool, served: Vec<u8>) -> Arc<Self> {
            Arc::new(Self {
                requests: StdMutex::new(Vec::new()),
                stall_first,
                served,
            })
        }

        fn requests(&self) -> Vec<Request> {
            lock(&self.requests).clone()
        }

        fn builder(self: &Arc<Self>) -> FetcherBuilder {
            let network = self.clone();
            Arc::new(move |connection| {
                Ok(Arc::new(FakeGet {
                    origin: connection.reached_at.clone(),
                    credential: connection.credential.clone(),
                    network: network.clone(),
                }) as Arc<dyn PackageGet>)
            })
        }
    }

    struct FakeGet {
        origin: String,
        credential: String,
        network: Arc<FakeNetwork>,
    }

    impl PackageGet for FakeGet {
        fn get(&self, package_hash: &str) -> BoxFuture<'static, Result<Vec<u8>, FetchError>> {
            let count = {
                let mut requests = lock(&self.network.requests);
                requests.push((
                    self.origin.clone(),
                    self.credential.clone(),
                    package_hash.to_owned(),
                ));
                requests.len()
            };
            let stall = self.network.stall_first && count == 1;
            let served = self.network.served.clone();
            async move {
                if stall {
                    futures::future::pending::<()>().await;
                }
                Ok(served)
            }
            .boxed()
        }
    }

    fn connection(origin: &str, credential: &str) -> CurrentConnection {
        CurrentConnection {
            identity: ConnectionIdentity {
                origin: origin.to_owned(),
                pinned_key: "pin".to_owned(),
                credential_id: credential_id_of(credential),
            },
            credential: credential.to_owned(),
            reached_at: origin.to_owned(),
            number: 1,
        }
    }

    /// A connection source the test can switch.
    fn switchable(
        first: CurrentConnection,
    ) -> (Arc<StdMutex<Option<CurrentConnection>>>, ConnectionSource) {
        let current = Arc::new(StdMutex::new(Some(first)));
        let source: ConnectionSource = {
            let current = current.clone();
            Arc::new(move || lock(&current).clone())
        };
        (current, source)
    }

    fn new_store() -> (tempfile::TempDir, DeviceStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        (dir, store)
    }

    #[test]
    fn a_new_pairing_with_the_same_server_is_another_identity() {
        let server = StoredServer {
            address: "home.local:8443".to_owned(),
            pin: Some("ab12".to_owned()),
        };
        let signed_in = |credential: &str| KeptSignIn {
            address: "wss://home.local:8443/connection".to_owned(),
            server_key_fingerprint: Some("ab12".to_owned()),
            credential: heem_protocol::ids::Credential(credential.to_owned()),
        };
        let old = current_connection(&server, Some(signed_in("old"))).unwrap();
        let again = current_connection(&server, Some(signed_in("old"))).unwrap();
        let new = current_connection(&server, Some(signed_in("new"))).unwrap();
        assert_eq!(old.identity, again.identity);
        assert_ne!(old.identity, new.identity);
        // Another key under the same address is no connection at all.
        let other_key = KeptSignIn {
            server_key_fingerprint: Some("ff".to_owned()),
            ..signed_in("old")
        };
        assert!(current_connection(&server, Some(other_key)).is_none());
    }

    /// Wait until the worker has done what the test waits for. It fails after
    /// five seconds instead of hanging.
    fn wait_for(done: impl Fn() -> bool) {
        for _ in 0..500 {
            if done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the worker did not finish");
    }

    #[test]
    fn a_snapshot_on_the_connection_the_app_really_stored_is_applied_and_fetched() {
        let (dir, store) = new_store();
        // The forms the app really writes: the page's address and the pin in
        // `server.json`, the relay's `wss` URL and the key with the sign-in.
        let file = crate::stored_server::path(dir.path());
        crate::stored_server::write(
            &file,
            &StoredServer {
                address: "home.local:8443".to_owned(),
                pin: Some("AB12".to_owned()),
            },
        )
        .unwrap();
        store.keep_person_with_sign_in(None);
        block_on(SignInStore::keep(
            &store,
            KeptSignIn {
                address: "wss://home.local:8443/connection".to_owned(),
                server_key_fingerprint: Some("ab12".to_owned()),
                credential: heem_protocol::ids::Credential("device-credential".to_owned()),
            },
        ))
        .unwrap();
        let chosen_server = Arc::new(StdMutex::new(
            crate::stored_server::read(&file).unwrap_or_default(),
        ));
        let source = connection_source(chosen_server, Arc::new(store.clone()), || None);
        let network = FakeNetwork::new(false);
        let queue = start(FigureService::with_fetcher_builder(
            source,
            &store,
            network.builder(),
        ));
        let told = told_for("assistant-1");

        queue.push(&text_of(&told, 1));

        wait_for(|| block_on(store.stored(&package_hash(AXOLOTL))).is_some());
        assert_eq!(store.assistant_figures(), told.assistants);
        assert_eq!(
            network.requests(),
            vec![(
                "home.local:8443".to_owned(),
                "device-credential".to_owned(),
                package_hash(AXOLOTL)
            )]
        );
    }

    fn told_for(assistant: &str) -> AssistantFigures {
        told_version(assistant, "1", AXOLOTL)
    }

    /// The axolotl as one version of it, whose zip is `package_bytes`.
    fn told_version(assistant: &str, version: &str, package_bytes: &[u8]) -> AssistantFigures {
        AssistantFigures {
            assistants: vec![AssistantFigure {
                assistant_id: AssistantId(assistant.to_string()),
                figure: Some(FigurePackageRef {
                    figure_id: "axolotl".to_string(),
                    figure_version: version.to_string(),
                    package_hash: package_hash(package_bytes),
                    choices: BTreeMap::new(),
                }),
            }],
        }
    }

    /// An updated figure: the device holds version 1, kept and assigned. The
    /// server tells version 2 with another hash. It is fetched once, shown, and
    /// the next snapshot of it is served from the store.
    #[test]
    fn an_updated_figure_is_fetched_once_and_then_used_from_the_store() {
        let (_dir, store) = new_store();
        let version_two: Vec<u8> = [AXOLOTL, b"-version-2"].concat();
        let (hash_one, hash_two) = (package_hash(AXOLOTL), package_hash(&version_two));
        assert_ne!(hash_one, hash_two);
        block_on(FigurePackageStore::keep(
            &store,
            StoredFigurePackage {
                package_hash: hash_one.clone(),
                figure_id: "axolotl".to_owned(),
                figure_version: "1".to_owned(),
            },
            AXOLOTL.to_vec(),
        ));
        store.replace_assistant_figures(&told_for("assistant-1").assistants);
        let (_current, source) = switchable(connection("home.local:8443", "credential"));
        let network = FakeNetwork::serving(false, version_two.clone());
        let queue = start(FigureService::with_fetcher_builder(
            source,
            &store,
            network.builder(),
        ));
        let updated = told_version("assistant-1", "2", &version_two);

        queue.push(&text_of(&updated, 1));

        wait_for(|| block_on(store.stored(&hash_two)).is_some());
        assert_eq!(store.assistant_figures(), updated.assistants);
        assert_eq!(network.requests().len(), 1);
        assert_eq!(network.requests()[0].2, hash_two);
        // A new service of the device shows version 2 from the store, with no fetch.
        let files = FigureFiles::new(NoFetch, store.clone(), shipped_figures());
        let loaded = block_on(files.package_for(&AssistantId("assistant-1".to_owned()))).unwrap();
        assert_eq!(loaded.source, heem_core::figures::PackageSource::Stored);
        assert_eq!(loaded.package_bytes, version_two);
        // The same figure told again, to another assistant too, is not fetched again.
        let again = AssistantFigures {
            assistants: [
                updated.assistants.clone(),
                told_version("assistant-2", "2", &version_two).assistants,
            ]
            .concat(),
        };
        queue.push(&text_of(&again, 2));
        wait_for(|| store.assistant_figures() == again.assistants);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(network.requests().len(), 1);
    }

    fn text_of(told: &AssistantFigures, id: u32) -> String {
        Envelope::new(MessageId(id), told)
            .unwrap()
            .to_json()
            .unwrap()
    }

    /// A kept package assigned to another assistant, or an assignment removed:
    /// no download happens, and the page is still told.
    #[test]
    fn a_change_to_a_kept_package_or_a_removed_assignment_is_told() {
        let (_dir, store) = new_store();
        block_on(FigurePackageStore::keep(
            &store,
            StoredFigurePackage {
                package_hash: package_hash(AXOLOTL),
                figure_id: "axolotl".to_owned(),
                figure_version: "1".to_owned(),
            },
            AXOLOTL.to_vec(),
        ));
        store.replace_assistant_figures(&told_for("assistant-1").assistants);
        let (_current, source) = switchable(connection("home.local:8443", "credential"));
        let network = FakeNetwork::new(false);
        let told = Arc::new(StdMutex::new(Vec::new()));
        let notice = Arc::new(crate::device_copy::Notice::default());
        notice.set({
            let told = told.clone();
            move |assistant: AssistantId| lock(&told).push(assistant.0)
        });
        let queue = start(
            FigureService::with_fetcher_builder(source, &store, network.builder())
                .with_stored_notice(notice),
        );

        // The same package, now for assistant 2 as well.
        let both = AssistantFigures {
            assistants: [
                told_for("assistant-1").assistants,
                told_for("assistant-2").assistants,
            ]
            .concat(),
        };
        queue.push(&text_of(&both, 1));
        wait_for(|| lock(&told).contains(&"assistant-2".to_owned()));
        // Assistant 1 is told nothing of a package that did not change.
        assert_eq!(*lock(&told), ["assistant-2"]);

        // Assistant 1 loses its figure: told, though nothing was downloaded.
        queue.push(&text_of(&told_for("assistant-2"), 2));
        wait_for(|| lock(&told).len() == 2);
        assert_eq!(*lock(&told), ["assistant-2", "assistant-1"]);

        // Another choice for the same package.
        let mut gold = told_for("assistant-2");
        if let Some(figure) = gold.assistants[0].figure.as_mut() {
            figure.choices.insert("colour".into(), "gold".into());
        }
        queue.push(&text_of(&gold, 3));
        wait_for(|| lock(&told).len() == 3);
        assert_eq!(lock(&told).last().map(String::as_str), Some("assistant-2"));
        assert!(network.requests().is_empty());
    }

    #[test]
    fn a_body_over_the_limit_is_refused_as_soon_as_it_passes_the_limit() {
        assert!(check_length(Some(11), 10).is_err());
        assert!(check_length(Some(10), 10).is_ok());
        let mut body = Vec::new();
        assert!(push_chunk(&mut body, &[0; 6], 10).is_ok());
        assert!(push_chunk(&mut body, &[0; 4], 10).is_ok());
        assert!(push_chunk(&mut body, &[0; 1], 10).is_err());
        assert_eq!(body.len(), 10);
    }

    #[test]
    fn only_the_newest_waiting_snapshot_is_kept() {
        let pending = Pending::default();
        let here = connection("home.local:8443", "credential");
        for assistant in ["first", "second"] {
            pending.put(Snapshot {
                told: told_for(assistant),
                connection: here.clone(),
            });
        }
        assert_eq!(
            pending.take().map(|snapshot| snapshot.told.assistants),
            Some(told_for("second").assistants)
        );
        assert!(pending.take().is_none());
    }

    /// Finding 3: only a frame that decodes as the figures becomes a snapshot.
    #[test]
    fn a_frame_that_only_mentions_the_figures_type_is_ignored() {
        let (_current, source) = switchable(connection("home.local:8443", "credential"));
        let pending = Arc::new(Pending::default());
        let (wake, _woken) = mpsc::channel(1);
        let queue = FigureQueue::new(source, pending.clone(), wake);
        let first = told_for("assistant-1");
        queue.push(&text_of(&first, 1));

        // Another type with the text in its body, the right type with a body
        // that does not decode, and something that is no envelope at all.
        queue.push(
            r#"{"type":"chat.message","id":2,"body":{"text":"figure_files.assistant_figures"}}"#,
        );
        queue
            .push(r#"{"type":"figure_files.assistant_figures","id":3,"body":{"assistants":"no"}}"#);
        queue.push("figure_files.assistant_figures");

        let kept = pending.take().expect("the first snapshot is still waiting");
        assert_eq!(kept.told.assistants, first.assistants);
        assert!(pending.take().is_none());
    }

    /// Findings 2 and 4: the first download has really started and never
    /// answers; the next snapshot is kept at once, and wanting the same package
    /// from the same connection does not start a second request.
    #[test]
    fn a_stalled_download_does_not_delay_the_next_snapshot_or_start_a_second_one() {
        let (_dir, store) = new_store();
        let (_current, source) = switchable(connection("home.local:8443", "credential"));
        let network = FakeNetwork::new(true);
        let queue = start(FigureService::with_fetcher_builder(
            source,
            &store,
            network.builder(),
        ));
        let second = told_for("assistant-2");

        queue.push(&text_of(&told_for("assistant-1"), 1));
        wait_for(|| network.requests().len() == 1);
        queue.push(&text_of(&second, 2));

        wait_for(|| store.assistant_figures() == second.assistants);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(network.requests().len(), 1);
    }

    /// The name leads to another address during a download, which then never
    /// ends: the new connection to the same name asks for the package again.
    #[test]
    fn a_download_is_made_again_on_a_new_connection() {
        let (_dir, store) = new_store();
        let home = connection("home.local:8443", "credential");
        let again = CurrentConnection {
            number: 2,
            ..home.clone()
        };
        let (current, source) = switchable(home);
        let network = FakeNetwork::new(true);
        let queue = start(FigureService::with_fetcher_builder(
            source,
            &store,
            network.builder(),
        ));

        queue.push(&text_of(&told_for("assistant-1"), 1));
        wait_for(|| network.requests().len() == 1);
        *lock(&current) = Some(again);
        queue.push(&text_of(&told_for("assistant-1"), 2));

        wait_for(|| block_on(store.stored(&package_hash(AXOLOTL))).is_some());
        assert_eq!(network.requests().len(), 2);
    }

    /// Finding 1: the app switches server while the first snapshot is
    /// downloading. Every request carries the address and credential of the
    /// snapshot that asked for it.
    #[test]
    fn after_a_switch_no_request_of_the_old_snapshot_reaches_the_new_server() {
        let (_dir, store) = new_store();
        let a = connection("a.local:8443", "credential-a");
        let b = connection("b.local:8443", "credential-b");
        let (current, source) = switchable(a.clone());
        let network = FakeNetwork::new(true);
        let queue = start(FigureService::with_fetcher_builder(
            source,
            &store,
            network.builder(),
        ));
        let hash = package_hash(AXOLOTL);

        queue.push(&text_of(&told_for("assistant-1"), 1));
        wait_for(|| network.requests().len() == 1);
        *lock(&current) = Some(b.clone());
        queue.push(&text_of(&told_for("assistant-1"), 2));

        wait_for(|| block_on(store.stored(&hash)).is_some());
        assert_eq!(
            network.requests(),
            vec![
                (a.identity.origin, a.credential, hash.clone()),
                (b.identity.origin, b.credential, hash),
            ]
        );
    }
}
