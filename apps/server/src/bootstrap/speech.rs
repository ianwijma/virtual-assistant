//! The local speech engines of the running server, built from the household's
//! speech settings and the models in `<data_dir>/models/`.
//!
//! One background task builds them: at start-up, and after each committed
//! household settings write, by any path (the admin panel, a device's sync,
//! an undo), told by the settings store's notice.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use heem_ai::cli::claude_code::free_memory_bytes;
use heem_core::ports::speaker_match::SpeakerMatcher;
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream};
use heem_core::settings::{
    LOCAL_SPEECH_PROVIDER, PARAKEET_PROVIDER, SPEECH_TO_TEXT_PROVIDER, SPEECH_VOICE, SettingOwner,
    TEXT_TO_SPEECH_PROVIDER,
};
use heem_protocol::admin::ListedVoice;
use heem_voice::catalogue::catalogue_models;
use heem_voice::speaker::LocalSpeakerMatcher;
use heem_voice::stream::{LoudnessGate, SpeechGate};
use heem_voice::stt::{LocalSpeechToText, ParakeetWriter};
use heem_voice::tts::{KOKORO_VOICE_NAMES, KokoroVoice, LocalTextToSpeech};
use heem_voice::vad::SpeechDetector;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::{VoiceEngines, VoiceWiring};
use crate::admin::{Admin, ParakeetEngine, SpeechEngines, VoiceLoader};
use crate::db::Database;
use crate::settings::SqliteSettingStore;
use crate::vault::Vault;
use crate::voice::{
    ChosenWriter, CloudCompany, CloudSpeech, CloudVoiceTest, CloudWriter, OwnVoice, WritingCompany,
    chosen_company, is_parakeet_chosen, names_in_the_house, real_cloud_engines, real_writers,
};

/// The voice the first set-up downloads.
const DEFAULT_LOCAL_VOICE: &str = "en_US-ljspeech-medium";

/// The folder with the speech models.
pub fn models_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("models")
}

/// The voices installed in the models folder: each Piper `.onnx` file, and
/// each Kokoro speaker when its `voices.bin` is there. A missing folder gives
/// no voices.
pub fn installed_voices(models_dir: &Path) -> Vec<ListedVoice> {
    let local_voice = |voice_id: String, name: String, language: String| ListedVoice {
        voice_id,
        name,
        provider_name: LOCAL_SPEECH_PROVIDER.to_string(),
        language,
        installed: true,
        download_bytes: None,
        favourite: false,
    };
    let mut voices = Vec::new();
    let catalogue = catalogue_models();
    // The name people see: the catalogue's, or the id for a voice it lacks.
    let name_of = |voice_id: &str| {
        catalogue
            .iter()
            .find(|model| model.voice_id.as_deref() == Some(voice_id))
            .and_then(|model| model.voice_name.clone())
            .unwrap_or_else(|| voice_id.to_string())
    };
    if let Ok(entries) = std::fs::read_dir(models_dir.join("piper")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("onnx") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            let language = stem.split(['_', '-']).next().unwrap_or("").to_lowercase();
            voices.push(local_voice(stem.to_string(), name_of(stem), language));
        }
    }
    if models_dir
        .join("kokoro-en-v0_19")
        .join("voices.bin")
        .is_file()
    {
        for speaker in KOKORO_VOICE_NAMES {
            voices.push(local_voice(
                format!("kokoro:{speaker}"),
                speaker.to_string(),
                "en".to_string(),
            ));
        }
    }
    voices.sort_by(|a, b| a.voice_id.cmp(&b.voice_id));
    voices
}

/// The household's text value of a setting, when there is one.
fn household_text(settings: &SqliteSettingStore, key: &str) -> Result<Option<String>, String> {
    let value = settings
        .value(&SettingOwner::Household, key)
        .map_err(|error| format!("cannot read the setting {key}: {}", error.message))?;
    Ok(value.and_then(|value| value.as_str().map(str::to_string)))
}

/// The settings the engines are built from.
#[derive(Clone, PartialEq)]
struct Wanted {
    speech_to_text_provider: Option<String>,
    text_to_speech_provider: Option<String>,
    voice: Option<String>,
}

fn wanted(settings: &SqliteSettingStore) -> Result<Wanted, String> {
    Ok(Wanted {
        speech_to_text_provider: household_text(settings, SPEECH_TO_TEXT_PROVIDER)?,
        text_to_speech_provider: household_text(settings, TEXT_TO_SPEECH_PROVIDER)?,
        voice: household_text(settings, SPEECH_VOICE)?,
    })
}

