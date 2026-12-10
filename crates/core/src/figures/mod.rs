//! Figure files on a device: which package each assistant shows, and where its
//! zip comes from (shipped with the app, kept earlier, or fetched from the server).

pub mod port;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use heem_protocol::figure_files::{AssistantFigures, FIGURE_PACKAGE_MAX_BYTES, FigurePackageRef};
use heem_protocol::ids::AssistantId;
use sha2::{Digest, Sha256};

use crate::ports::PortError;

pub use port::{FetchError, FigurePackageFetch, FigurePackageStore, StoredFigurePackage};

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
}

impl<F: FigurePackageFetch, S: FigurePackageStore> FigureFiles<F, S> {
    /// A service with nothing told yet.
    pub fn new(fetch: F, store: S, shipped: ShippedFigures) -> Self {
        Self {
            fetch,
            store,
            shipped,
            figure_by_assistant: BTreeMap::new(),
        }
    }

    /// Take what the server told: the latest figure of each assistant.
    pub fn apply(&mut self, told: AssistantFigures) {
        for entry in told.assistants {
            self.figure_by_assistant
                .insert(entry.assistant_id, entry.figure);
        }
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
        if let Some(package_bytes) = self.store.stored(wanted) {
            return Ok(LoadedFigurePackage {
                package_bytes,
                source: PackageSource::Stored,
            });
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
        self.store.keep(
            StoredFigurePackage {
                package_hash: wanted.clone(),
                figure_id: figure.figure_id.clone(),
                figure_version: figure.figure_version.clone(),
            },
            package_bytes.clone(),
        );
        Ok(LoadedFigurePackage {
            package_bytes,
            source: PackageSource::Fetched,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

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

    impl FigurePackageStore for KeptNothing {
        fn stored(&self, _package_hash: &str) -> Option<Vec<u8>> {
            None
        }
        fn keep(&self, record: StoredFigurePackage, _package_bytes: Vec<u8>) {
            self.0.lock().unwrap().push(record.package_hash);
        }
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
