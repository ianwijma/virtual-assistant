//! The figure files service of the app: it takes the figures the server tells
//! (`figure_files.assistant_figures`), and fetches each package it does not
//! have over HTTPS, pinned to the server's key, with the device credential.

use std::path::PathBuf;
use std::sync::Arc;

use futures::lock::Mutex;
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
use crate::stored_server;

/// The figure zips that ship with the app. None for now: how the app ships
/// them waits for the owner's answer. The one place to fill in later.
fn shipped_figures() -> ShippedFigures {
    ShippedFigures::default()
}

/// Fetches a package from the server the app joined: `GET /figures/{hash}.zip`
/// over TLS that trusts only the pinned key, with the kept credential. The
/// server and the credential are read at fetch time.
pub struct HttpsFigureFetch {
    data_dir: PathBuf,
    store: Arc<DeviceStore>,
}

impl HttpsFigureFetch {
    pub fn new(data_dir: PathBuf, store: Arc<DeviceStore>) -> Self {
        Self { data_dir, store }
    }
}

#[async_trait::async_trait]
impl FigurePackageFetch for HttpsFigureFetch {
    async fn fetch(&self, package_hash: &str) -> Result<Vec<u8>, FetchError> {
        let server = stored_server::read(&stored_server::path(&self.data_dir))
            .ok_or_else(|| PortError::unavailable("no server is known yet"))?;
        let signed_in = self
            .store
            .kept()
            .await?
            .ok_or_else(|| PortError::unavailable("the device is not signed in"))?;
        let client = reqwest::Client::builder()
            .use_preconfigured_tls(pinned_client_config(server.pin)?)
            .build()
            .map_err(|e| PortError::other(e.to_string()))?;
        let url = format!(
            "https://{}{}",
            server.address.trim().trim_end_matches('/'),
            figure_package_path(package_hash)
        );
        let mut response = client
            .get(url)
            .bearer_auth(&signed_in.credential.0)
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

/// The figure files of the app, behind one lock.
pub struct FigureService<F> {
    files: Mutex<FigureFiles<F, DeviceStore>>,
}

/// The service as the app runs it.
pub type AppFigureService = FigureService<HttpsFigureFetch>;

/// Whether a server message may be the figures: a cheap check before decoding.
pub fn may_be_assistant_figures(text: &str) -> bool {
    text.contains(AssistantFigures::TYPE)
}

impl<F: FigurePackageFetch + Send + Sync> FigureService<F> {
    pub fn new(fetch: F, store: &DeviceStore) -> Self {
        Self {
            files: Mutex::new(FigureFiles::new(fetch, store.clone(), shipped_figures())),
        }
    }

    /// Act on a message from the server. For the assistants' figures: keep
    /// them, then fetch and keep the package of each assistant that has one.
    /// Any other message is ignored.
    pub async fn on_server_message(&self, text: &str) {
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        let Some(Ok(told)) = envelope.decode::<AssistantFigures>() else {
            return;
        };
        let with_figure: Vec<_> = told
            .assistants
            .iter()
            .filter(|entry| entry.figure.is_some())
            .map(|entry| entry.assistant_id.clone())
            .collect();
        let mut files = self.files.lock().await;
        files.apply(told);
        for assistant_id in with_figure {
            if let Err(error) = files.package_for(&assistant_id).await {
                eprintln!("heem: figure package for {}: {error}", assistant_id.0);
            }
        }
    }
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
        let service = FigureService::new(FakeFetch(fetches.clone()), &store);
        let wanted = package_hash(AXOLOTL);
        let assistant_id = AssistantId("assistant-1".to_string());
        let told = AssistantFigures {
            assistants: vec![AssistantFigure {
                assistant_id: assistant_id.clone(),
                figure: Some(FigurePackageRef {
                    figure_id: "axolotl".to_string(),
                    figure_version: "1".to_string(),
                    package_hash: wanted.clone(),
                    choices: BTreeMap::new(),
                }),
            }],
        };
        let text = Envelope::new(MessageId(1), &told)
            .unwrap()
            .to_json()
            .unwrap();

        assert!(may_be_assistant_figures(&text));
        block_on(service.on_server_message(&text));

        assert_eq!(store.assistant_figures(), told.assistants);
        assert_eq!(store.stored(&wanted).as_deref(), Some(AXOLOTL));
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
    }
}