/// Load the text to speech engine for a voice: `kokoro:<speaker>` or the file
/// name of a Piper voice. Blocks while the model loads.
fn load_text_to_speech(models_dir: &Path, voice: &str) -> Result<LocalTextToSpeech, String> {
    if let Some(speaker) = voice.strip_prefix("kokoro:") {
        let kokoro = KokoroVoice::load(&models_dir.join("kokoro-en-v0_19"), speaker)
            .map_err(|error| format!("cannot load the kokoro voice: {}", error.message))?;
        return Ok(LocalTextToSpeech::with_kokoro(kokoro));
    }
    if voice.contains('/') || voice.contains('\\') || voice.contains("..") {
        return Err(format!("{voice} is not a voice file name"));
    }
    LocalTextToSpeech::new(&models_dir.join("piper").join(format!("{voice}.onnx")))
        .map_err(|error| format!("cannot load the piper voice: {}", error.message))
}

/// How a voice's engine is loaded. Blocks while the model loads.
type VoiceLoadFn = Arc<dyn Fn(&str) -> Result<Arc<dyn TextToSpeech>, String> + Send + Sync>;

/// The load of one voice: set once, to the engine or to None when it failed.
type VoiceCell = Arc<tokio::sync::OnceCell<Option<Arc<dyn TextToSpeech>>>>;

/// Speaks each turn with the voice the turn asks for. A cloud voice speaks
/// through `cloud`. Engines of local voices are loaded once, the first time a
/// voice is asked for, off the async thread, and kept by voice id; a voice that
/// failed is not tried again. A local voice that cannot load uses the server's
/// own voice, never the cloud: its text was not meant to leave the house.
struct PerVoiceTextToSpeech {
    household_voice: Option<String>,
    cloud: Arc<dyn TextToSpeech>,
    own_voice: Option<OwnVoice>,
    loaded: std::sync::Mutex<std::collections::HashMap<String, VoiceCell>>,
    load: VoiceLoadFn,
}

impl PerVoiceTextToSpeech {
    /// The engine for a voice. `None` when it cannot load and no other voice is
    /// installed.
    async fn engine_for(&self, voice_id: &str) -> Option<Arc<dyn TextToSpeech>> {
        if CloudCompany::of_voice(voice_id).is_some() {
            return Some(self.cloud.clone());
        }
        let own_engine = || self.own_voice.as_ref().map(|own| own.engine.clone());
        if self
            .own_voice
            .as_ref()
            .is_some_and(|own| own.voice_id == voice_id)
        {
            return own_engine();
        }
        // One cell per voice: concurrent asks wait for the one load, and a
        // failed load is remembered (None) for the wrapper's lifetime.
        let cell = self
            .loaded
            .lock()
            .unwrap()
            .entry(voice_id.to_string())
            .or_default()
            .clone();
        let loaded = cell
            .get_or_init(|| async {
                let load = self.load.clone();
                let wanted = voice_id.to_string();
                let result = tokio::task::spawn_blocking(move || load(&wanted))
                    .await
                    .map_err(|error| error.to_string())
                    .and_then(|result| result);
                match result {
                    Ok(engine) => Some(engine),
                    Err(reason) => {
                        tracing::warn!(
                            "voice {voice_id} cannot load, the server's own voice speaks: {reason}"
                        );
                        None
                    }
                }
            })
            .await;
        loaded.clone().or_else(own_engine)
    }
}

#[async_trait::async_trait]
impl TextToSpeech for PerVoiceTextToSpeech {
    async fn speak(
        &self,
        mut voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        if let Some(household_voice) = &self.household_voice
            && voice.id.trim().is_empty()
        {
            voice.id = household_voice.clone();
        }
        self.engine_for(&voice.id)
            .await
            .ok_or_else(|| PortError::unavailable("no voice is installed on this server"))?
            .speak(voice, clauses)
            .await
    }
}

