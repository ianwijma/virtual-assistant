//! The local speech engines of the running server, built from the household's
//! speech settings and the models in `<data_dir>/models/`.
//!
//! One background task builds them: at start-up, and after each committed
//! household settings write, by any path (the admin panel, a device's sync,
//! an undo), told by the settings store's notice.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use heem_core::ports::speaker_match::SpeakerMatcher;
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream};
use heem_core::settings::{
    LOCAL_SPEECH_PROVIDER, SPEECH_TO_TEXT_PROVIDER, SPEECH_VOICE, SettingOwner,
    TEXT_TO_SPEECH_PROVIDER,
};
use heem_protocol::admin::ListedVoice;
use heem_voice::catalogue::catalogue_models;
use heem_voice::speaker::LocalSpeakerMatcher;
use heem_voice::stream::{LoudnessGate, SpeechGate};
use heem_voice::stt::LocalSpeechToText;
use heem_voice::tts::{KOKORO_VOICE_NAMES, KokoroVoice, LocalTextToSpeech};
use heem_voice::vad::SpeechDetector;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::{VoiceEngines, VoiceWiring};
use crate::admin::{Admin, SpeechEngines, VoiceLoader};
use crate::db::Database;
use crate::settings::SqliteSettingStore;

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

/// Speaks each turn with the voice the turn asks for. Engines are loaded once,
/// the first time a voice is asked for, off the async thread, and kept by voice
/// id; a voice that failed is not tried again. The household voice, and any
/// voice that cannot load, use the household engine.
struct PerVoiceTextToSpeech {
    household_voice: Option<String>,
    household: Arc<dyn TextToSpeech>,
    loaded: std::sync::Mutex<std::collections::HashMap<String, VoiceCell>>,
    load: VoiceLoadFn,
}

impl PerVoiceTextToSpeech {
    async fn engine_for(&self, voice_id: &str) -> Arc<dyn TextToSpeech> {
        if voice_id.trim().is_empty() || self.household_voice.as_deref() == Some(voice_id) {
            return self.household.clone();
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
                            "voice {voice_id} cannot load, the household voice speaks: {reason}"
                        );
                        None
                    }
                }
            })
            .await;
        loaded.clone().unwrap_or_else(|| self.household.clone())
    }
}

#[async_trait::async_trait]
impl TextToSpeech for PerVoiceTextToSpeech {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        self.engine_for(&voice.id).await.speak(voice, clauses).await
    }
}

/// The text to speech of the voice slot: it follows the turn's voice.
fn per_voice_text_to_speech(
    household: Arc<dyn TextToSpeech>,
    household_voice: Option<String>,
    models_dir: PathBuf,
) -> Arc<dyn TextToSpeech> {
    Arc::new(PerVoiceTextToSpeech {
        household_voice,
        household,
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

/// Build the engines for what is wanted, a side at a time. A side without a
/// provider has no engine. A side that cannot be built keeps what `current`
/// holds, and the reason is logged. The flag is false when a side failed.
/// Loads the models, so it blocks.
fn build_speech_engines(
    wanted: &Wanted,
    models_dir: &Path,
    current: Option<SpeechEngines>,
) -> (SpeechEngines, bool) {
    let current = current.unwrap_or_default();
    let mut complete = true;
    let is_local = |provider: &Option<String>| provider.as_deref() == Some(LOCAL_SPEECH_PROVIDER);

    let speech_to_text = if wanted.speech_to_text_provider.is_none() {
        None
    } else if is_local(&wanted.speech_to_text_provider) {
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

    let (text_to_speech, voice_id) = if wanted.text_to_speech_provider.is_none() {
        (None, None)
    } else {
        let built = if !is_local(&wanted.text_to_speech_provider) {
            Err("unknown provider".to_string())
        } else {
            match wanted
                .voice
                .as_deref()
                .filter(|voice| !voice.trim().is_empty())
            {
                None => Err("no speech voice is set".to_string()),
                Some(voice) => load_text_to_speech(models_dir, voice)
                    .map(|engine| (Arc::new(engine) as Arc<dyn TextToSpeech>, voice.to_string())),
            }
        };
        match built {
            Ok((engine, voice)) => (Some(engine), Some(voice)),
            Err(reason) => {
                tracing::warn!("text to speech stays as it was: {reason}");
                complete = false;
                (current.text_to_speech.clone(), current.voice_id.clone())
            }
        }
    };

    (
        SpeechEngines {
            text_to_speech,
            speech_to_text,
            voice_id,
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
pub fn voice_loader(models_dir: PathBuf) -> VoiceLoader {
    Arc::new(move |voice: String| {
        let models_dir = models_dir.clone();
        Box::pin(async move {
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
            let current = admin.speech_engines();
            let build_dir = models_dir.clone();
            let for_build = wanted.clone();
            match tokio::task::spawn_blocking(move || {
                build_speech_engines(&for_build, &build_dir, current)
            })
            .await
            {
                Ok((engines, complete)) => {
                    admin.set_speech_engines(engines.clone());
                    tracing::info!("the speech engines are built");
                    // The selection is complete only when the speech sides and the
                    // voice models (speaker matcher and gate) are all loaded.
                    let mut complete = complete;
                    if let Some(voice) = &voice {
                        let mut voice_ready = false;
                        if let (Some(speech_to_text), Some(text_to_speech)) =
                            (engines.speech_to_text, engines.text_to_speech)
                        {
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
                                        text_to_speech,
                                        engines.voice_id.clone(),
                                        models_dir.clone(),
                                    ),
                                    speaker_matcher: models.speaker_matcher.clone(),
                                    speech_gate: models.speech_gate.clone(),
                                });
                                voice_ready = true;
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
            household_voice: Some("house".to_string()),
            household: Arc::new(Named("house")),
            loaded: Default::default(),
            load: Arc::new(move |voice| {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                match voice {
                    "other" => Ok(Arc::new(Named("other")) as Arc<dyn TextToSpeech>),
                    _ => Err("missing".to_string()),
                }
            }),
        };
        assert_eq!(spoken_by(&engine, "house").await, "house");
        assert_eq!(spoken_by(&engine, "other").await, "other");
        assert_eq!(spoken_by(&engine, "other").await, "other");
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
            household: Arc::new(Named("house")),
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
