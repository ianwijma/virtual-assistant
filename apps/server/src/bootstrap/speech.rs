//! The local speech engines of the running server, built from the household's
//! speech settings and the models in `<data_dir>/models/`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use heem_core::settings::{
    LOCAL_SPEECH_PROVIDER, SPEECH_TO_TEXT_PROVIDER, SPEECH_VOICE, SettingOwner,
    TEXT_TO_SPEECH_PROVIDER,
};
use heem_voice::stt::LocalSpeechToText;
use heem_voice::tts::{KokoroVoice, LocalTextToSpeech};

use crate::admin::{Admin, SpeechEngines};
use crate::db::Database;
use crate::settings::SqliteSettingStore;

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

/// A missing provider counts as the local one, the only one there is.
fn check_provider(settings: &SqliteSettingStore, key: &str, side: &str) -> Result<(), String> {
    match household_text(settings, key)? {
        None => Ok(()),
        Some(provider) if provider == LOCAL_SPEECH_PROVIDER => Ok(()),
        Some(provider) => Err(format!("unknown {side} provider {provider}")),
    }
}

/// Build the engines from the household settings. Loads the models, so it blocks.
pub fn build_speech_engines(
    settings: &SqliteSettingStore,
    models_dir: &Path,
) -> Result<SpeechEngines, String> {
    check_provider(settings, SPEECH_TO_TEXT_PROVIDER, "speech to text")?;
    check_provider(settings, TEXT_TO_SPEECH_PROVIDER, "text to speech")?;
    let voice = household_text(settings, SPEECH_VOICE)?
        .filter(|voice| !voice.trim().is_empty())
        .ok_or_else(|| "no speech voice is set".to_string())?;

    let speech_to_text = LocalSpeechToText::new(
        &models_dir.join("sherpa-onnx-moonshine-tiny-en-int8"),
        &models_dir.join("silero_vad.onnx"),
    )
    .map_err(|error| format!("cannot load the speech to text models: {}", error.message))?;

    let text_to_speech = if let Some(speaker) = voice.strip_prefix("kokoro:") {
        let kokoro = KokoroVoice::load(&models_dir.join("kokoro-en-v0_19"), speaker)
            .map_err(|error| format!("cannot load the kokoro voice: {}", error.message))?;
        LocalTextToSpeech::with_kokoro(kokoro)
    } else {
        if voice.contains('/') || voice.contains('\\') || voice.contains("..") {
            return Err(format!("{voice} is not a voice file name"));
        }
        LocalTextToSpeech::new(&models_dir.join("piper").join(format!("{voice}.onnx")))
            .map_err(|error| format!("cannot load the piper voice: {}", error.message))?
    };

    Ok(SpeechEngines {
        text_to_speech: Arc::new(text_to_speech),
        speech_to_text: Arc::new(speech_to_text),
    })
}

/// Build the engines and hand them to the admin handlers. When that fails the
/// engines the admin already holds stay, and the reason is logged.
pub async fn load_speech_engines(database: Database, admin: Arc<Admin>, models_dir: PathBuf) {
    let built = tokio::task::spawn_blocking(move || {
        build_speech_engines(&SqliteSettingStore::new(database), &models_dir)
    })
    .await;
    match built {
        Ok(Ok(engines)) => {
            admin.set_speech_engines(engines);
            tracing::info!("the speech engines are loaded");
        }
        Ok(Err(reason)) => tracing::warn!("no speech engine: {reason}"),
        Err(error) => tracing::warn!("no speech engine: {error}"),
    }
}