/// The text to speech of the voice slot: it follows the turn's voice.
fn per_voice_text_to_speech(
    household_voice: Option<String>,
    own_voice: Option<OwnVoice>,
    vault: Vault,
    models_dir: PathBuf,
) -> Arc<dyn TextToSpeech> {
    Arc::new(PerVoiceTextToSpeech {
        household_voice,
        cloud: Arc::new(CloudSpeech::new(
            vault,
            real_cloud_engines(),
            own_voice.clone(),
        )),
        own_voice,
        loaded: Default::default(),
        load: Arc::new(move |voice| {
            load_text_to_speech(&models_dir, voice)
                .map(|engine| Arc::new(engine) as Arc<dyn TextToSpeech>)
        }),
    })
}

fn load_speech_to_text(models_dir: &Path) -> Result<LocalSpeechToText, String> {
    LocalSpeechToText::new(
        &models_dir.join("sherpa-onnx-moonshine-tiny-en-int8"),
        &models_dir.join("silero_vad.onnx"),
    )
    .map_err(|error| format!("cannot load the speech to text models: {}", error.message))
}

/// The folder of the model that Parakeet is loaded from. `None` until it is downloaded.
fn parakeet_folder(models_dir: &Path) -> Option<PathBuf> {
    let model = catalogue_models()
        .into_iter()
        .find(|model| model.used_by_provider.as_deref() == Some(PARAKEET_PROVIDER))?;
    let folder = models_dir.join(model.installed_path);
    let is_there = |file: &String| folder.join(file).is_file();
    model.engine_files.iter().all(is_there).then_some(folder)
}

/// The free memory that Parakeet is loaded with: it takes 1.2 GB, and the rest of the server
/// goes on. Without this the system could end the whole server, at every start again.
const PARAKEET_NEEDS_BYTES: u64 = 1_500_000_000;

/// Why Parakeet is not loaded with this much free memory. `None` when there is enough, or
/// when the system does not tell.
fn too_little_memory(free_bytes: Option<u64>) -> Option<String> {
    let free_bytes = free_bytes.filter(|free| *free < PARAKEET_NEEDS_BYTES)?;
    Some(format!(
        "Parakeet needs 1.5 GB of free memory, and this server has {:.1} GB.",
        free_bytes as f64 / 1e9
    ))
}

/// Parakeet, when it is wanted and downloaded. The one that is loaded already stays.
fn load_parakeet(wanted: &Wanted, models_dir: &Path, loaded: ParakeetEngine) -> ParakeetEngine {
    if wanted.speech_to_text_provider.as_deref() != Some(PARAKEET_PROVIDER) {
        return ParakeetEngine::NotReady;
    }
    if matches!(loaded, ParakeetEngine::Ready(_)) {
        return loaded;
    }
    let Some(folder) = parakeet_folder(models_dir) else {
        tracing::warn!("Parakeet is not downloaded: the small model writes down the requests");
        return ParakeetEngine::NotReady;
    };
    if let Some(reason) = too_little_memory(free_memory_bytes()) {
        return ParakeetEngine::Failed(reason);
    }
    match ParakeetWriter::new(&folder) {
        Ok(parakeet) => ParakeetEngine::Ready(Arc::new(parakeet)),
        Err(error) => {
            tracing::warn!("{}", error.message);
            ParakeetEngine::Failed("Parakeet cannot be loaded from its files.".to_string())
        }
    }
}

/// Load a voice of this server.
fn load_own_voice(models_dir: &Path, voice_id: &str) -> Result<OwnVoice, String> {
    let engine = load_text_to_speech(models_dir, voice_id)?;
    Ok(OwnVoice {
        voice_id: voice_id.to_string(),
        engine: Arc::new(engine),
    })
}

/// The voice that goes on when a cloud voice fails: the default voice, or else
/// the first installed one that loads. `None` when there is none.
fn load_standby_voice(models_dir: &Path) -> Option<OwnVoice> {
    let mut voice_ids: Vec<String> = installed_voices(models_dir)
        .into_iter()
        .map(|voice| voice.voice_id)
        .collect();
    voice_ids.sort_by_key(|voice_id| voice_id != DEFAULT_LOCAL_VOICE);
    let standby =
        voice_ids
            .iter()
            .find_map(|voice_id| match load_own_voice(models_dir, voice_id) {
                Ok(voice) => Some(voice),
                Err(reason) => {
                    tracing::warn!("{reason}");
                    None
                }
            });
    if standby.is_none() {
        tracing::warn!("no voice is installed to go on when the cloud voice fails");
    }
    standby
}

/// The engines and the server's own voice, as built.
#[derive(Clone, Default)]
struct Built {
    engines: SpeechEngines,
    /// The household voice when it runs on this server, or else the one that
    /// goes on when a cloud voice fails.
    own_voice: Option<OwnVoice>,
}

