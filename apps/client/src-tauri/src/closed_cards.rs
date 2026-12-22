//! The cards a person put away on this device. A card stays closed once it is.
//! Without a device store (the fake core) no card is closed and closing does nothing.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use heem_protocol::ids::Timestamp;
use tauri::{AppHandle, Manager};

use crate::storage::DeviceStore;

/// Whether the person closed the card.
#[tauri::command]
pub fn card_closed(app: AppHandle, card_name: String) -> Result<bool, String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(false);
    };
    store
        .card_is_closed(&card_name)
        .map_err(|error| error.to_string())
}

fn now() -> Timestamp {
    Timestamp(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis() as i64),
    )
}

/// Close the card, now.
#[tauri::command]
pub fn card_close(app: AppHandle, card_name: String) -> Result<(), String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(());
    };
    store
        .close_card(&card_name, now())
        .map_err(|error| error.to_string())
}

/// The wake words whose "new wake word" card is closed.
#[tauri::command]
pub fn closed_wake_word_phrases(app: AppHandle) -> Result<Vec<String>, String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(Vec::new());
    };
    store
        .closed_wake_word_phrases()
        .map_err(|error| error.to_string())
}

/// Close the card of one new wake word, now.
#[tauri::command]
pub fn wake_word_card_close(app: AppHandle, wake_word_phrase: String) -> Result<(), String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(());
    };
    store
        .close_wake_word_card(&wake_word_phrase, now())
        .map_err(|error| error.to_string())
}
