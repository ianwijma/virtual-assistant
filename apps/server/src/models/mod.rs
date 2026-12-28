//! The speech models of the catalogue (`crates/voice/models.toml`): the server
//! downloads them from upstream when an admin asks, at set-up or later from
//! the Speech page. Only an admin may ask. `connection` hands every
//! `models.*` message to [`Models::handle`].
//!
//! A model counts as installed when it has a row in the table
//! `installed_models` (see [`store`], with a row for each downloaded file in
//! `model_file_downloads`) and every file the engine needs of it is in
//! `<data_dir>/models` (`required_files`). Its download rows must also be the
//! files the catalogue pins now, with the same `download_sha256`: a model
//! recorded under an older pin is not installed, and is downloaded again. The
//! rows of a model are deleted
//! before its files are put in place and written again after, so a stop in
//! between leaves it without a row, never with a row that does not match its
//! files. A model that is in place without a row, put
//! there by an earlier build or by hand, is adopted: when its files are
//! exactly the pinned downloads it is given a row and not downloaded again; a
//! model that cannot be checked counts as not installed. How far a download
//! is, and why one failed, is kept in memory and forgotten on a restart. One
//! download runs at a time. After a run that put a model in place,
//! [`Models::installed_notice`] changes, so the speech engines are loaded
//! without a restart.

mod download;
mod handler;
mod store;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_core::settings::{SPEECH_TO_TEXT_PROVIDER, SettingOwner};
use heem_protocol::models::{ModelDownloadStage, ModelKind, ModelState, ModelsStates};
use heem_protocol::{Envelope, MessageIds};
use heem_voice::catalogue::{self, CatalogueModel};
use tokio::sync::watch;

use self::download::{PARTIAL_FOLDER, install_model, matches_pinned_downloads, required_files};
use self::store::{InstalledModel, ModelFileDownload, ModelStore};
use crate::connection::{ConnectionId, Registry};
use crate::db::Database;
use crate::settings::SqliteSettingStore;

/// How long a connection to an upstream address may take to open.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a download may stand still before it fails.
const STALL_TIMEOUT: Duration = Duration::from_secs(60);

/// What the downloads do at the moment. Memory only, forgotten on a restart.
#[derive(Default)]
struct Live {
    /// A download run is going.
    running: bool,
    /// How the download of each model of this run, or of the last one, stands,
    /// by `model_key`. A model that is not here is judged from the files.
    stages: HashMap<String, ModelDownloadStage>,
    /// The connections that are told as the run moves on.
    watchers: Vec<ConnectionId>,
}

/// The models of the catalogue and their downloads.
pub struct Models {
    catalogue: Vec<CatalogueModel>,
    models_dir: PathBuf,
    settings: SqliteSettingStore,
    store: ModelStore,
    client: reqwest::Client,
    registry: Arc<Registry>,
    ids: Mutex<MessageIds>,
    live: Mutex<Live>,
    /// Counts the runs that put a model in place.
    installed: watch::Sender<u64>,
}

impl Models {
    /// The models of the real catalogue, in `models_dir`, with their rows in
    /// `database`.
    pub fn new(database: Database, models_dir: PathBuf, registry: Arc<Registry>) -> Self {
        Self::with_catalogue(
            catalogue::catalogue_models(),
            database,
            models_dir,
            registry,
        )
    }

