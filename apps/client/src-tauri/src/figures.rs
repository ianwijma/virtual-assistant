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
use heem_core::ports::storage::SignInStore;
use heem_protocol::figure_files::{
    AssistantFigures, FIGURE_PACKAGE_MAX_BYTES, figure_package_path,
};
use heem_protocol::{Envelope, Message};

use crate::storage::DeviceStore;

/// The figure zips that ship with the app. None: the app ships no figures
/// (decision 1351). The one place to fill in if that changes.
fn shipped_figures() -> ShippedFigures {
    ShippedFigures::default()
}

/// How long the app waits to connect to the server for a package.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long one package request may take in all.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// The server the app is connected to: its address and the key it is pinned to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChosenServer {
    pub address: String,
    pub pin: String,
}

/// Reads the server the app is connected to now. `None` when there is none, or
/// it has no pinned key yet: a figure is never fetched from an unpinned server.
pub type ChosenServerSource = Arc<dyn Fn() -> Option<ChosenServer> + Send + Sync>;

/// A server and the credential granted by it, read together.
#[derive(Clone, PartialEq, Eq)]
struct FigureServer {
    address: String,
    pinned_key: String,
    credential: String,
}

fn lock<T>(state: &StdMutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// A fetch that is bound to one server before it fetches.
#[async_trait::async_trait]
pub trait ServerBoundFetch: FigurePackageFetch + Send + Sync {
    /// Bind the next fetches to this server. An error when it is not the server
    /// the app is connected to and signed in to now.
    async fn bind(&self, chosen: &ChosenServer) -> Result<(), PortError>;
}

/// Fetches a package from the server the app joined: `GET /figures/{hash}.zip`
/// over TLS that trusts only the pinned key, with the kept credential. A fetch
/// goes to the server it was bound to, and only while the app is still
/// connected to that server with that credential.
pub struct HttpsFigureFetch {
    store: Arc<DeviceStore>,
    chosen: ChosenServerSource,
    bound: StdMutex<Option<(ChosenServer, FigureServer)>>,
}

impl HttpsFigureFetch {
    pub fn new(store: Arc<DeviceStore>, chosen: ChosenServerSource) -> Self {
        Self {
            store,
            chosen,
            bound: StdMutex::new(None),
        }
    }

    /// The address, key and credential of the connection now, read together.
    /// An error unless the app is connected to `expected` and signed in to it.
    async fn read_server(&self, expected: &ChosenServer) -> Result<FigureServer, PortError> {
        if (self.chosen)().as_ref() != Some(expected) {
            return Err(PortError::unavailable("the server changed"));
        }
        let signed_in = self
            .store
            .kept()
            .await?
            .ok_or_else(|| PortError::unavailable("the device is not signed in"))?;
        if signed_in.address != expected.address
            || signed_in.server_key_fingerprint.as_deref() != Some(expected.pin.as_str())
        {
            return Err(PortError::unavailable(
                "the credential is not for this server",
            ));
        }
        Ok(FigureServer {
            address: signed_in.address,
            pinned_key: expected.pin.clone(),
            credential: signed_in.credential.0,
        })
    }
}

#[async_trait::async_trait]
impl ServerBoundFetch for HttpsFigureFetch {
    async fn bind(&self, chosen: &ChosenServer) -> Result<(), PortError> {
        let server = self.read_server(chosen).await?;
        *lock(&self.bound) = Some((chosen.clone(), server));
        Ok(())
    }
}

#[async_trait::async_trait]
impl FigurePackageFetch for HttpsFigureFetch {
    async fn fetch(&self, package_hash: &str) -> Result<Vec<u8>, FetchError> {
        let bound = lock(&self.bound).clone();
        let (chosen, server) =
            bound.ok_or_else(|| PortError::unavailable("no server is bound for the fetch"))?;
        // Before each fetch: still the same server, key and credential?
        if self.read_server(&chosen).await? != server {
            return Err(PortError::unavailable(
                "the server or its credential changed",
            ));
        }
        let client = reqwest::Client::builder()
            .use_preconfigured_tls(pinned_client_config(Some(server.pinned_key))?)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|e| PortError::other(e.to_string()))?;
        let url = format!(
            "https://{}{}",
            server.address.trim().trim_end_matches('/'),
            figure_package_path(package_hash)
        );
        // The download runs on the app's async runtime; this worker thread has none.
        tauri::async_runtime::spawn(download(client, url, server.credential))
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
type QueuedMessage = (String, ChosenServer);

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
    pub async fn on_server_message(&mut self, text: &str, chosen: &ChosenServer) {
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        let Some(Ok(told)) = envelope.decode::<AssistantFigures>() else {
            return;
        };
        if let Err(error) = self.fetch.bind(chosen).await {
            eprintln!("heem: figures from {} dropped: {error}", chosen.address);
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
    chosen: ChosenServerSource,
}

impl FigureQueue {
    /// Queue a message from the server when it may be the figures. It does not
    /// block. It is dropped when the app has no pinned server.
    pub fn push(&self, text: &str) {
        if !may_be_assistant_figures(text) {
            return;
        }
        let Some(chosen) = (self.chosen)() else {
            eprintln!("heem: figures dropped: the server is not pinned");
            return;
        };
        let _ = self.sender.unbounded_send((text.to_owned(), chosen));
    }
}

/// Start the one worker of the service, and give the queue that feeds it. The
/// worker ends when the queue is dropped.
pub fn start<F: ServerBoundFetch + 'static>(
    service: FigureService<F>,
    chosen: ChosenServerSource,
) -> FigureQueue {
    let (sender, receiver) = mpsc::unbounded();
    let worker = std::thread::Builder::new()
        .name("figure-files".to_owned())
        .spawn(move || futures::executor::block_on(service.run(receiver)));
    if let Err(error) = worker {
        eprintln!("heem: the figure files worker did not start: {error}");
    }
    FigureQueue { sender, chosen }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use futures::executor::block_on;
    use heem_core::figures::package_hash;
    use heem_core::figures::port::{AssistantFigureStore, FigurePackageStore};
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
        async fn bind(&self, _chosen: &ChosenServer) -> Result<(), PortError> {
            Ok(())
        }
    }

    fn chosen() -> ChosenServer {
        ChosenServer {
            address: "home.local:8443".to_owned(),
            pin: "pin".to_owned(),
        }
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