/// Build the text to speech side for a voice.
fn build_text_to_speech(
    voice: Option<&str>,
    vault: &Vault,
    models_dir: &Path,
) -> Result<(Arc<dyn TextToSpeech>, Option<OwnVoice>), String> {
    let voice = voice
        .filter(|voice| !voice.trim().is_empty())
        .ok_or("no speech voice is set")?;
    if CloudCompany::of_voice(voice).is_some() {
        let own_voice = load_standby_voice(models_dir);
        let engine = CloudSpeech::new(vault.clone(), real_cloud_engines(), own_voice.clone());
        return Ok((Arc::new(engine), own_voice));
    }
    let own_voice = load_own_voice(models_dir, voice)?;
    Ok((own_voice.engine.clone(), Some(own_voice)))
}

/// Build the engines for what is wanted, a side at a time. A side without a
/// provider has no engine. A side that cannot be built keeps what `current`
/// holds, and the reason is logged. The flag is false when a side failed.
/// Loads the models, so it blocks.
fn build_speech_engines(
    wanted: &Wanted,
    models_dir: &Path,
    vault: &Vault,
    current: Built,
) -> (Built, bool) {
    let Built {
        engines: current,
        own_voice: current_own_voice,
    } = current;
    let mut complete = true;
    // The small model finds the wake word whoever writes down the requests, and its text
    // counts when that one fails.
    let is_known = |provider: &str| {
        [LOCAL_SPEECH_PROVIDER, PARAKEET_PROVIDER].contains(&provider)
            || WritingCompany::of_provider(provider).is_some()
    };

    let speech_to_text = if wanted.speech_to_text_provider.is_none() {
        None
    } else if wanted
        .speech_to_text_provider
        .as_deref()
        .is_some_and(is_known)
    {
        match load_speech_to_text(models_dir) {
            Ok(engine) => {
                Some(Arc::new(engine) as Arc<dyn heem_core::ports::speech_to_text::SpeechToText>)
            }
            Err(reason) => {
                tracing::warn!("speech to text stays as it was: {reason}");
                complete = false;
                current.speech_to_text.clone()
            }
        }
    } else {
        tracing::warn!("speech to text stays as it was: unknown provider");
        complete = false;
        current.speech_to_text.clone()
    };

    let parakeet = load_parakeet(wanted, models_dir, current.parakeet);
    if let ParakeetEngine::Failed(reason) = &parakeet {
        tracing::warn!("the small model writes down the requests: {reason}");
        complete = false;
    }

    // The voice's id says where it runs; the provider only turns the side on.
    let (text_to_speech, voice_id, own_voice) = if wanted.text_to_speech_provider.is_none() {
        (None, None, None)
    } else {
        match build_text_to_speech(wanted.voice.as_deref(), vault, models_dir) {
            Ok((engine, own_voice)) => (Some(engine), wanted.voice.clone(), own_voice),
            Err(reason) => {
                tracing::warn!("text to speech stays as it was: {reason}");
                complete = false;
                (current.text_to_speech, current.voice_id, current_own_voice)
            }
        }
    };

    (
        Built {
            engines: SpeechEngines {
                text_to_speech,
                speech_to_text,
                parakeet,
                voice_id,
            },
            own_voice,
        },
        complete,
    )
}

/// The model file of the speaker matcher, in the models folder.
const SPEAKER_MODEL_FILE: &str = "3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx";

/// The model file of the speech gate, in the models folder.
const SPEECH_GATE_MODEL_FILE: &str = "silero_vad.onnx";

/// The models a voice loop needs besides speech to text and text to speech.
struct VoiceModels {
    speaker_matcher: Arc<dyn SpeakerMatcher>,
    speech_gate: Arc<dyn Fn() -> Box<dyn SpeechGate> + Send + Sync>,
}

