use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::routing::get;
use heem_core::settings::{SPEECH_TO_TEXT_PROVIDER, SettingOwner};
use heem_protocol::models::{ModelDownloadStage, ModelsList, ModelsStates};
use heem_protocol::{Envelope, MessageId};
use heem_voice::catalogue::{CatalogueModel, DownloadFile, ModelKind, Unpack};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc::unbounded_channel;

use super::Models;
use super::store::ModelFileDownload;
use crate::connection::{Command, Registry};
use crate::db::Database;
use crate::settings::SqliteSettingStore;

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// A small `.tar.bz2` with a folder of the files the speech engine loads.
fn archive() -> Vec<u8> {
    let mut builder = tar::Builder::new(bzip2::write::BzEncoder::new(
        Vec::new(),
        bzip2::Compression::fast(),
    ));
    for (path, contents) in [
        ("fake-model/preprocess.onnx", &b"the preprocessor"[..]),
        ("fake-model/encode.int8.onnx", &b"the encoder"[..]),
        (
            "fake-model/uncached_decode.int8.onnx",
            &b"the first decoder"[..],
        ),
        (
            "fake-model/cached_decode.int8.onnx",
            &b"the next decoder"[..],
        ),
        ("fake-model/tokens.txt", &b"the tokens"[..]),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        builder.append_data(&mut header, path, contents).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

/// The names of the files in it.
const MOONSHINE_FILES: [&str; 5] = [
    "preprocess.onnx",
    "encode.int8.onnx",
    "uncached_decode.int8.onnx",
    "cached_decode.int8.onnx",
    "tokens.txt",
];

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
        voice_name: None,
        used_by_provider: None,
        engine_files: MOONSHINE_FILES.map(str::to_string).to_vec(),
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
    models_with(models_dir, catalogue, Database::open_in_memory().unwrap())
}

/// The models of a server that uses `database`. A second one over the same
/// database and folder is the same server after a restart.
fn models_with(models_dir: &Path, catalogue: Vec<CatalogueModel>, database: Database) -> Models {
    Models::with_catalogue(
        catalogue,
        database,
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
    assert_eq!(read("fake-model/encode.int8.onnx"), b"the encoder");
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
async fn a_model_of_a_choice_is_listed_and_downloaded_only_while_it_is_chosen() {
    let archive = archive();
    let (address, requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let mut catalogue = catalogue(&address, &archive);
    catalogue.truncate(1);
    catalogue[0].used_by_provider = Some("parakeet".to_string());
    let database = Database::open_in_memory().unwrap();
    let models = models_with(folder.path(), catalogue, database.clone());
    let choose = |provider: &str| {
        SqliteSettingStore::new(database.clone())
            .put_value(
                &SettingOwner::Household,
                SPEECH_TO_TEXT_PROVIDER,
                &serde_json::json!(provider),
            )
            .unwrap();
    };

    choose("local");
    models.run_download().await;
    assert_eq!(stages(&models), []);
    assert_eq!(requests.load(Ordering::SeqCst), 0);

    choose("parakeet");
    assert_eq!(stages(&models), [ModelDownloadStage::NotInstalled]);
    models.run_download().await;
    assert_eq!(stages(&models), [ModelDownloadStage::Installed]);
}

#[tokio::test]
async fn the_row_of_a_model_is_written_after_its_download() {
    let archive = archive();
    let (address, _requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let models = models_in(folder.path(), catalogue(&address, &archive));
    assert!(models.store.recorded("archive-model").unwrap().is_none());
    assert!(models.store.recorded("voice-model").unwrap().is_none());

    models.run_download().await;

    let archive_row = models.store.recorded("archive-model").unwrap().unwrap();
    assert_eq!(archive_row.model_kind, "speech_to_text");
    assert_eq!(archive_row.installed_path, "fake-model");
    assert!(archive_row.installed_at.parse::<jiff::Timestamp>().is_ok());
    // An archive: one download row, saved at the folder it was unpacked into.
    let archive_downloads = models.store.downloads("archive-model").unwrap();
    assert_eq!(
        archive_downloads,
        [ModelFileDownload {
            model_key: "archive-model".to_string(),
            saved_path: "fake-model".to_string(),
            source_address: format!("{address}/model.tar.bz2"),
            download_sha256: sha256_hex(&archive),
            byte_count: archive.len() as u64,
        }]
    );
    // A model of two files: a row for each, with its own address and checksum.
    let voice_row = models.store.recorded("voice-model").unwrap().unwrap();
    assert_eq!(voice_row.installed_path, "piper/voice.onnx");
    assert_eq!(
        models.store.downloads("voice-model").unwrap(),
        [
            ModelFileDownload {
                model_key: "voice-model".to_string(),
                saved_path: "piper/voice.onnx".to_string(),
                source_address: format!("{address}/voice.onnx"),
                download_sha256: sha256_hex(VOICE),
                byte_count: VOICE.len() as u64,
            },
            ModelFileDownload {
                model_key: "voice-model".to_string(),
                saved_path: "piper/voice.onnx.json".to_string(),
                source_address: format!("{address}/voice.onnx.json"),
                download_sha256: sha256_hex(VOICE_SETTINGS),
                byte_count: VOICE_SETTINGS.len() as u64,
            },
        ]
    );
}

#[tokio::test]
async fn after_a_restart_the_models_are_not_downloaded_again() {
    let archive = archive();
    let (address, requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open_in_memory().unwrap();
    let models = models_with(
        folder.path(),
        catalogue(&address, &archive),
        database.clone(),
    );
    models.run_download().await;
    assert_eq!(requests.load(Ordering::SeqCst), 3);
    drop(models);

    // The server starts again: nothing is remembered but the rows and the files.
    let models = models_with(folder.path(), catalogue(&address, &archive), database);
    let installed = models.installed_notice();
    assert_eq!(
        stages(&models),
        [ModelDownloadStage::Installed, ModelDownloadStage::Installed]
    );
    models.run_download().await;

    assert_eq!(requests.load(Ordering::SeqCst), 3);
    assert!(!installed.has_changed().unwrap());
}

#[tokio::test]
async fn a_row_without_its_files_is_not_installed_and_is_downloaded_again() {
    let archive = archive();
    let (address, requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let models = models_in(folder.path(), catalogue(&address, &archive));
    models.run_download().await;
    std::fs::remove_file(folder.path().join("piper/voice.onnx.json")).unwrap();
    assert_eq!(
        stages(&models),
        [
            ModelDownloadStage::Installed,
            ModelDownloadStage::NotInstalled
        ]
    );

    models.run_download().await;

    assert_eq!(
        stages(&models),
        [ModelDownloadStage::Installed, ModelDownloadStage::Installed]
    );
    assert_eq!(requests.load(Ordering::SeqCst), 3 + 2);
}

#[tokio::test]
async fn a_model_in_place_without_a_row_is_adopted_when_it_can_be_checked() {
    let archive = archive();
    let (address, requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let write = |path: &str, bytes: &[u8]| {
        let path = folder.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    };
    // Put there by hand: the right voice, and an unpacked archive. The voice
    // can be checked against its pinned files; the archive cannot.
    write("piper/voice.onnx", VOICE);
    write("piper/voice.onnx.json", VOICE_SETTINGS);
    for name in [
        "preprocess.onnx",
        "encode.int8.onnx",
        "uncached_decode.int8.onnx",
        "cached_decode.int8.onnx",
        "tokens.txt",
    ] {
        write(&format!("fake-model/{name}"), b"by hand");
    }
    let models = models_in(folder.path(), catalogue(&address, &archive));
    assert_eq!(
        stages(&models),
        [
            ModelDownloadStage::NotInstalled,
            ModelDownloadStage::NotInstalled
        ]
    );

    models.run_download().await;

    // The voice got a row and was not downloaded; the archive was downloaded.
    assert_eq!(requests.load(Ordering::SeqCst), 1);
    assert!(models.store.recorded("voice-model").unwrap().is_some());
    let voice_downloads = models.store.downloads("voice-model").unwrap();
    assert_eq!(voice_downloads.len(), 2);
    assert_eq!(voice_downloads[0].download_sha256, sha256_hex(VOICE));
    assert!(models.store.recorded("archive-model").unwrap().is_some());
    assert_eq!(
        std::fs::read(folder.path().join("fake-model/tokens.txt")).unwrap(),
        b"the tokens"
    );
}

#[tokio::test]
async fn a_voice_in_place_that_is_not_the_pinned_one_is_downloaded() {
    let archive = archive();
    let (address, requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(folder.path().join("piper")).unwrap();
    std::fs::write(folder.path().join("piper/voice.onnx"), b"another voice").unwrap();
    std::fs::write(folder.path().join("piper/voice.onnx.json"), VOICE_SETTINGS).unwrap();
    let models = models_in(folder.path(), catalogue(&address, &archive));

    models.adopt_unrecorded().await;
    assert!(models.store.recorded("voice-model").unwrap().is_none());

    models.run_download().await;

    assert_eq!(requests.load(Ordering::SeqCst), 3);
    assert_eq!(
        std::fs::read(folder.path().join("piper/voice.onnx")).unwrap(),
        VOICE
    );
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
    assert!(folder.path().join("fake-model/tokens.txt").exists());
    assert!(!folder.path().join("piper").exists(), "no half a voice");
    // A failed download is not a row.
    assert!(models.store.recorded("archive-model").unwrap().is_some());
    assert!(models.store.recorded("voice-model").unwrap().is_none());
    assert!(models.store.downloads("voice-model").unwrap().is_empty());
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
async fn a_repair_deletes_the_rows_of_the_model_before_its_files_are_replaced() {
    let archive = archive();
    let (address, _requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open_in_memory().unwrap();
    let models = models_with(
        folder.path(),
        catalogue(&address, &archive),
        database.clone(),
    );
    models.run_download().await;
    assert!(models.store.recorded("voice-model").unwrap().is_some());
    drop(models);

    // The voice loses a file, so it is repaired; its download does not match
    // the pinned checksum, so the repair stops before it has put anything in.
    std::fs::remove_file(folder.path().join("piper/voice.onnx.json")).unwrap();
    let mut broken = catalogue(&address, &archive);
    broken[1].download_files[1].download_sha256 = sha256_hex(b"another file");
    let models = models_with(folder.path(), broken, database);

    models.run_download().await;

    // The old rows are gone, not left over to describe files that changed.
    assert!(models.store.recorded("voice-model").unwrap().is_none());
    assert!(models.store.downloads("voice-model").unwrap().is_empty());
    assert!(matches!(
        stages(&models)[1],
        ModelDownloadStage::Failed { .. }
    ));
    // The model beside it is untouched.
    assert!(models.store.recorded("archive-model").unwrap().is_some());
}

#[tokio::test]
async fn a_changed_pin_of_the_catalogue_makes_the_model_not_installed() {
    let archive = archive();
    let (address, _requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    let database = Database::open_in_memory().unwrap();
    let models = models_with(
        folder.path(),
        catalogue(&address, &archive),
        database.clone(),
    );
    models.run_download().await;
    drop(models);

    // The files are in place and the rows exist, but the voice is pinned to
    // another file now.
    let mut repinned = catalogue(&address, &archive);
    repinned[1].download_files[0].download_sha256 = sha256_hex(b"a newer voice");
    let models = models_with(folder.path(), repinned, database);

    assert_eq!(
        stages(&models),
        [
            ModelDownloadStage::Installed,
            ModelDownloadStage::NotInstalled
        ]
    );
}

#[tokio::test]
async fn only_an_admin_gets_the_states() {
    let folder = tempfile::tempdir().unwrap();
    let registry = Arc::new(Registry::new());
    let (commands, mut replies) = unbounded_channel();
    let connection = registry.register(commands);
    let models = Arc::new(Models::with_catalogue(
        catalogue("http://127.0.0.1:1", &archive()),
        Database::open_in_memory().unwrap(),
        folder.path().to_path_buf(),
        registry,
    ));
    let list = Envelope::new(MessageId(1), &ModelsList {}).unwrap();
    let mut next = || match replies.try_recv().unwrap() {
        Command::Send(envelope) => envelope,
        other => panic!("not a reply: {other:?}"),
    };

    assert!(models.handle(false, connection, &list));
    assert_eq!(next().kind, "permission.denied");

    assert!(models.handle(true, connection, &list));
    let states = next();
    assert_eq!(states.kind, "models.states");
    let states = states.decode::<ModelsStates>().unwrap().unwrap();
    assert_eq!(states.models.len(), 2);

    let other = Envelope::new(MessageId(2), &heem_protocol::health::Ping {}).unwrap();
    assert!(!models.handle(true, connection, &other));
}

#[tokio::test]
async fn a_model_with_a_file_missing_is_not_installed_and_is_downloaded_again() {
    let archive = archive();
    let (address, requests) = upstream(archive.clone()).await;
    let folder = tempfile::tempdir().unwrap();
    // An empty folder where the archive goes, and a voice without its settings.
    std::fs::create_dir_all(folder.path().join("fake-model")).unwrap();
    std::fs::create_dir_all(folder.path().join("piper")).unwrap();
    std::fs::write(folder.path().join("piper/voice.onnx"), b"half a voice").unwrap();
    let models = models_in(folder.path(), catalogue(&address, &archive));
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
    assert_eq!(requests.load(Ordering::SeqCst), 3);
    let read = |path: &str| std::fs::read(folder.path().join(path)).unwrap();
    assert_eq!(read("fake-model/tokens.txt"), b"the tokens");
    assert_eq!(read("piper/voice.onnx"), VOICE);
    assert_eq!(read("piper/voice.onnx.json"), VOICE_SETTINGS);
}

#[test]
fn a_repair_that_stops_midway_leaves_the_model_not_installed() {
    let folder = tempfile::tempdir().unwrap();
    let write = |path: &str, bytes: &[u8]| {
        let path = folder.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    };
    // In place: an old voice that was never checked, and no settings file.
    // `extra` is a file where the new files need a folder, so placing stops
    // after the old voice has moved out and before every file is in.
    write("models/piper/voice.onnx", b"the old voice");
    write("models/extra", b"a file, not a folder");
    write("work/staged/piper/voice.onnx", VOICE);
    write("work/staged/piper/voice.onnx.json", VOICE_SETTINGS);
    write("work/staged/extra/readme.txt", b"a note");
    let required = [
        "piper/voice.onnx".to_string(),
        "piper/voice.onnx.json".to_string(),
    ];

    let result = super::download::place_staged(
        &folder.path().join("work/staged"),
        &folder.path().join("work/replaced"),
        &folder.path().join("models"),
        "piper/voice.onnx",
        &required,
    );

    assert!(result.is_err());
    // The old voice is not there beside a new settings file: not installed.
    assert!(!folder.path().join("models/piper/voice.onnx").exists());
    let old = std::fs::read(folder.path().join("work/replaced/piper/voice.onnx"));
    assert_eq!(old.unwrap(), b"the old voice");
}

#[test]
fn a_client_hears_the_states_in_the_order_they_happened() {
    let folder = tempfile::tempdir().unwrap();
    let registry = Arc::new(Registry::new());
    let (commands, mut heard) = unbounded_channel();
    let connection = registry.register(commands);
    let models = Arc::new(Models::with_catalogue(
        catalogue("http://127.0.0.1:1", &archive()),
        Database::open_in_memory().unwrap(),
        folder.path().to_path_buf(),
        registry,
    ));
    // A run is going and the client is told about it.
    assert!(models.begin_run(connection));
    let progress = {
        let models = models.clone();
        std::thread::spawn(move || {
            for percent in 1..=99 {
                let stage = ModelDownloadStage::Downloading { percent };
                models.set_stage("archive-model", Some(stage));
            }
        })
    };
    // The client asks over and over while the download moves on.
    let mut asked = 0;
    while !progress.is_finished() || asked == 0 {
        asked += 1;
        let list = Envelope::new(MessageId(asked), &ModelsList {}).unwrap();
        assert!(models.handle(true, connection, &list));
    }
    progress.join().unwrap();
    let list = Envelope::new(MessageId(asked + 1), &ModelsList {}).unwrap();
    assert!(models.handle(true, connection, &list));

    // Replies and pushes alike: the progress never goes back, and the client
    // ends on where the download really is.
    let mut percents = Vec::new();
    while let Ok(Command::Send(envelope)) = heard.try_recv() {
        let states = envelope.decode::<ModelsStates>().unwrap().unwrap();
        let ModelDownloadStage::Downloading { percent } = states.models[0].stage else {
            panic!("the model is downloading, it is {:?}", states.models[0]);
        };
        percents.push(percent);
    }
    assert!(
        percents.windows(2).all(|pair| pair[0] <= pair[1]),
        "{percents:?}"
    );
    assert_eq!(percents.last(), Some(&99));
}