    /// The given models, in `models_dir`. A test gives its own catalogue.
    pub fn with_catalogue(
        catalogue: Vec<CatalogueModel>,
        database: Database,
        models_dir: PathBuf,
        registry: Arc<Registry>,
    ) -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(STALL_TIMEOUT)
            .build()
            .unwrap_or_default();
        Self {
            catalogue,
            models_dir,
            settings: SqliteSettingStore::new(database.clone()),
            store: ModelStore::new(database),
            client,
            registry,
            ids: Mutex::new(MessageIds::new()),
            live: Mutex::new(Live::default()),
            installed: watch::Sender::new(0),
        }
    }

    /// Changes after each download run that put a model in place. The speech
    /// engines are built again then.
    pub fn installed_notice(&self) -> watch::Receiver<u64> {
        self.installed.subscribe()
    }

    /// The state of every model, as the admin panel shows it.
    pub fn states(&self) -> Vec<ModelState> {
        self.states_of(&self.live.lock().unwrap())
    }

    /// The models this server needs. One that only a choice for speech to text
    /// uses is among them while that is the saved choice.
    fn needed(&self) -> Vec<&CatalogueModel> {
        let provider = self
            .settings
            .value(&SettingOwner::Household, SPEECH_TO_TEXT_PROVIDER)
            .ok()
            .flatten();
        let provider = provider.as_ref().and_then(|value| value.as_str());
        self.catalogue
            .iter()
            .filter(|model| {
                model.used_by_provider.is_none() || model.used_by_provider.as_deref() == provider
            })
            .collect()
    }

    fn states_of(&self, live: &Live) -> Vec<ModelState> {
        self.needed()
            .into_iter()
            .map(|model| ModelState {
                model_key: model.model_key.clone(),
                model_kind: model_kind(model),
                display_name: model.display_name.clone(),
                publisher_name: model.publisher_name.clone(),
                publisher_link: model.publisher_link.clone(),
                licence_name: model.licence_name.clone(),
                byte_count: model.byte_count(),
                stage: live
                    .stages
                    .get(&model.model_key)
                    .cloned()
                    .unwrap_or_else(|| {
                        if self.is_installed(model) {
                            ModelDownloadStage::Installed
                        } else {
                            ModelDownloadStage::NotInstalled
                        }
                    }),
            })
            .collect()
    }

    /// Whether the model has a row and every file the engine needs of it is
    /// there: an empty folder, or a voice without its settings file, is not
    /// installed.
    fn is_installed(&self, model: &CatalogueModel) -> bool {
        self.files_in_place(model) && self.is_recorded(model)
    }

    /// Whether every file the engine needs of the model is there.
    fn files_in_place(&self, model: &CatalogueModel) -> bool {
        let required = required_files(model);
        !required.is_empty()
            && required
                .iter()
                .all(|file| self.models_dir.join(file).is_file())
    }

    /// Whether the model has a row, and its download rows are the files the
    /// catalogue pins now: the same files with the same `download_sha256`. A
    /// model recorded under an older pin is not installed. A database that
    /// cannot be read means no.
    fn is_recorded(&self, model: &CatalogueModel) -> bool {
        let Some(pinned) = ModelFileDownload::all_of(model) else {
            return false;
        };
        let recorded = self
            .store
            .recorded(&model.model_key)
            .and_then(|row| Ok((row, self.store.downloads(&model.model_key)?)));
        match recorded {
            Ok((Some(_), rows)) => {
                let identity = |downloads: &[ModelFileDownload]| {
                    let mut pairs: Vec<_> = downloads
                        .iter()
                        .map(|download| {
                            (
                                download.saved_path.clone(),
                                download.download_sha256.clone(),
                            )
                        })
                        .collect();
                    pairs.sort();
                    pairs
                };
                identity(&rows) == identity(&pinned)
            }
            Ok((None, _)) => false,
            Err(error) => {
                tracing::warn!(
                    "the model {} could not be looked up: {error}",
                    model.model_key
                );
                false
            }
        }
    }

    /// Write the row of a model that is in place, with a row for each file
    /// downloaded for it, in one transaction.
    fn record_installed(&self, model: &CatalogueModel) -> Result<(), String> {
        let downloads = ModelFileDownload::all_of(model)
            .ok_or("the catalogue gives the model no file to download")?;
        let record = InstalledModel::of(model, jiff::Timestamp::now().to_string());
        self.store
            .record(&record, &downloads)
            .map_err(|error| format!("the model could not be recorded: {error}"))
    }

    /// Give a row to each model that is in place without one, when its files
    /// are exactly the pinned downloads. Nothing is downloaded. A model that
    /// cannot be checked, such as one from an archive, is left alone and counts
    /// as not installed.
    pub async fn adopt_unrecorded(&self) {
        for model in &self.catalogue {
            if !self.files_in_place(model) || self.is_recorded(model) {
                continue;
            }
            let (models_dir, candidate) = (self.models_dir.clone(), model.clone());
            let verified = tokio::task::spawn_blocking(move || {
                matches_pinned_downloads(&models_dir, &candidate)
            })
            .await
            .unwrap_or(false);
            if !verified {
                continue;
            }
            match self.record_installed(model) {
                Ok(()) => self.set_stage(&model.model_key, None),
                Err(reason) => {
                    tracing::warn!("the model {} was not adopted: {reason}", model.model_key)
                }
            }
        }
    }

    /// Make a connection hear about the run that is going, if one is.
    fn watch_run(&self, connection: ConnectionId) {
        let mut live = self.live.lock().unwrap();
        if live.running && !live.watchers.contains(&connection) {
            live.watchers.push(connection);
        }
    }

    /// Mark a run as started for `connection`. `false` means a run is going
    /// already: the connection hears about that one.
    fn begin_run(&self, connection: ConnectionId) -> bool {
        let mut live = self.live.lock().unwrap();
        if !live.watchers.contains(&connection) {
            live.watchers.push(connection);
        }
        if live.running {
            return false;
        }
        live.running = true;
        live.stages.clear();
        for model in self.needed() {
            if !self.is_installed(model) {
                live.stages.insert(
                    model.model_key.clone(),
                    ModelDownloadStage::Downloading { percent: 0 },
                );
            }
        }
        true
    }

    /// Tell the watching connections how the models stand now. A connection
    /// that is gone stops being told.
    fn push(&self, live: &mut Live) {
        if live.watchers.is_empty() {
            return;
        }
        let models = self.states_of(live);
        let id = self.ids.lock().unwrap().next();
        let Ok(envelope) = Envelope::new(id, &ModelsStates { models }) else {
            return;
        };
        live.watchers.retain(|connection| {
            self.registry
                .send_to_connection(*connection, envelope.clone())
        });
    }

    fn set_stage(&self, model_key: &str, stage: Option<ModelDownloadStage>) {
        let mut live = self.live.lock().unwrap();
        match stage {
            Some(stage) => live.stages.insert(model_key.to_string(), stage),
            None => live.stages.remove(model_key),
        };
        self.push(&mut live);
    }

    /// Download every needed model that is not installed, one after the other,
    /// and say how each went. A model that fails does not stop the others.
    pub(crate) async fn run_download(&self) {
        let _finish = FinishRun(self);
        let _ = tokio::fs::remove_dir_all(self.models_dir.join(PARTIAL_FOLDER)).await;
        self.adopt_unrecorded().await;
        let mut placed_any = false;
        for model in self.needed() {
            if self.is_installed(model) {
                continue;
            }
            let model_total = model.byte_count().max(1);
            let last_percent = AtomicU8::new(0);
            let on_progress = |received: u64| {
                // Not 100 until the model is checked and in place.
                let percent = (received.saturating_mul(100) / model_total).min(99) as u8;
                if last_percent.swap(percent, Ordering::Relaxed) != percent {
                    self.set_stage(
                        &model.model_key,
                        Some(ModelDownloadStage::Downloading { percent }),
                    );
                }
            };
            // The rows go before the files are replaced, so a stop from here
            // on leaves the model without a row: not installed.
            if let Err(error) = self.store.forget(&model.model_key) {
                let reason = format!("the old record of the model could not be removed: {error}");
                tracing::warn!("{reason}: {}", model.model_key);
                self.set_stage(
                    &model.model_key,
                    Some(ModelDownloadStage::Failed { reason }),
                );
                continue;
            }
            match install_model(&self.client, &self.models_dir, model, &on_progress).await {
                Ok(()) => {
                    placed_any = true;
                    match self.record_installed(model) {
                        Ok(()) => self.set_stage(&model.model_key, None),
                        Err(reason) => {
                            tracing::warn!("{reason}: {}", model.model_key);
                            self.set_stage(
                                &model.model_key,
                                Some(ModelDownloadStage::Failed { reason }),
                            );
                        }
                    }
                }
                Err(reason) => {
                    tracing::warn!("the model {} was not installed: {reason}", model.model_key);
                    self.set_stage(
                        &model.model_key,
                        Some(ModelDownloadStage::Failed { reason }),
                    );
                }
            }
        }
        let _ = tokio::fs::remove_dir_all(self.models_dir.join(PARTIAL_FOLDER)).await;
        if placed_any {
            self.installed.send_modify(|count| *count += 1);
        }
    }
}

/// Ends a run when dropped, also when the run panicked: the run is over, and
/// the watching connections are told the last state and forgotten.
struct FinishRun<'a>(&'a Models);

impl Drop for FinishRun<'_> {
    fn drop(&mut self) {
        let mut live = self
            .0
            .live
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        live.running = false;
        self.0.push(&mut live);
        live.watchers.clear();
    }
}

fn model_kind(model: &CatalogueModel) -> ModelKind {
    use heem_voice::catalogue::ModelKind as CatalogueKind;
    match model.model_kind {
        CatalogueKind::SpeechToText => ModelKind::SpeechToText,
        CatalogueKind::SpeechGate => ModelKind::SpeechGate,
        CatalogueKind::Voice => ModelKind::Voice,
        CatalogueKind::Speaker => ModelKind::Speaker,
    }
}
