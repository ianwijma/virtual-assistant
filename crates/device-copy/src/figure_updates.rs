//! Keeps the figures home tells (`figure_files.assistant_figures`), and fetches
//! each package that is missing. For a host that runs its work as tasks.
//!
//! Each message is the full list, so only the newest counts. One task works on
//! it. While a package is downloaded, that task also waits for a newer message,
//! and drops the download when one comes. So a download that stalls stops
//! nothing, nobody holds a lock across it, and two messages never write at once.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::future::{Either, select};
use futures::{FutureExt, StreamExt};
use heem_core::figures::port::{AssistantFigureStore, FetchError, FigurePackageFetch};
use heem_core::figures::{FigureFiles, PackageSource, ShippedFigures};
use heem_core::ports::storage::KeptSignIn;
use heem_core::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::figure_files::{AssistantFigures, FigurePackageRef};
use heem_protocol::ids::AssistantId;
use heem_protocol::{Envelope, Message};

use crate::Notice;
use crate::storage::DeviceStore;

/// What home told, and the sign-in it was told on.
struct ToldFigures {
    figures: AssistantFigures,
    sign_in: KeptSignIn,
}

/// Takes the figures from the messages of home. The work ends when it is
/// dropped.
pub struct FigureQueue {
    store: DeviceStore,
    told: UnboundedSender<ToldFigures>,
    /// Told while no sign-in is stored yet.
    waiting: Mutex<Option<AssistantFigures>>,
}

/// The queue, and the work on what it takes, which the host runs as a task.
/// `fetch_for` gives what fetches with one sign-in. `notice` is fired for each
/// assistant whose figure package reads differently from then on.
pub fn figure_updates<F, G>(
    store: &DeviceStore,
    notice: Arc<Notice<AssistantId>>,
    fetch_for: G,
) -> (FigureQueue, impl Future<Output = ()> + use<F, G>)
where
    F: FigurePackageFetch + SendOutsideWasm + SyncOutsideWasm,
    G: Fn(&KeptSignIn) -> F,
{
    let (told, newest) = unbounded();
    let queue = FigureQueue {
        store: store.clone(),
        told,
        waiting: Mutex::new(None),
    };
    let updates = FigureUpdates {
        readable: store.readable_figure_packages(),
        store: store.clone(),
        notice,
    };
    (queue, updates.run(newest, fetch_for))
}

impl FigureQueue {
    /// Look at a message from home. It does not block.
    pub fn on_server_text(&self, text: &str) {
        // Looked at first: most messages are none, and can be large.
        if !text.contains(AssistantFigures::TYPE) {
            return;
        }
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        if let Some(Ok(figures)) = envelope.decode::<AssistantFigures>() {
            self.take(figures);
        }
    }

    /// The sign-in is stored. A full browser may store it long after home told
    /// the figures, and home does not tell them again on that connection.
    pub fn on_sign_in_kept(&self) {
        let waiting = self.waiting().take();
        if let Some(figures) = waiting {
            self.take(figures);
        }
    }

    /// The connection ended: home tells the figures again on the next one.
    pub fn on_session_ended(&self) {
        *self.waiting() = None;
    }

    fn take(&self, figures: AssistantFigures) {
        match self.store.kept_now() {
            Ok(Some(sign_in)) => {
                *self.waiting() = None;
                let _ = self.told.unbounded_send(ToldFigures { figures, sign_in });
            }
            Ok(None) => *self.waiting() = Some(figures),
            // Such as a closed store: another person takes over.
            Err(error) => eprintln!("heem: figures not taken: {error}"),
        }
    }

