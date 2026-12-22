//! The microphone of this desktop: which input it records from. The choice is
//! kept in the device store (`chosen_microphones`) and read each time the
//! microphone opens, so a new choice takes effect the next time it opens (the
//! next start of listening or of a take), not in a stream already open. No
//! choice, or an input that is gone, means the system default.

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use heem_protocol::ids::Timestamp;
use heem_voice::audio::device::{ChosenMicrophone, input_device_names};
use tauri::{AppHandle, Manager};

use crate::storage::DeviceStore;

/// The name of the chosen input, shared between the audio input and the
/// commands. `None` is the system default.
#[derive(Clone, Default)]
pub struct MicrophoneChoice(Arc<Mutex<Option<String>>>);

impl MicrophoneChoice {
    pub fn set(&self, microphone_name: Option<String>) {
        if let Ok(mut held) = self.0.lock() {
            *held = microphone_name;
        }
    }

    fn current(&self) -> Option<String> {
        self.0.lock().ok().and_then(|held| held.clone())
    }

    /// The source the audio input asks for the name each time it opens.
    pub fn as_source(&self) -> ChosenMicrophone {
        let choice = self.clone();
        Arc::new(move || choice.current())
    }
}

/// The names of the inputs the system lists.
#[tauri::command]
pub fn microphone_inputs() -> Vec<String> {
    input_device_names()
}

/// The chosen input's name; empty is the system default.
#[tauri::command]
pub fn microphone_chosen(app: AppHandle) -> String {
    app.try_state::<MicrophoneChoice>()
        .and_then(|choice| choice.current())
        .unwrap_or_default()
}

/// Choose an input by name. An empty name is the system default. Without a
/// voice (the fake core) nothing happens.
#[tauri::command]
pub fn microphone_choose(app: AppHandle, microphone_name: String) -> Result<(), String> {
    let Some(choice) = app.try_state::<MicrophoneChoice>() else {
        return Ok(());
    };
    if let Some(store) = app.try_state::<Arc<DeviceStore>>() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis() as i64);
        store
            .choose_microphone(&microphone_name, Timestamp(now_ms))
            .map_err(|error| error.to_string())?;
    }
    choice.set((!microphone_name.is_empty()).then_some(microphone_name));
    Ok(())
}
