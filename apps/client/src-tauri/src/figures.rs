//! The figure files service of the app: it takes the figures the server tells
//! (`figure_files.assistant_figures`), and fetches each package it does not
//! have over HTTPS, pinned to the server's key, with the device credential.
//!
//! The messages go through one queue, to one worker thread that owns the
//! figure files. So snapshots are applied in the order the server sent them,
//! and nothing waits on a lock while a package downloads. The worker runs on a
//! thread of its own so the disk and database work of the store does not
//! block the async runtime; only the download runs on that runtime.

use std::sync::{Arc, Mutex as StdMutex, MutexGuard};
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc;
use heem_bridge::native_network::pinned_client_config;
use heem_core::figures::port::{FetchError, FigurePackageFetch};
use heem_core::figures::{FigureFiles, ShippedFigures};
use heem_core::ports::PortError;
use heem_core::ports::storage::KeptSignIn;
use heem_protocol::figure_files::{
    AssistantFigures, FIGURE_PACKAGE_MAX_BYTES, figure_package_path,
};
use heem_protocol::{Envelope, Message};

use crate::storage::DeviceStore;
use crate::stored_server::StoredServer;

/// The figure zips that ship with the app. None: the app ships no figures
/// (decision 1351). The one place to fill in if that changes.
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
        identity: ConnectionIdentity {
            origin,
            pinned_key,
            credential_id: credential_id_of(&signed_in.credential.0),
        },
        credential: signed_in.credential.0,
    })
}

/// The source of the connection of the app: the server it chose, and the device
/// store it is signed in in.
pub fn connection_source(
    chosen: Arc<StdMutex<StoredServer>>,
    store: Arc<DeviceStore>,
) -> ConnectionSource {
    Arc::new(move || {
        let signed_in = store.kept_now().ok().flatten();
        current_connection(&lock(&chosen), signed_in)
    })
}