/// Load the speaker matcher and check the speech gate model loads. Blocks.
fn load_voice_models(models_dir: &Path) -> Result<VoiceModels, String> {
    let speaker_matcher = LocalSpeakerMatcher::new(&models_dir.join(SPEAKER_MODEL_FILE))
        .map_err(|error| format!("cannot load the speaker matcher: {}", error.message))?;
    let gate_model = models_dir.join(SPEECH_GATE_MODEL_FILE);
    SpeechDetector::new(&gate_model)
        .map_err(|error| format!("cannot load the speech gate: {}", error.message))?;
    Ok(VoiceModels {
        speaker_matcher: Arc::new(speaker_matcher),
        // Each voice loop has a detector of its own, because it remembers what it heard.
        speech_gate: Arc::new(move || match SpeechDetector::new(&gate_model) {
            Ok(detector) => Box::new(detector) as Box<dyn SpeechGate>,
            Err(error) => {
                tracing::warn!("the speech gate falls back to loudness: {}", error.message);
                Box::new(LoudnessGate)
            }
        }),
    })
}

/// How the admin loads a voice that is not saved yet, for a voice test.
/// A cloud voice is always tested through this: the test says why it fails, and
/// never plays another voice.
pub fn voice_loader(models_dir: PathBuf, vault: Vault) -> VoiceLoader {
    Arc::new(move |voice: String| {
        let models_dir = models_dir.clone();
        let vault = vault.clone();
        Box::pin(async move {
            if CloudCompany::of_voice(&voice).is_some() {
                let test = CloudVoiceTest::new(vault, real_cloud_engines());
                return Ok(Arc::new(test) as Arc<dyn TextToSpeech>);
            }
            tokio::task::spawn_blocking(move || {
                load_text_to_speech(&models_dir, &voice)
                    .map(|engine| Arc::new(engine) as Arc<dyn TextToSpeech>)
            })
            .await
            .map_err(|error| format!("cannot load the voice: {error}"))?
        })
    })
}

/// The task that keeps the admin's engines in step with the household's speech
/// settings: it builds them at start-up and after each committed household
/// settings write (`written`, the settings store's notice). Settings are
/// compared with those of the last complete build, so a write of another
/// setting does not load the models again; after a failed build the next
/// notice tries again. One build runs at a time;
/// notices that come during a build coalesce into one.
///
/// The engines also go to the voice loop slot.
///
/// A second notice, `models_installed` (the model download's), builds the
/// engines again whatever the settings are, because models that were missing
/// are in place now.
pub fn spawn_speech_engine_reloads_with_voice(
    database: Database,
    admin: Arc<Admin>,
    voice: Arc<VoiceWiring>,
    models_dir: PathBuf,
    written: watch::Receiver<u64>,
    models_installed: watch::Receiver<u64>,
) -> JoinHandle<()> {
    spawn_reloads(
        database,
        admin,
        Some(voice),
        models_dir,
        written,
        models_installed,
    )
}

/// Waits for the next change of a notice; for ever when its sender is gone.
async fn changed_or_never(notice: &mut watch::Receiver<u64>) {
    if notice.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}

