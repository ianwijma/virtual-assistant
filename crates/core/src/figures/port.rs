//! The ports of figure files: fetching a package from the server and keeping it.

use heem_protocol::figure_files::AssistantFigure;

use crate::ports::PortError;

/// A fetch that failed.
pub type FetchError = PortError;

/// Fetches a figure package's zip from the server, by hash. The app fills this
/// in over HTTPS with the device credential.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait FigurePackageFetch {
    /// The zip with this hash.
    async fn fetch(&self, package_hash: &str) -> Result<Vec<u8>, FetchError>;
}

/// What the device keeps to know about a stored package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredFigurePackage {
    /// The SHA-256 of the zip, as lower-case hex.
    pub package_hash: String,
    /// The figure, for example `axolotl`.
    pub figure_id: String,
    /// The version of the figure.
    pub figure_version: String,
}

/// The figure of each assistant, kept so it survives a restart.
pub trait AssistantFigureStore {
    /// The figure of each assistant, as last told.
    fn assistant_figures(&self) -> Vec<AssistantFigure>;
    /// Replace them all with what the server last told.
    fn replace_assistant_figures(&self, assistants: &[AssistantFigure]);
}

/// The device's own copies of figure packages.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait FigurePackageStore {
    /// The zip kept under this hash.
    async fn stored(&self, package_hash: &str) -> Option<Vec<u8>>;
    /// Keep a zip.
    async fn keep(&self, record: StoredFigurePackage, package_bytes: Vec<u8>);
}
