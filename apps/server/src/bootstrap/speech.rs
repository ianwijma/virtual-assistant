//! The local speech engines of the running server, built from the household's
//! speech settings and the models in `<data_dir>/models/`.
//!
//! One background task builds them: at start-up, when a household speech
//! setting is saved (the admin wakes it), and every minute, so that a change
//! that did not pass the admin (device sync, an undo) is picked up too.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use heem_core::ports::text_to_speech::TextToSpeech;
use heem_core::settings::{
    LOCAL_SPEECH_PROVIDER, SPEECH_TO_TEXT_PROVIDER, SPEECH_VOICE, SettingOwner,
    TEXT_TO_SPEECH_PROVIDER,
};
use heem_voice::stt::LocalSpeechToText;
use heem_voice::tts::{KokoroVoice, LocalTextToSpeech};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::admin::{Admin, SpeechEngines, VoiceLoader};
use crate::db::Database;
use crate::settings::SqliteSettingStore;

/// How often the speech settings are compared with what is loaded.
const SPEECH_TICK: Duration = Duration::from_secs(60);

/// The folder with the speech models.
pub fn models_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("models")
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

fn load_speech_to_text(models_dir: &Path) -> Result<LocalSpeechToText, String> {
    LocalSpeechToText::new(
        &models_dir.join("sherpa-onnx-moonshine-tiny-en-int8"),
        &models_dir.join("silero_vad.onnx"),
    )
    .map_err(|error| format!("cannot load the speech to text models: {}", error.message))
}

/// Build the engines for what is wanted, a side at a time. A side without a
/// provider has no engine. A side that cannot be built keeps what `current`
/// holds, and the reason is logged. Loads the models, so it blocks.
fn build_speech_engines(
    wanted: &Wanted,
    models_dir: &Path,
    current: Option<SpeechEngines>,
) -> SpeechEngines {
    let current = current.unwrap_or_default();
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
                current.speech_to_text.clone()
            }
        }
    } else {
        tracing::warn!("speech to text stays as it was: unknown provider");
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
                (current.text_to_speech.clone(), current.voice_id.clone())
            }
        }
    };

    SpeechEngines {
        text_to_speech,
        speech_to_text,
        voice_id,
    }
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
/// settings. The first tick is the start-up build. Settings are compared with
/// those of the last attempt, also a failed one, so a model that cannot load is
/// not loaded again every minute. One build runs at a time; `wake` signals
/// that coalesce into one.
pub fn spawn_speech_engine_reloads(
    database: Database,
    admin: Arc<Admin>,
    models_dir: PathBuf,
    wake: Arc<Notify>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let settings = SqliteSettingStore::new(database);
        let mut interval = tokio::time::interval(SPEECH_TICK);
        let mut attempted: Option<Wanted> = None;
        loop {
            tokio::select! {
                _ = wake.notified() => {}
                _ = interval.tick() => {}
            }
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
            let models_dir = models_dir.clone();
            let for_build = wanted.clone();
            match tokio::task::spawn_blocking(move || {
                build_speech_engines(&for_build, &models_dir, current)
            })
            .await
            {
                Ok(engines) => {
                    admin.set_speech_engines(engines);
                    tracing::info!("the speech engines are built");
                }
                Err(error) => tracing::warn!("no speech engine: {error}"),
            }
            attempted = Some(wanted);
        }
    })
}