    fn waiting(&self) -> MutexGuard<'_, Option<AssistantFigures>> {
        self.waiting.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Fetches with one sign-in, and gives nothing once that is not the kept one any
/// more: what it gives is stored right after.
struct ForSignIn<F> {
    fetch: F,
    store: DeviceStore,
    sign_in: KeptSignIn,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl<F> FigurePackageFetch for ForSignIn<F>
where
    F: FigurePackageFetch + SendOutsideWasm + SyncOutsideWasm,
{
    async fn fetch(&self, package_hash: &str) -> Result<Vec<u8>, FetchError> {
        let package_bytes = self.fetch.fetch(package_hash).await?;
        if !is_kept(&self.store, &self.sign_in) {
            return Err(PortError::other("the sign-in changed"));
        }
        Ok(package_bytes)
    }
}

/// Whether this is the kept sign-in now. Never in a closed store.
fn is_kept(store: &DeviceStore, sign_in: &KeptSignIn) -> bool {
    matches!(store.kept_now(), Ok(Some(now)) if now == *sign_in)
}

struct FigureUpdates {
    store: DeviceStore,
    notice: Arc<Notice<AssistantId>>,
    /// What the page was last told it can read. Kept, not read before each
    /// message: a download may be dropped after its package was stored and
    /// before the page was told.
    readable: BTreeMap<AssistantId, FigurePackageRef>,
}

impl FigureUpdates {
    async fn run<F>(
        mut self,
        mut newest: UnboundedReceiver<ToldFigures>,
        fetch_for: impl Fn(&KeptSignIn) -> F,
    ) where
        F: FigurePackageFetch + SendOutsideWasm + SyncOutsideWasm,
    {
        let mut next = newest.next().await;
        while let Some(mut told) = next {
            while let Some(Some(newer)) = newest.next().now_or_never() {
                told = newer;
            }
            let sign_in = told.sign_in.clone();
            if !is_kept(&self.store, &sign_in) {
                next = newest.next().await;
                continue;
            }
            let fetch = ForSignIn {
                fetch: fetch_for(&sign_in),
                store: self.store.clone(),
                sign_in: sign_in.clone(),
            };
            // No figure ships with an app (decision 1413).
            let mut files = FigureFiles::new(fetch, self.store.clone(), ShippedFigures::default());
            files.apply(told.figures);
            // A newer message does not cut this off: it waits for no download.
            self.clean_up(&sign_in).await;
            let fetching = std::pin::pin!(self.fetch_missing(&files, &sign_in));
            next = match select(newest.next(), fetching).await {
                Either::Left((newer, _)) => newer,
                Either::Right(((), waiting)) => waiting.await,
            };
        }
    }

    /// Remove the packages nobody uses, and tell the page what it reads now.
    async fn clean_up(&mut self, sign_in: &KeptSignIn) {
        // Nothing is downloaded or written now.
        let none = HashSet::new();
        self.store.remove_unused_figure_packages(&none).await;
        // What a browser did not store is undone by then.
        if let Err(error) = self.store.saved().await {
            eprintln!("heem: assistant figures: {error}");
        }
        self.tell_changes(sign_in, None);
    }

    async fn fetch_missing<F>(
        &mut self,
        files: &FigureFiles<ForSignIn<F>, DeviceStore>,
        sign_in: &KeptSignIn,
    ) where
        F: FigurePackageFetch + SendOutsideWasm + SyncOutsideWasm,
    {
        for assistant in self.store.assistant_figures() {
            let Some(figure) = assistant.figure else {
                continue;
            };
            let hash = figure.package_hash;
            match files.package_for(&assistant.assistant_id).await {
                Ok(package) if package.source == PackageSource::Fetched => {
                    self.tell_changes(sign_in, Some(&hash));
                }
                Ok(_) => {}
                Err(error) => eprintln!("heem: figure package {hash}: {error}"),
            }
        }
    }

