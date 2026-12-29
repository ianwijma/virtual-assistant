//! Figure files on a device: which package each assistant shows, and where its
//! zip comes from (shipped with the app, kept earlier, or fetched from the server).

pub mod port;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use heem_protocol::figure_files::{AssistantFigures, FIGURE_PACKAGE_MAX_BYTES, FigurePackageRef};
use heem_protocol::ids::AssistantId;
use sha2::{Digest, Sha256};

use crate::ports::PortError;

pub use port::{
    AssistantFigureStore, FetchError, FigurePackageFetch, FigurePackageStore, StoredFigurePackage,
};

/// The SHA-256 of a package's zip, as lower-case hex.
pub fn package_hash(package_bytes: &[u8]) -> String {
    Sha256::digest(package_bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// The figure zips that come with the app. The app gives them; the core embeds none.
#[derive(Clone, Debug, Default)]
pub struct ShippedFigures {
    package_bytes_by_hash: BTreeMap<String, Vec<u8>>,
}

impl ShippedFigures {
    /// The shipped figures from their zips.
    pub fn from_zips(zips: impl IntoIterator<Item = Vec<u8>>) -> Self {
        Self {
            package_bytes_by_hash: zips
                .into_iter()
                .map(|package_bytes| (package_hash(&package_bytes), package_bytes))
                .collect(),
        }
    }

    fn get(&self, package_hash: &str) -> Option<&Vec<u8>> {
        self.package_bytes_by_hash.get(package_hash)
    }
}

/// Where a package's zip came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageSource {
    /// It ships with the app.
    Shipped,
    /// The device kept it earlier.
    Stored,
    /// It was fetched from the server now.
    Fetched,
}

/// A package's zip and where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedFigurePackage {
    /// The zip.
    pub package_bytes: Vec<u8>,
    /// Where it came from.
    pub source: PackageSource,
}

/// The figure files of a device: the package each assistant shows, and how to get its zip.
pub struct FigureFiles<F, S> {
    fetch: F,
    store: S,
    shipped: ShippedFigures,
    figure_by_assistant: BTreeMap<AssistantId, Option<FigurePackageRef>>,
    /// Held while a package is checked, fetched and kept, so one hash is fetched once.
    fetch_lock: futures::lock::Mutex<()>,
}

impl<F: FigurePackageFetch, S: FigurePackageStore + AssistantFigureStore> FigureFiles<F, S> {
    /// A service that knows the figures last told, which the store kept.
    pub fn new(fetch: F, store: S, shipped: ShippedFigures) -> Self {
        let figure_by_assistant = store
            .assistant_figures()
            .into_iter()
            .map(|entry| (entry.assistant_id, entry.figure))
            .collect();
        Self {
            fetch,
            store,
            shipped,
            figure_by_assistant,
            fetch_lock: futures::lock::Mutex::new(()),
        }
    }

    /// Take what the server told: the figure of every assistant of the device.
    /// It replaces what was known, and is kept for the next start.
    pub fn apply(&mut self, told: AssistantFigures) {
        self.store.replace_assistant_figures(&told.assistants);
        self.figure_by_assistant = told
            .assistants
            .into_iter()
            .map(|entry| (entry.assistant_id, entry.figure))
            .collect();
    }

    /// The figure an assistant shows. `None` when it shows the sound wave or is unknown.
    pub fn figure_of(&self, assistant_id: &AssistantId) -> Option<&FigurePackageRef> {
        self.figure_by_assistant.get(assistant_id)?.as_ref()
    }

    /// The zip of an assistant's figure: shipped, else stored, else fetched, checked
    /// against its hash and kept.
    pub async fn package_for(
        &self,
        assistant_id: &AssistantId,
    ) -> Result<LoadedFigurePackage, PortError> {
        let figure = self
            .figure_of(assistant_id)
            .ok_or_else(|| PortError::not_found("the assistant has no figure package"))?;
        let wanted = &figure.package_hash;
        if let Some(package_bytes) = self.shipped.get(wanted) {
            return Ok(LoadedFigurePackage {
                package_bytes: package_bytes.clone(),
                source: PackageSource::Shipped,
            });
        }
        if let Some(loaded) = self.stored_copy(wanted).await {
            return Ok(loaded);
        }
        let _fetching = self.fetch_lock.lock().await;
        if let Some(loaded) = self.stored_copy(wanted).await {
            return Ok(loaded);
        }
        let package_bytes = self.fetch.fetch(wanted).await?;
        if package_bytes.len() > FIGURE_PACKAGE_MAX_BYTES {
            return Err(PortError::other(
                "the fetched figure package is over the 50 MB limit",
            ));
        }
        if package_hash(&package_bytes) != *wanted {
            return Err(PortError::other(
                "the fetched figure package does not match its hash",
            ));
        }
        self.store
            .keep(
                StoredFigurePackage {
                    package_hash: wanted.clone(),
                    figure_id: figure.figure_id.clone(),
                    figure_version: figure.figure_version.clone(),
                },
                package_bytes.clone(),
            )
            .await;
        Ok(LoadedFigurePackage {
            package_bytes,
            source: PackageSource::Fetched,
        })
    }

