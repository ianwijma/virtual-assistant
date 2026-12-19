use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::routing::get;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::models::{ModelDownloadStage, ModelsList, ModelsStates};
use heem_protocol::{Envelope, MessageId};
use heem_voice::catalogue::{CatalogueModel, DownloadFile, ModelKind, Unpack};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc::unbounded_channel;

use super::Models;
use crate::connection::{Command, Registry};

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// A small `.tar.bz2` with a folder of two files.
fn archive() -> Vec<u8> {
    let mut builder = tar::Builder::new(bzip2::write::BzEncoder::new(
        Vec::new(),
        bzip2::Compression::fast(),
    ));
    for (path, contents) in [
        ("fake-model/model.onnx", &b"the model"[..]),
        ("fake-model/tokens.txt", &b"the tokens"[..]),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        builder.append_data(&mut header, path, contents).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

const VOICE: &[u8] = b"the voice";
const VOICE_SETTINGS: &[u8] = b"{\"the\":\"settings\"}";

/// A server on this machine that serves the files and counts the requests.
async fn upstream(archive: Vec<u8>) -> (String, Arc<AtomicUsize>) {
    let requests = Arc::new(AtomicUsize::new(0));
    let served = |bytes: Vec<u8>| {
        let requests = requests.clone();
        get(move || async move {
            requests.fetch_add(1, Ordering::SeqCst);
            bytes
        })
    };
    let routes = Router::new()
        .route("/model.tar.bz2", served(archive))
        .route("/voice.onnx", served(VOICE.to_vec()))
        .route("/voice.onnx.json", served(VOICE_SETTINGS.to_vec()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    (address, requests)
}

fn download_file(
    address: &str,
    path: &str,
    bytes: &[u8],
    unpack: Unpack,
    saved_as: Option<&str>,
) -> DownloadFile {
    DownloadFile {
        source_address: format!("{address}/{path}"),
        download_sha256: sha256_hex(bytes),
        byte_count: bytes.len() as u64,
        unpack,
        saved_as: saved_as.map(str::to_string),
    }
}

fn catalogue_model(
    model_key: &str,
    installed_path: &str,
    download_files: Vec<DownloadFile>,
) -> CatalogueModel {
    CatalogueModel {
        model_key: model_key.to_string(),
        model_kind: ModelKind::SpeechToText,
        display_name: model_key.to_string(),
        publisher_name: "A publisher".to_string(),
        publisher_link: "https://example.invalid/".to_string(),
        licence_name: "MIT".to_string(),
        licence_statement: None,
        copyright_lines: Vec::new(),
        installed_path: installed_path.to_string(),
        voice_id: None,
        download_files,
    }
}

/// One model from an archive and one voice of two files.
fn catalogue(address: &str, archive: &[u8]) -> Vec<CatalogueModel> {
    vec![
        catalogue_model(
            "archive-model",
            "fake-model",
            vec![download_file(
                address,
                "model.tar.bz2",
                archive,
                Unpack::TarBz2,
                None,
            )],
        ),
        catalogue_model(
            "voice-model",
            "piper/voice.onnx",
            vec![
                download_file(
                    address,
                    "voice.onnx",
                    VOICE,
                    Unpack::None,
                    Some("piper/voice.onnx"),
                ),
                download_file(
                    address,
                    "voice.onnx.json",
                    VOICE_SETTINGS,
                    Unpack::None,
                    Some("piper/voice.onnx.json"),
                ),
            ],
        ),
    ]
}

fn models_in(models_dir: &Path, catalogue: Vec<CatalogueModel>) -> Models {
    Models::with_catalogue(
        catalogue,
        models_dir.to_path_buf(),
        Arc::new(Registry::new()),
    )
}

fn stages(models: &Models) -> Vec<ModelDownloadStage> {
    models
        .states()
        .into_iter()
        .map(|model| model.stage)
        .collect()
}

#[tokio::test]
async fn the_models_are_downloaded_unpacked_and_put_in_place() {
    let archive = archive();
    let (address, requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let models = models_in(folder.path(), catalogue(&address, &archive));
    let installed = models.installed_notice();
    assert_eq!(
        stages(&models),
        [
            ModelDownloadStage::NotInstalled,
            ModelDownloadStage::NotInstalled
        ]
    );

    models.run_download().await;

    assert_eq!(
        stages(&models),
        [ModelDownloadStage::Installed, ModelDownloadStage::Installed]
    );
    let read = |path: &str| std::fs::read(folder.path().join(path)).unwrap();
    assert_eq!(read("fake-model/model.onnx"), b"the model");
    assert_eq!(read("fake-model/tokens.txt"), b"the tokens");
    assert_eq!(read("piper/voice.onnx"), VOICE);
    assert_eq!(read("piper/voice.onnx.json"), VOICE_SETTINGS);
    assert!(!folder.path().join(".partial").exists());
    assert!(installed.has_changed().unwrap());
    assert_eq!(requests.load(Ordering::SeqCst), 3);

    // A model that is in place is not downloaded again, and says nothing.
    let mut installed = models.installed_notice();
    installed.mark_unchanged();
    models.run_download().await;
    assert_eq!(requests.load(Ordering::SeqCst), 3);
    assert!(!installed.has_changed().unwrap());
}

#[tokio::test]
async fn a_download_with_the_wrong_checksum_is_refused_and_leaves_nothing() {
    let archive = archive();
    let (address, requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let mut catalogue = catalogue(&address, &archive);
    // The second file of the voice is not the one that is pinned.
    catalogue[1].download_files[1].download_sha256 = sha256_hex(b"another file");
    let models = models_in(folder.path(), catalogue);
    let installed = models.installed_notice();

    models.run_download().await;

    // The model before it is fine; the voice failed as a whole.
    let after_first_run = stages(&models);
    assert_eq!(after_first_run[0], ModelDownloadStage::Installed);
    let ModelDownloadStage::Failed { reason } = &after_first_run[1] else {
        panic!(
            "the voice should have failed, it is {:?}",
            after_first_run[1]
        );
    };
    assert!(reason.contains("checksum"), "{reason}");
    assert!(folder.path().join("fake-model/model.onnx").exists());
    assert!(!folder.path().join("piper").exists(), "no half a voice");
    assert!(!folder.path().join(".partial").exists());
    assert!(
        installed.has_changed().unwrap(),
        "the first model was placed"
    );

    // A new run tries the voice again.
    let before = requests.load(Ordering::SeqCst);
    models.run_download().await;
    assert_eq!(requests.load(Ordering::SeqCst), before + 2);
    assert!(matches!(
        stages(&models)[1],
        ModelDownloadStage::Failed { .. }
    ));
}

#[tokio::test]
async fn only_an_admin_gets_the_states() {
    let folder = tempfile::tempdir().unwrap();
    let registry = Arc::new(Registry::new());
    let (commands, mut replies) = unbounded_channel();
    let connection = registry.register(commands);
    let models = Arc::new(Models::with_catalogue(
        catalogue("http://127.0.0.1:1", &archive()),
        folder.path().to_path_buf(),
        registry,
    ));
    let actor = |role| Actor {
        device: DeviceId("d1".into()),
        person: Some(PersonId("ann".into())),
        role: Some(role),
    };
    let list = Envelope::new(MessageId(1), &ModelsList {}).unwrap();
    let mut next = || match replies.try_recv().unwrap() {
        Command::Send(envelope) => envelope,
        other => panic!("not a reply: {other:?}"),
    };

    assert!(models.handle(&actor(Role::Member), connection, &list));
    assert_eq!(next().kind, "permission.denied");

    assert!(models.handle(&actor(Role::Admin), connection, &list));
    let states = next();
    assert_eq!(states.kind, "models.states");
    let states = states.decode::<ModelsStates>().unwrap().unwrap();
    assert_eq!(states.models.len(), 2);

    let other = Envelope::new(MessageId(2), &heem_protocol::health::Ping {}).unwrap();
    assert!(!models.handle(&actor(Role::Admin), connection, &other));
}