fn spawn_reloads(
    database: Database,
    admin: Arc<Admin>,
    voice: Option<Arc<VoiceWiring>>,
    models_dir: PathBuf,
    mut written: watch::Receiver<u64>,
    mut models_installed: watch::Receiver<u64>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let settings = SqliteSettingStore::new(database);
        let vault = admin.vault.clone();
        if let Some(voice) = &voice {
            let settings = admin.settings.clone();
            let house = admin.clone();
            let cloud = CloudWriter::new(
                Arc::new(move || chosen_company(settings.values())),
                vault.clone(),
                Arc::new(move || names_in_the_house(&house.identity, &house.assistants)),
                real_writers(),
            );
            let holder = admin.clone();
            // The choice is read too: a new one counts before the engines are built again.
            let parakeet = Arc::new(move || match holder.speech_engines()?.parakeet {
                ParakeetEngine::Ready(parakeet) if is_parakeet_chosen(holder.settings.values()) => {
                    Some(parakeet)
                }
                _ => None,
            });
            voice.set_request_writer(Arc::new(ChosenWriter { parakeet, cloud }));
        }
        // The server's own voice of the last build.
        let mut own_voice: Option<OwnVoice> = None;
        let mut attempted: Option<Wanted> = None;
        // Loaded once, when the first complete pair of engines exists.
        let mut voice_models: Option<VoiceModels> = None;
        // The slot's change count after this task last filled or cleared it. A slot
        // that changed since was filled by someone else (a test's fakes) and is left alone.
        let mut slot_owned_at: u64 = 0;
        // How many installation runs this task has seen. Compared with the
        // notice at each turn, not decided by which notice woke the task: two
        // notices that come together are both seen.
        let mut installations_seen: u64 = *models_installed.borrow();
        let mut first = true;
        loop {
            if !first {
                tokio::select! {
                    changed = written.changed() => {
                        if changed.is_err() {
                            return;
                        }
                    }
                    () = changed_or_never(&mut models_installed) => {}
                }
            }
            first = false;
            written.borrow_and_update();
            let installations = *models_installed.borrow_and_update();
            if installations != installations_seen {
                // Models are in place that were not: try the settings again.
                installations_seen = installations;
                attempted = None;
            }
            admin.set_voices(installed_voices(&models_dir));
            let wanted = match wanted(&settings) {
                Ok(wanted) => wanted,
                Err(reason) => {
                    tracing::warn!("no speech engine: {reason}");
                    continue;
                }
            };
            if attempted.as_ref() == Some(&wanted) {
                continue;
            }
            let current = Built {
                engines: admin.speech_engines().unwrap_or_default(),
                own_voice: own_voice.clone(),
            };
            let build_dir = models_dir.clone();
            let build_vault = vault.clone();
            let for_build = wanted.clone();
            match tokio::task::spawn_blocking(move || {
                build_speech_engines(&for_build, &build_dir, &build_vault, current)
            })
            .await
            {
                Ok((built, complete)) => {
                    let engines = built.engines;
                    own_voice = built.own_voice;
                    admin.set_speech_engines(engines.clone());
                    tracing::info!("the speech engines are built");
                    // The selection is complete only when the speech sides and the
                    // voice models (speaker matcher and gate) are all loaded.
                    let mut complete = complete;
                    if let Some(voice) = &voice {
                        let mut voice_ready = false;
                        if let (Some(speech_to_text), Some(_)) =
                            (engines.speech_to_text, engines.text_to_speech)
                        {
                            let had_voice_models = voice_models.is_some();
                            if voice_models.is_none() {
                                let dir = models_dir.clone();
                                match tokio::task::spawn_blocking(move || load_voice_models(&dir))
                                    .await
                                {
                                    Ok(Ok(models)) => voice_models = Some(models),
                                    Ok(Err(reason)) => {
                                        tracing::warn!("no voice loop engines: {reason}");
                                    }
                                    Err(error) => tracing::warn!("no voice loop engines: {error}"),
                                }
                            }
                            if let Some(models) = &voice_models {
                                slot_owned_at = voice.set_engines(VoiceEngines {
                                    speech_to_text,
                                    text_to_speech: per_voice_text_to_speech(
                                        engines.voice_id.clone(),
                                        own_voice.clone(),
                                        vault.clone(),
                                        models_dir.clone(),
                                    ),
                                    speaker_matcher: models.speaker_matcher.clone(),
                                    speech_gate: models.speech_gate.clone(),
                                });
                                voice_ready = true;
                                // A voiceprint of an earlier model, or of sound that was
                                // prepared in another way, matches nobody. Those are made
                                // again from the kept recordings.
                                if !had_voice_models && let Some(enrolment) = voice.enrolment() {
                                    tokio::spawn(async move {
                                        if let Err(error) = enrolment.remake_voiceprints().await {
                                            tracing::warn!(
                                                "the voiceprints were not made again: {error}"
                                            );
                                        }
                                    });
                                }
                            } else {
                                complete = false;
                            }
                        }
                        if !voice_ready {
                            // A side is missing or the voice models failed: new sessions
                            // get no stale pair. Running loops are recycled by their
                            // connection when idle. Compared and cleared in one step, so
                            // engines installed by someone else in between stay.
                            if let Some(revision) = voice.clear_if_revision(slot_owned_at) {
                                slot_owned_at = revision;
                            }
                        }
                    }
                    // A failed build is tried again at the next notice. An incomplete
                    // build may have changed the installed engines or cleared the voice
                    // slot, so the earlier fingerprint no longer describes what runs:
                    // a revert to those settings must rebuild.
                    attempted = if complete { Some(wanted) } else { None };
                }
                Err(error) => tracing::warn!("no speech engine: {error}"),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_voices_lists_piper_files_and_kokoro_speakers() {
        let models = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(models.path().join("piper")).unwrap();
        std::fs::write(models.path().join("piper/en_US-amy-low.onnx"), b"").unwrap();
        std::fs::write(models.path().join("piper/readme.txt"), b"").unwrap();
        std::fs::create_dir_all(models.path().join("kokoro-en-v0_19")).unwrap();
        std::fs::write(models.path().join("kokoro-en-v0_19/voices.bin"), b"").unwrap();

        let voices = installed_voices(models.path());
        let ids: Vec<&str> = voices.iter().map(|voice| voice.voice_id.as_str()).collect();
        assert_eq!(ids.len(), 1 + KOKORO_VOICE_NAMES.len());
        assert!(ids.contains(&"en_US-amy-low"));
        assert!(ids.contains(&"kokoro:af_bella"));
        let amy = voices
            .iter()
            .find(|voice| voice.voice_id == "en_US-amy-low");
        assert_eq!(amy.unwrap().language, "en");
        assert!(ids.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(installed_voices(&models.path().join("missing")).is_empty());
    }

    #[test]
    fn parakeet_is_not_loaded_with_too_little_free_memory() {
        assert_eq!(
            too_little_memory(Some(812_000_000)).unwrap(),
            "Parakeet needs 1.5 GB of free memory, and this server has 0.8 GB."
        );
        assert_eq!(too_little_memory(Some(PARAKEET_NEEDS_BYTES)), None);
        // A system that does not tell.
        assert_eq!(too_little_memory(None), None);
    }

    #[test]
    fn a_catalogue_voice_has_its_short_name_and_keeps_its_id() {
        let models = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(models.path().join("piper")).unwrap();
        let file = models.path().join("piper/en_US-ljspeech-medium.onnx");
        std::fs::write(file, b"").unwrap();

        let voices = installed_voices(models.path());
        assert_eq!(voices[0].voice_id, "en_US-ljspeech-medium");
        assert_eq!(voices[0].name, "ljspeech");
    }

    /// An engine that answers every `speak` with an error carrying its name.
    struct Named(&'static str);

    #[async_trait::async_trait]
    impl TextToSpeech for Named {
        async fn speak(
            &self,
            _voice: Voice,
            _clauses: Stream<'static, Clause>,
        ) -> Result<Stream<'static, SpeechChunk>, PortError> {
            Err(PortError::other(self.0))
        }
    }

    async fn spoken_by(engine: &PerVoiceTextToSpeech, voice: &str) -> String {
        let voice = Voice {
            id: voice.to_string(),
            language: "en".to_string(),
            ..Voice::default()
        };
        let clauses: Stream<'static, Clause> = Box::pin(futures::stream::empty());
        match engine.speak(voice, clauses).await {
            Err(error) => error.message,
            Ok(_) => String::new(),
        }
    }

    #[tokio::test]
    async fn each_turn_speaks_with_its_own_voice() {
        let loads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = loads.clone();
        let engine = PerVoiceTextToSpeech {
            household_voice: Some("elevenlabs:sarah".to_string()),
            cloud: Arc::new(Named("cloud")),
            own_voice: Some(OwnVoice {
                voice_id: "house".to_string(),
                engine: Arc::new(Named("house")),
            }),
            loaded: Default::default(),
            load: Arc::new(move |voice| {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                match voice {
                    "other" => Ok(Arc::new(Named("other")) as Arc<dyn TextToSpeech>),
                    _ => Err("missing".to_string()),
                }
            }),
        };
        // No voice of its own: the household's, which runs in the cloud here.
        assert_eq!(spoken_by(&engine, "").await, "cloud");
        assert_eq!(spoken_by(&engine, "cartesia:daniel").await, "cloud");
        assert_eq!(spoken_by(&engine, "house").await, "house");
        assert_eq!(spoken_by(&engine, "other").await, "other");
        assert_eq!(spoken_by(&engine, "other").await, "other");
        // A local voice that cannot load is never replaced by a cloud voice.
        assert_eq!(spoken_by(&engine, "broken").await, "house");
        assert_eq!(spoken_by(&engine, "broken").await, "house");
        // One load per voice: the good one and the failed one.
        assert_eq!(loads.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn concurrent_asks_load_a_voice_once() {
        let loads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = loads.clone();
        let engine = PerVoiceTextToSpeech {
            household_voice: None,
            cloud: Arc::new(Named("cloud")),
            own_voice: None,
            loaded: Default::default(),
            load: Arc::new(move |_| {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(50));
                Ok(Arc::new(Named("other")) as Arc<dyn TextToSpeech>)
            }),
        };
        let (first, second) =
            tokio::join!(spoken_by(&engine, "other"), spoken_by(&engine, "other"));
        assert_eq!((first.as_str(), second.as_str()), ("other", "other"));
        assert_eq!(loads.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
