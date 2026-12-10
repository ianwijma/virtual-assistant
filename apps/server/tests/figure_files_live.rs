//! Figure files over a real connection: a device is told its assistants' figures,
//! fetches a package by hash once and then uses its stored copy, and uses a shipped
//! figure without any fetch.

mod common;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use common::client::TestClient;
use common::{SmtpSink, https_request, start_server};
use heem_core::figures::port::{FetchError, FigurePackageFetch};
use heem_core::figures::{
    AssistantFigureStore, FigureFiles, FigurePackageStore, PackageSource, ShippedFigures,
    StoredFigurePackage, package_hash,
};
use heem_core::ports::PortError;
use heem_protocol::figure_files::{
    AssistantFigure as ToldAssistantFigure, AssistantFigures, figure_package_path,
};
use heem_protocol::session::{Capabilities, CharacterView};
use heem_server::RunningServer;
use heem_server::assistants::{AssistantFigure, NewAssistant};

/// Fetches over the server's HTTPS port with the device credential, and counts.
struct HttpsFetch<'a> {
    server: &'a RunningServer,
    ca_pem: String,
    bearer: String,
    fetches: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl FigurePackageFetch for HttpsFetch<'_> {
    async fn fetch(&self, package_hash: &str) -> Result<Vec<u8>, FetchError> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        let answer = https_request(
            self.server,
            &self.ca_pem,
            "GET",
            &figure_package_path(package_hash),
            &[("Authorization", &self.bearer)],
            &[],
        )
        .await;
        if answer.status == 200 {
            Ok(answer.body_bytes)
        } else {
            Err(PortError::unavailable(format!("status {}", answer.status)))
        }
    }
}

#[derive(Default)]
struct MemoryStore {
    packages: Mutex<BTreeMap<String, Vec<u8>>>,
    assistants: Mutex<Vec<ToldAssistantFigure>>,
}

impl FigurePackageStore for MemoryStore {
    fn stored(&self, package_hash: &str) -> Option<Vec<u8>> {
        self.packages.lock().unwrap().get(package_hash).cloned()
    }
    fn keep(&self, record: StoredFigurePackage, package_bytes: Vec<u8>) {
        self.packages
            .lock()
            .unwrap()
            .insert(record.package_hash, package_bytes);
    }
}

impl AssistantFigureStore for MemoryStore {
    fn assistant_figures(&self) -> Vec<ToldAssistantFigure> {
        self.assistants.lock().unwrap().clone()
    }
    fn replace_assistant_figures(&self, assistants: &[ToldAssistantFigure]) {
        *self.assistants.lock().unwrap() = assistants.to_vec();
    }
}

#[tokio::test]
async fn a_device_is_told_its_figures_fetches_once_and_uses_a_shipped_figure_without_a_fetch() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted = admin.sign_in_personal(&sink, "admin@example.org").await;

    let colour = |choice: &str| BTreeMap::from([("colour".to_string(), choice.to_string())]);
    let with_figure = |name: &str, figure_id: &str, choice: &str| NewAssistant {
        figure: Some(AssistantFigure {
            figure_id: figure_id.to_string(),
            choices: colour(choice),
        }),
        ..NewAssistant::default_household(name, "scripted", "test-model")
    };
    let axolotl = server
        .state
        .assistants
        .create(with_figure("Axel", "axolotl", "pink"))
        .unwrap();
    let bee = server
        .state
        .assistants
        .create(with_figure("Bea", "bee", "gold"))
        .unwrap();

    let mut device = TestClient::connect(&server).await;
    device
        .hello_with(
            Some(&granted.credential),
            Capabilities {
                character: Some(CharacterView::Live),
                ..Capabilities::default()
            },
        )
        .await;
    let (told, _) = device.expect::<AssistantFigures>().await;

    let axolotl_zip = include_bytes!("../../../figures/axolotl/package/axolotl.zip");
    let bee_zip = include_bytes!("../../../figures/bee/package/bee.zip");
    let told_axolotl = told
        .assistants
        .iter()
        .find(|entry| entry.assistant_id == axolotl.id)
        .and_then(|entry| entry.figure.clone())
        .expect("the axolotl assistant is told its figure");
    let told_bee = told
        .assistants
        .iter()
        .find(|entry| entry.assistant_id == bee.id)
        .and_then(|entry| entry.figure.clone())
        .expect("the bee assistant is told its figure");
    assert_eq!(told_axolotl.package_hash, package_hash(axolotl_zip));
    assert_eq!(told_axolotl.choices, colour("pink"));
    assert_eq!(told_bee.package_hash, package_hash(bee_zip));

    let fetch_count = Arc::new(AtomicUsize::new(0));
    let fetch = HttpsFetch {
        server: &server,
        ca_pem: server.ca_certificate_pem.clone(),
        bearer: format!("Bearer {}", granted.credential.0),
        fetches: fetch_count.clone(),
    };
    let mut files = FigureFiles::new(
        fetch,
        MemoryStore::default(),
        ShippedFigures::from_zips([bee_zip.to_vec()]),
    );
    files.apply(told);
    let fetches = || fetch_count.load(Ordering::SeqCst);

    let first = files.package_for(&axolotl.id).await.unwrap();
    assert_eq!(first.source, PackageSource::Fetched);
    assert_eq!(
        package_hash(&first.package_bytes),
        told_axolotl.package_hash
    );
    assert_eq!(fetches(), 1);

    let second = files.package_for(&axolotl.id).await.unwrap();
    assert_eq!(second.source, PackageSource::Stored);
    assert_eq!(second.package_bytes, first.package_bytes);
    assert_eq!(fetches(), 1);

    let shipped = files.package_for(&bee.id).await.unwrap();
    assert_eq!(shipped.source, PackageSource::Shipped);
    assert_eq!(fetches(), 1);

    drop(admin);
    drop(device);
    server.shutdown().await;
}
