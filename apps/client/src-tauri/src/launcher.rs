//! The launcher's Rust side: the usage of its actions (two commands on the
//! device store) and the global key that brings the window forward.
//! The launcher itself is a view of the main window.

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::storage::DeviceStore;
use crate::storage::launcher_action_uses as uses;

/// The global key that opens the launcher.
// QUESTION: no default key is recorded in the design; this is the one place to change it.
pub const LAUNCHER_OPEN_KEY: &str = "Alt+Space";

/// The event the page hears when the launcher was asked to open.
pub const LAUNCHER_OPEN_EVENT: &str = "launcher-open";

/// How much one action has been used lately.
#[derive(Clone, Debug, Serialize)]
pub struct LauncherActionScore {
    pub action_name: String,
    pub score: i64,
}

fn today() -> String {
    chrono::Local::now()
        .date_naive()
        .format("%Y-%m-%d")
        .to_string()
}

/// The score of every action used in the last 90 days. Empty without a device
/// store (the fake core).
#[tauri::command]
pub fn launcher_action_scores(app: AppHandle) -> Result<Vec<LauncherActionScore>, String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(Vec::new());
    };
    let connection = store.lock().map_err(|error| error.to_string())?;
    let scores =
        uses::launcher_action_scores(&connection, &today()).map_err(|error| error.to_string())?;
    Ok(scores
        .into_iter()
        .map(|(action_name, score)| LauncherActionScore { action_name, score })
        .collect())
}

/// Count one more use of the action today.
#[tauri::command]
pub fn launcher_action_used(app: AppHandle, action_name: String) -> Result<(), String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(());
    };
    let connection = store.lock().map_err(|error| error.to_string())?;
    uses::record_launcher_action_use(&connection, &action_name, &today())
        .map_err(|error| error.to_string())
}

/// Register the global key. A failure is logged and does not stop the app.
pub fn register_launcher_key(app: &AppHandle) {
    let result = app
        .global_shortcut()
        .on_shortcut(LAUNCHER_OPEN_KEY, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                bring_launcher_forward(app);
            }
        });
    if let Err(error) = result {
        eprintln!("heem: could not register the launcher key {LAUNCHER_OPEN_KEY}: {error}");
    }
}

/// Put the main window on the monitor that holds the pointer, show it, focus
/// it, and tell the page to open the launcher.
fn bring_launcher_forward(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if let Ok(pointer) = app.cursor_position()
        && let Ok(Some(monitor)) = app.monitor_from_point(pointer.x, pointer.y)
        && let Ok(size) = window.outer_size()
    {
        let area = monitor.work_area();
        let x = area.position.x + (area.size.width as i32 - size.width as i32) / 2;
        let y = area.position.y + (area.size.height as i32 - size.height as i32) / 2;
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    if let Err(error) = app.emit(LAUNCHER_OPEN_EVENT, ()) {
        eprintln!("heem: could not tell the page to open the launcher: {error}");
    }
}