    /// The kept copy of a package, when it is there and still matches its hash.
    async fn stored_copy(&self, wanted: &str) -> Option<LoadedFigurePackage> {
        let package_bytes = self.store.stored(wanted).await?;
        if package_bytes.len() > FIGURE_PACKAGE_MAX_BYTES || package_hash(&package_bytes) != wanted
        {
            return None;
        }
        Some(LoadedFigurePackage {
            package_bytes,
            source: PackageSource::Stored,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use futures::executor::block_on;
    use heem_protocol::figure_files::AssistantFigure;

    use super::*;

    struct WrongBytes;

    #[async_trait::async_trait]
    impl FigurePackageFetch for WrongBytes {
        async fn fetch(&self, _package_hash: &str) -> Result<Vec<u8>, FetchError> {
            Ok(b"not the package".to_vec())
        }
    }

    struct TooBig;

    #[async_trait::async_trait]
    impl FigurePackageFetch for TooBig {
        async fn fetch(&self, _package_hash: &str) -> Result<Vec<u8>, FetchError> {
            Ok(vec![0; FIGURE_PACKAGE_MAX_BYTES + 1])
        }
    }

    #[derive(Default)]
    struct KeptNothing(Mutex<Vec<String>>);

    #[async_trait::async_trait]
    impl FigurePackageStore for KeptNothing {
        async fn stored(&self, _package_hash: &str) -> Option<Vec<u8>> {
            None
        }
        async fn keep(&self, record: StoredFigurePackage, _package_bytes: Vec<u8>) {
            self.0.lock().unwrap().push(record.package_hash);
        }
    }

    impl AssistantFigureStore for KeptNothing {
        fn assistant_figures(&self) -> Vec<AssistantFigure> {
            Vec::new()
        }
        fn replace_assistant_figures(&self, _assistants: &[AssistantFigure]) {}
    }

    /// A store that keeps everything, shared by clones, so a second service can reuse it.
    #[derive(Clone, Default)]
    struct MemoryStore {
        packages: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
        assistants: Arc<Mutex<Vec<AssistantFigure>>>,
    }

    #[async_trait::async_trait]
    impl FigurePackageStore for MemoryStore {
        async fn stored(&self, package_hash: &str) -> Option<Vec<u8>> {
            self.packages.lock().unwrap().get(package_hash).cloned()
        }
        async fn keep(&self, record: StoredFigurePackage, package_bytes: Vec<u8>) {
            self.packages
                .lock()
                .unwrap()
                .insert(record.package_hash, package_bytes);
        }
    }

    impl AssistantFigureStore for MemoryStore {
        fn assistant_figures(&self) -> Vec<AssistantFigure> {
            self.assistants.lock().unwrap().clone()
        }
        fn replace_assistant_figures(&self, assistants: &[AssistantFigure]) {
            *self.assistants.lock().unwrap() = assistants.to_vec();
        }
    }

    /// Serves the real bytes and counts the fetches.
    struct CountingFetch {
        package_bytes: Vec<u8>,
        fetches: Arc<AtomicUsize>,
    }

    #[async_trait::async_trait]
    impl FigurePackageFetch for CountingFetch {
        async fn fetch(&self, _package_hash: &str) -> Result<Vec<u8>, FetchError> {
            self.fetches.fetch_add(1, Ordering::SeqCst);
            // Yield once so a second caller can run while this one is fetching.
            let mut yielded = false;
            futures::future::poll_fn(|context| {
                if yielded {
                    std::task::Poll::Ready(())
                } else {
                    yielded = true;
                    context.waker().wake_by_ref();
                    std::task::Poll::Pending
                }
            })
            .await;
            Ok(self.package_bytes.clone())
        }
    }

    fn told_for(assistant_id: &AssistantId, package_bytes: &[u8]) -> AssistantFigures {
        AssistantFigures {
            assistants: vec![AssistantFigure {
                assistant_id: assistant_id.clone(),
                figure: Some(FigurePackageRef {
                    figure_id: "axolotl".to_string(),
                    figure_version: "1".to_string(),
                    package_hash: package_hash(package_bytes),
                    choices: BTreeMap::new(),
                }),
            }],
        }
    }

    #[test]
    fn a_stored_copy_with_the_wrong_bytes_is_fetched_again() {
        let assistant_id = AssistantId("a1".to_string());
        let package_bytes = b"the real package".to_vec();
        let store = MemoryStore::default();
        store
            .packages
            .lock()
            .unwrap()
            .insert(package_hash(&package_bytes), b"garbage".to_vec());
        let fetches = Arc::new(AtomicUsize::new(0));
        let mut files = FigureFiles::new(
            CountingFetch {
                package_bytes: package_bytes.clone(),
                fetches: fetches.clone(),
            },
            store.clone(),
            ShippedFigures::default(),
        );
        files.apply(told_for(&assistant_id, &package_bytes));
        let loaded = block_on(files.package_for(&assistant_id)).unwrap();
        assert_eq!(loaded.source, PackageSource::Fetched);
        assert_eq!(loaded.package_bytes, package_bytes);
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
        assert_eq!(
            block_on(store.stored(&package_hash(&package_bytes))),
            Some(package_bytes)
        );
    }

    #[test]
    fn two_requests_for_one_missing_package_fetch_it_once() {
        let assistant_id = AssistantId("a1".to_string());
        let package_bytes = b"the real package".to_vec();
        let fetches = Arc::new(AtomicUsize::new(0));
        let mut files = FigureFiles::new(
            CountingFetch {
                package_bytes: package_bytes.clone(),
                fetches: fetches.clone(),
            },
            MemoryStore::default(),
            ShippedFigures::default(),
        );
        files.apply(told_for(&assistant_id, &package_bytes));
        let (first, second) = block_on(async {
            futures::join!(
                files.package_for(&assistant_id),
                files.package_for(&assistant_id)
            )
        });
        let mut sources = [first.unwrap().source, second.unwrap().source];
        sources.sort_by_key(|source| *source as u8);
        assert_eq!(sources, [PackageSource::Stored, PackageSource::Fetched]);
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_told_figures_are_known_again_after_a_restart() {
        let assistant_id = AssistantId("a1".to_string());
        let package_bytes = b"the real package".to_vec();
        let store = MemoryStore::default();
        let fetches = Arc::new(AtomicUsize::new(0));
        let new_files = || {
            FigureFiles::new(
                CountingFetch {
                    package_bytes: package_bytes.clone(),
                    fetches: fetches.clone(),
                },
                store.clone(),
                ShippedFigures::default(),
            )
        };
        let mut first = new_files();
        first.apply(told_for(&assistant_id, &package_bytes));
        drop(first);
        let second = new_files();
        assert_eq!(
            second
                .figure_of(&assistant_id)
                .map(|f| f.figure_id.as_str()),
            Some("axolotl")
        );
    }

    #[test]
    fn a_fetched_package_with_the_wrong_hash_is_refused_and_not_kept() {
        let assistant_id = AssistantId("a1".to_string());
        let mut files = FigureFiles::new(
            WrongBytes,
            KeptNothing::default(),
            ShippedFigures::default(),
        );
        files.apply(AssistantFigures {
            assistants: vec![AssistantFigure {
                assistant_id: assistant_id.clone(),
                figure: Some(FigurePackageRef {
                    figure_id: "axolotl".to_string(),
                    figure_version: "1".to_string(),
                    package_hash: package_hash(b"the real package"),
                    choices: BTreeMap::new(),
                }),
            }],
        });
        assert!(block_on(files.package_for(&assistant_id)).is_err());
        assert!(files.store.0.lock().unwrap().is_empty());
    }

    #[test]
    fn a_fetched_package_over_the_size_limit_is_refused_and_not_kept() {
        let assistant_id = AssistantId("a1".to_string());
        let mut files = FigureFiles::new(TooBig, KeptNothing::default(), ShippedFigures::default());
        files.apply(AssistantFigures {
            assistants: vec![AssistantFigure {
                assistant_id: assistant_id.clone(),
                figure: Some(FigurePackageRef {
                    figure_id: "axolotl".to_string(),
                    figure_version: "1".to_string(),
                    package_hash: package_hash(b"the real package"),
                    choices: BTreeMap::new(),
                }),
            }],
        });
        assert!(block_on(files.package_for(&assistant_id)).is_err());
        assert!(files.store.0.lock().unwrap().is_empty());
    }
}