    /// Fire the notice for each assistant whose package or choices are others
    /// than before, and for those whose package was fetched now: its file may
    /// have been gone.
    fn tell_changes(&mut self, sign_in: &KeptSignIn, fetched_hash: Option<&str>) {
        if !is_kept(&self.store, sign_in) {
            return;
        }
        let before = std::mem::replace(&mut self.readable, self.store.readable_figure_packages());
        let assistants: BTreeSet<_> = before.keys().chain(self.readable.keys()).collect();
        for assistant_id in assistants {
            let now = self.readable.get(assistant_id);
            let is_fetched =
                now.is_some_and(|figure| Some(figure.package_hash.as_str()) == fetched_hash);
            if is_fetched || before.get(assistant_id) != now {
                self.notice.fire(assistant_id.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use futures::channel::oneshot;
    use heem_core::figures::package_hash;
    use heem_core::figures::port::FigurePackageStore;
    use heem_core::ports::storage::SignInStore;
    use heem_protocol::MessageId;
    use heem_protocol::figure_files::AssistantFigure;
    use heem_protocol::ids::Credential;

    use super::*;

    const PACKAGE: &[u8] = b"a package";

    /// Asks the test for each package. A download the test does not answer hangs.
    struct AskedFetch(UnboundedSender<Asked>);

    struct Asked {
        package_hash: String,
        answer: oneshot::Sender<Vec<u8>>,
    }

    #[async_trait::async_trait]
    impl FigurePackageFetch for AskedFetch {
        async fn fetch(&self, package_hash: &str) -> Result<Vec<u8>, FetchError> {
            let (answer, answered) = oneshot::channel();
            let package_hash = package_hash.to_owned();
            let _ = self.0.unbounded_send(Asked {
                package_hash,
                answer,
            });
            answered
                .await
                .map_err(|_| PortError::other("the test hung up"))
        }
    }

    struct Setup {
        _folder: tempfile::TempDir,
        store: DeviceStore,
        queue: FigureQueue,
        asked: UnboundedReceiver<Asked>,
        /// The assistants the notice was fired for.
        changed: UnboundedReceiver<String>,
    }

    fn sign_in(credential: &str) -> KeptSignIn {
        KeptSignIn {
            address: "wss://home.local/connection".to_owned(),
            server_key_fingerprint: None,
            credential: Credential(credential.to_owned()),
        }
    }

    async fn keep_sign_in(store: &DeviceStore, credential: &str) {
        store.keep_person_with_sign_in(None);
        SignInStore::keep(store, sign_in(credential)).await.unwrap();
    }

    fn new_store() -> (tempfile::TempDir, DeviceStore) {
        let folder = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(folder.path().join("device.sqlite")).unwrap();
        (folder, store)
    }

    fn set_up() -> Setup {
        let (folder, store) = new_store();
        let (ask, asked) = unbounded();
        let (tell, changed) = unbounded();
        let notice = Arc::new(Notice::default());
        notice.set(move |assistant: AssistantId| {
            let _ = tell.unbounded_send(assistant.0);
        });
        let (queue, work) = figure_updates(&store, notice, move |_| AskedFetch(ask.clone()));
        tokio::spawn(work);
        Setup {
            _folder: folder,
            store,
            queue,
            asked,
            changed,
        }
    }

    fn figures_of(assistant: &str, package_bytes: &[u8]) -> AssistantFigures {
        AssistantFigures {
            assistants: vec![AssistantFigure {
                assistant_id: AssistantId(assistant.to_owned()),
                figure: Some(FigurePackageRef {
                    figure_id: "axolotl".to_owned(),
                    figure_version: "1".to_owned(),
                    package_hash: package_hash(package_bytes),
                    choices: BTreeMap::new(),
                }),
            }],
        }
    }

    fn told(assistant: &str, package_bytes: &[u8]) -> String {
        let figures = figures_of(assistant, package_bytes);
        let envelope = Envelope::new(MessageId(1), &figures).unwrap();
        envelope.to_json().unwrap()
    }

    async fn next<T>(queue: &mut UnboundedReceiver<T>) -> T {
        let next = tokio::time::timeout(Duration::from_secs(5), queue.next());
        next.await.expect("nothing came").expect("the work ended")
    }

    #[tokio::test]
    async fn a_newer_message_wins_over_a_running_download() {
        let mut setup = set_up();
        keep_sign_in(&setup.store, "one").await;
        setup.queue.on_server_text(&told("first", b"it stalls"));
        let stalled = next(&mut setup.asked).await;

        setup.queue.on_server_text(&told("second", PACKAGE));
        let asked = next(&mut setup.asked).await;
        assert_eq!(asked.package_hash, package_hash(PACKAGE));
        assert!(stalled.answer.is_canceled(), "the first download goes on");
        asked.answer.send(PACKAGE.to_vec()).unwrap();

        assert_eq!(next(&mut setup.changed).await, "second");
        let kept = setup.store.stored(&package_hash(PACKAGE)).await;
        assert_eq!(kept.as_deref(), Some(PACKAGE));
    }

    /// Gives the package, but the sign-in ends meanwhile.
    struct SignInEnds {
        store: DeviceStore,
        by_closing: bool,
    }

    #[async_trait::async_trait]
    impl FigurePackageFetch for SignInEnds {
        async fn fetch(&self, _package_hash: &str) -> Result<Vec<u8>, FetchError> {
            if self.by_closing {
                self.store.close();
            } else {
                keep_sign_in(&self.store, "two").await;
            }
            Ok(PACKAGE.to_vec())
        }
    }

    #[tokio::test]
    async fn a_download_is_not_stored_once_its_sign_in_is_over() {
        for by_closing in [false, true] {
            let (folder, store) = new_store();
            keep_sign_in(&store, "one").await;
            let fetch = ForSignIn {
                fetch: SignInEnds {
                    store: store.clone(),
                    by_closing,
                },
                store: store.clone(),
                sign_in: sign_in("one"),
            };
            let mut files = FigureFiles::new(fetch, store.clone(), ShippedFigures::default());
            files.apply(figures_of("first", PACKAGE));

            let loaded = files.package_for(&AssistantId("first".to_owned())).await;
            assert!(loaded.is_err(), "by closing: {by_closing}");
            let kept = std::fs::read_dir(folder.path().join("figures"));
            assert_eq!(kept.map_or(0, Iterator::count), 0);
        }
    }

    #[tokio::test]
    async fn figures_told_before_the_sign_in_is_stored_are_taken_after_it() {
        let mut setup = set_up();
        setup.queue.on_server_text(&told("first", PACKAGE));
        assert!(setup.asked.next().now_or_never().is_none());

        keep_sign_in(&setup.store, "one").await;
        setup.queue.on_sign_in_kept();
        let asked = next(&mut setup.asked).await;
        asked.answer.send(PACKAGE.to_vec()).unwrap();
        assert_eq!(next(&mut setup.changed).await, "first");
    }
}