fn lock<T>(state: &StdMutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// A fetch that is bound to one connection before it fetches.
#[async_trait::async_trait]
pub trait ServerBoundFetch: FigurePackageFetch + Send + Sync {
    /// Bind the next fetches to this connection. An error when it is not the
    /// connection the app is on and signed in to now.
    async fn bind(&self, expected: &ConnectionIdentity) -> Result<(), PortError>;
}

/// Fetches a package from the server the app joined: `GET /figures/{hash}.zip`
/// over TLS that trusts only the pinned key, with the kept credential. A fetch
/// goes to the connection it was bound to, and only while the app is still on
/// that connection with that credential.
pub struct HttpsFigureFetch {
    source: ConnectionSource,
    bound: StdMutex<Option<CurrentConnection>>,
}

impl HttpsFigureFetch {
    pub fn new(source: ConnectionSource) -> Self {
        Self {
            source,
            bound: StdMutex::new(None),
        }
    }
}

#[async_trait::async_trait]
impl ServerBoundFetch for HttpsFigureFetch {
    async fn bind(&self, expected: &ConnectionIdentity) -> Result<(), PortError> {
        let current = (self.source)()
            .filter(|current| &current.identity == expected)
            .ok_or_else(|| PortError::unavailable("the connection changed"))?;
        *lock(&self.bound) = Some(current);
        Ok(())
    }
}

#[async_trait::async_trait]
impl FigurePackageFetch for HttpsFigureFetch {
    async fn fetch(&self, package_hash: &str) -> Result<Vec<u8>, FetchError> {
        let bound = lock(&self.bound).clone();
        let bound =
            bound.ok_or_else(|| PortError::unavailable("no server is bound for the fetch"))?;
        // Before each fetch: still the same server, key and credential?
        if (self.source)().as_ref() != Some(&bound) {
            return Err(PortError::unavailable(
                "the server or its credential changed",
            ));
        }
        let client = reqwest::Client::builder()
            .use_preconfigured_tls(pinned_client_config(Some(bound.identity.pinned_key))?)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|e| PortError::other(e.to_string()))?;
        let url = format!(
            "https://{}{}",
            bound.identity.origin,
            figure_package_path(package_hash)
        );
        // The download runs on the app's async runtime; this worker thread has none.
        tauri::async_runtime::spawn(download(client, url, bound.credential))
            .await
            .map_err(|e| PortError::other(e.to_string()))?
    }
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

/// Lets the figure files and the service share one fetch.
struct SharedFetch<F>(Arc<F>);

#[async_trait::async_trait]
impl<F: FigurePackageFetch + Send + Sync> FigurePackageFetch for SharedFetch<F> {
    async fn fetch(&self, package_hash: &str) -> Result<Vec<u8>, FetchError> {
        self.0.fetch(package_hash).await
    }
}

/// A message of the server, with the server the app was connected to when it came.
type QueuedMessage = (String, ConnectionIdentity);

/// The figure files of the app. One worker owns it, so it needs no lock.
pub struct FigureService<F> {
    fetch: Arc<F>,
    files: FigureFiles<SharedFetch<F>, DeviceStore>,
}

/// Whether a server message may be the figures: a cheap check before decoding.
pub fn may_be_assistant_figures(text: &str) -> bool {
    text.contains(AssistantFigures::TYPE)
}

impl<F: ServerBoundFetch> FigureService<F> {
    pub fn new(fetch: F, store: &DeviceStore) -> Self {
        let fetch = Arc::new(fetch);
        let files = FigureFiles::new(SharedFetch(fetch.clone()), store.clone(), shipped_figures());
        Self { fetch, files }
    }

    /// Act on a message from the server, which came while the app was connected
    /// to `chosen`. For the assistants' figures: keep them, then fetch and keep
    /// the package of each assistant that has one. Any other message is ignored.
    /// A message from a server the app has left is dropped.
    pub async fn on_server_message(&mut self, text: &str, identity: &ConnectionIdentity) {
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        let Some(Ok(told)) = envelope.decode::<AssistantFigures>() else {
            return;
        };
        if let Err(error) = self.fetch.bind(identity).await {
            eprintln!("heem: figures from {} dropped: {error}", identity.origin);
            return;
        }
        let with_figure: Vec<_> = told
            .assistants
            .iter()
            .filter(|entry| entry.figure.is_some())
            .map(|entry| entry.assistant_id.clone())
            .collect();
        self.files.apply(told);
        for assistant_id in with_figure {
            if let Err(error) = self.files.package_for(&assistant_id).await {
                eprintln!("heem: figure package for {}: {error}", assistant_id.0);
            }
        }
    }

    /// Take the queued messages one by one, in order, until the queue closes.
    async fn run(mut self, mut queue: mpsc::UnboundedReceiver<QueuedMessage>) {
        while let Some((text, chosen)) = queue.next().await {
            self.on_server_message(&text, &chosen).await;
        }
    }
}

/// Where the observer of the server's messages puts them.
pub struct FigureQueue {
    sender: mpsc::UnboundedSender<QueuedMessage>,
    source: ConnectionSource,
}

impl FigureQueue {
    /// Queue a message from the server when it may be the figures. It does not
    /// block. It is dropped when the app has no pinned server.
    pub fn push(&self, text: &str) {
        if !may_be_assistant_figures(text) {
            return;
        }
        let Some(current) = (self.source)() else {
            eprintln!("heem: figures dropped: the app is not signed in to a pinned server");
            return;
        };
        let _ = self
            .sender
            .unbounded_send((text.to_owned(), current.identity));
    }
}

/// Start the one worker of the service, and give the queue that feeds it. The
/// worker ends when the queue is dropped.
pub fn start<F: ServerBoundFetch + 'static>(
    service: FigureService<F>,
    source: ConnectionSource,
) -> FigureQueue {
    let (sender, receiver) = mpsc::unbounded();
    let worker = std::thread::Builder::new()
        .name("figure-files".to_owned())
        .spawn(move || futures::executor::block_on(service.run(receiver)));
    if let Err(error) = worker {
        eprintln!("heem: the figure files worker did not start: {error}");
    }
    FigureQueue { sender, source }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use futures::executor::block_on;
    use heem_core::figures::package_hash;
    use heem_core::figures::port::{AssistantFigureStore, FigurePackageStore};
    use heem_core::ports::storage::SignInStore;
    use heem_protocol::MessageId;
    use heem_protocol::figure_files::{AssistantFigure, FigurePackageRef};
    use heem_protocol::ids::AssistantId;

    use super::*;

    const AXOLOTL: &[u8] = include_bytes!("../../../../figures/axolotl/package/axolotl.zip");

    struct FakeFetch(Arc<AtomicUsize>);

    #[async_trait::async_trait]
    impl FigurePackageFetch for FakeFetch {
        async fn fetch(&self, _package_hash: &str) -> Result<Vec<u8>, FetchError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(AXOLOTL.to_vec())
        }
    }

    #[async_trait::async_trait]
    impl ServerBoundFetch for FakeFetch {
        async fn bind(&self, _expected: &ConnectionIdentity) -> Result<(), PortError> {
            Ok(())
        }
    }

    fn chosen() -> ConnectionIdentity {
        ConnectionIdentity {
            origin: "home.local:8443".to_owned(),
            pinned_key: "pin".to_owned(),
            credential_id: 1,
        }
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

    /// Wait until the worker has done what the test waits for.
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
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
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
        let source = connection_source(chosen_server, Arc::new(store.clone()));
        let fetches = Arc::new(AtomicUsize::new(0));
        let queue = start(
            FigureService::new(FakeFetch(fetches.clone()), &store),
            source.clone(),
        );
        let told = told_for("assistant-1");

        let current = source().expect("the stored sign-in is the current connection");
        assert!(block_on(HttpsFigureFetch::new(source).bind(&current.identity)).is_ok());
        queue.push(&text_of(&told, 1));

        wait_for(|| fetches.load(Ordering::SeqCst) == 1);
        assert_eq!(store.assistant_figures(), told.assistants);
        assert!(store.stored(&package_hash(AXOLOTL)).is_some());
    }

    fn told_for(assistant: &str) -> AssistantFigures {
        AssistantFigures {
            assistants: vec![AssistantFigure {
                assistant_id: AssistantId(assistant.to_string()),
                figure: Some(FigurePackageRef {
                    figure_id: "axolotl".to_string(),
                    figure_version: "1".to_string(),
                    package_hash: package_hash(AXOLOTL),
                    choices: BTreeMap::new(),
                }),
            }],
        }
    }

    fn text_of(told: &AssistantFigures, id: u32) -> String {
        Envelope::new(MessageId(id), told)
            .unwrap()
            .to_json()
            .unwrap()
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
    fn told_the_figures_the_service_keeps_them_and_fetches_the_package_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let fetches = Arc::new(AtomicUsize::new(0));
        let mut service = FigureService::new(FakeFetch(fetches.clone()), &store);
        let told = told_for("assistant-1");
        let text = text_of(&told, 1);

        assert!(may_be_assistant_figures(&text));
        block_on(service.on_server_message(&text, &chosen()));

        assert_eq!(store.assistant_figures(), told.assistants);
        assert_eq!(
            store.stored(&package_hash(AXOLOTL)).as_deref(),
            Some(AXOLOTL)
        );
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn queued_snapshots_are_applied_in_the_order_they_came() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let service = FigureService::new(FakeFetch(Arc::new(AtomicUsize::new(0))), &store);
        let (sender, receiver) = mpsc::unbounded();
        let second = told_for("assistant-2");
        sender
            .unbounded_send((text_of(&told_for("assistant-1"), 1), chosen()))
            .unwrap();
        sender
            .unbounded_send((text_of(&second, 2), chosen()))
            .unwrap();
        drop(sender);

        block_on(service.run(receiver));

        assert_eq!(store.assistant_figures(), second.assistants);
    }
}
