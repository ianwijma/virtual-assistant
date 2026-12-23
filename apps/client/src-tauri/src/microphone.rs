//! The microphone of this desktop: which input it records from. The choice is
//! kept in the device store (`chosen_microphones`) and read each time the
//! microphone opens. A new choice reopens an open microphone at once (the
//! voice is told through the listening switch). No choice, or an input that is
//! gone, means the system default.

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use heem_protocol::ids::Timestamp;
use heem_voice::audio::device::{ChosenMicrophone, input_devices};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::storage::DeviceStore;
use crate::storage::chosen_microphones::StoredMicrophone;
use crate::voice::ListeningSwitch;

/// What is chosen, and who to tell when it changes.
#[derive(Default)]
struct Held {
    chosen: Option<StoredMicrophone>,
    voice: Option<ListeningSwitch>,
}

/// The chosen input, shared between the audio input and the commands. `None`
/// is the system default.
#[derive(Clone, Default)]
pub struct MicrophoneChoice(Arc<Mutex<Held>>);

impl MicrophoneChoice {
    /// Set the choice read from the store at start.
    pub fn set(&self, chosen: Option<StoredMicrophone>) {
        if let Ok(mut held) = self.0.lock() {
            held.chosen = chosen;
        }
    }

    /// The voice to tell when the choice changes.
    pub fn attach(&self, voice: ListeningSwitch) {
        if let Ok(mut held) = self.0.lock() {
            held.voice = Some(voice);
        }
    }

    /// Change the choice and have an open microphone reopen on it.
    fn change(&self, chosen: Option<StoredMicrophone>) {
        if let Ok(mut held) = self.0.lock() {
            held.chosen = chosen;
            if let Some(voice) = &held.voice {
                voice.reopen();
            }
        }
    }

    fn current(&self) -> Option<StoredMicrophone> {
        self.0.lock().ok().and_then(|held| held.chosen.clone())
    }

    /// The source the audio input asks for the device id each time it opens.
    pub fn as_source(&self) -> ChosenMicrophone {
        let choice = self.clone();
        Arc::new(move || {
            choice
                .current()
                .map(|microphone| microphone.microphone_device_id)
        })
    }
}

/// An input as the page sees it. The id is what is chosen; the name is shown.
#[derive(Serialize)]
pub struct MicrophoneInput {
    pub microphone_device_id: String,
    pub microphone_name: String,
}

/// The inputs the system lists.
#[tauri::command]
pub fn microphone_inputs() -> Vec<MicrophoneInput> {
    input_devices()
        .into_iter()
        .map(|device| MicrophoneInput {
            microphone_device_id: device.microphone_device_id,
            microphone_name: device.microphone_name,
        })
        .collect()
}

/// The chosen input; none is the system default.
#[tauri::command]
pub fn microphone_chosen(app: AppHandle) -> Option<MicrophoneInput> {
    app.try_state::<MicrophoneChoice>()
        .and_then(|choice| choice.current())
        .map(|microphone| MicrophoneInput {
            microphone_device_id: microphone.microphone_device_id,
            microphone_name: microphone.microphone_name,
        })
}

/// Choose an input by its id. An empty id is the system default. Without a
/// voice (the fake core) nothing happens.
#[tauri::command]
pub fn microphone_choose(
    app: AppHandle,
    microphone_device_id: String,
    microphone_name: String,
) -> Result<(), String> {
    let Some(choice) = app.try_state::<MicrophoneChoice>() else {
        return Ok(());
    };
    if let Some(store) = app.try_state::<Arc<DeviceStore>>() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis() as i64);
        store
            .choose_microphone(&microphone_device_id, &microphone_name, Timestamp(now_ms))
            .map_err(|error| error.to_string())?;
    }
    choice.change(
        (!microphone_device_id.is_empty()).then_some(StoredMicrophone {
            microphone_device_id,
            microphone_name,
        }),
    );
    Ok(())
}
