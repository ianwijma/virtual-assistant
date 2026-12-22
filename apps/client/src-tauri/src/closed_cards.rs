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

/// Close the card, now.
#[tauri::command]
pub fn card_close(app: AppHandle, card_name: String) -> Result<(), String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(());
    };
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64);
    store
        .close_card(&card_name, Timestamp(now_ms))
        .map_err(|error| error.to_string())
}
