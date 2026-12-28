//! The launcher's Rust side: the usage of its actions (two commands on the
//! device store) and bringing its window forward.
//! The launcher is a window of its own, made hidden at start; its global key
//! (`command_keys`) shows it, and Esc or a lost focus hides it.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};

use crate::storage::DeviceStore;
use crate::storage::launcher_action_uses as uses;

/// The event the page hears when the launcher was asked to open.
pub const LAUNCHER_OPEN_EVENT: &str = "launcher-open";

/// The event the page hears when the launcher window lost the focus.
pub const LAUNCHER_FOCUS_LOST_EVENT: &str = "launcher-focus-lost";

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
/// store (the fake core), and once home has removed the device: how often each
/// was used is the last person's.
#[tauri::command]
pub fn launcher_action_scores(app: AppHandle) -> Result<Vec<LauncherActionScore>, String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(Vec::new());
    };
    if home_removed_device(&store)? {
        return Ok(Vec::new());
    }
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
    if home_removed_device(&store)? {
        return Ok(());
    }
    let connection = store.lock().map_err(|error| error.to_string())?;
    uses::record_launcher_action_use(&connection, &action_name, &today())
        .map_err(|error| error.to_string())
}

fn home_removed_device(store: &DeviceStore) -> Result<bool, String> {
    store
        .home_removed_device()
        .map_err(|error| error.to_string())
}

/// The label of the launcher's own window.
pub const LAUNCHER_WINDOW: &str = "launcher";

/// The label of the main window.
const MAIN_WINDOW: &str = "main";

/// The page of a main window made again by the launcher: the shared screens,
/// not the set-up.
const MAIN_PAGE: &str = "index.html?view=main";
/// The main window's page, opened on the settings.
const SETTINGS_PAGE: &str = "index.html?view=settings";

/// The page of the launcher window: the same bundle as the main window.
const LAUNCHER_PAGE: &str = "index.html?window=launcher";

/// The narrow size of the launcher window, in logical pixels: the 440 px of the
/// approved launcher pages, and a height for the search line with its chips
/// (about 96), the list (360, about eight rows) and the foot (about 44).
// The wide size is not drawn on any approved page yet, so it has no constant.
pub const LAUNCHER_NARROW_SIZE: (f64, f64) = (440.0, 500.0);

/// The smallest a person can make the launcher window: the chips, a few rows
/// and the foot still fit.
const LAUNCHER_LEAST: (f64, f64) = (360.0, 320.0);

/// What the launcher asks of the main window.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum LauncherCommand {
    OpenArea { area_key: String },
    OpenSettings,
}

/// The event the main window hears when the launcher hands it a command.
pub const LAUNCHER_COMMAND_EVENT: &str = "launcher-command";

/// Create the launcher window, hidden, so its page listens from the start and
/// misses no notification.
pub fn create_launcher_window(app: &mut tauri::App) -> tauri::Result<()> {
    let (width, height) = LAUNCHER_NARROW_SIZE;
    let window =
        WebviewWindowBuilder::new(app, LAUNCHER_WINDOW, WebviewUrl::App(LAUNCHER_PAGE.into()))
            .title("Heem launcher")
            .inner_size(LAUNCHER_LEAST.0, LAUNCHER_LEAST.1)
            .min_inner_size(LAUNCHER_LEAST.0, LAUNCHER_LEAST.1)
            .visible(false)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .build()?;
    // The page cannot get smaller than the window was built, so it is built
    // small and grown here.
    window.set_size(LogicalSize::new(width, height))?;
    // Losing the focus closes the launcher: the page decides (the settings with
    // unsaved changes ask first) and calls `launcher_hide`.
    let lost = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event
            && !edge_is_dragged(&lost)
            && let Err(error) =
                lost.app_handle()
                    .emit_to(LAUNCHER_WINDOW, LAUNCHER_FOCUS_LOST_EVENT, ())
        {
            eprintln!("heem: could not tell the page the launcher lost the focus: {error}");
            let _ = lost.hide();
        }
    });
    Ok(())
}

/// Whether a person drags an edge of the window now. Some window managers
/// (Openbox) take the keyboard for that, which looks like a lost focus.
#[cfg(target_os = "linux")]
fn edge_is_dragged(window: &tauri::WebviewWindow) -> bool {
    use gtk::gdk::ModifierType;
    use gtk::prelude::*;

    /// How near to its edge the window takes a press as a drag, with room for
    /// what the pointer moved since.
    const NEAR: i32 = 12;

    let Some(surface) = window.gtk_window().ok().and_then(|window| window.window()) else {
        return false;
    };
    let Some(pointer) = surface
        .display()
        .default_seat()
        .and_then(|seat| seat.pointer())
    else {
        return false;
    };
    let (_, x, y, held) = surface.device_position(&pointer);
    let near = |place: i32, length: i32| place.abs() <= NEAR || (place - length).abs() <= NEAR;
    let along = |place: i32, length: i32| (-NEAR..=length + NEAR).contains(&place);
    let (width, height) = (surface.width(), surface.height());
    held.contains(ModifierType::BUTTON1_MASK)
        && along(x, width)
        && along(y, height)
        && (near(x, width) || near(y, height))
}

#[cfg(not(target_os = "linux"))]
fn edge_is_dragged(_window: &tauri::WebviewWindow) -> bool {
    false
}

/// Hide the launcher: Esc at the top level of its page.
#[tauri::command]
pub fn launcher_hide(app: AppHandle) {
    if let Some(window) = app.get_webview_window(LAUNCHER_WINDOW) {
        let _ = window.hide();
    }
}

/// Hide the launcher, bring the main window forward and give it the command.
#[tauri::command]
pub fn launcher_hand_over(app: AppHandle, command: LauncherCommand) -> Result<(), String> {
    launcher_hide(app.clone());
    if app.get_webview_window(MAIN_WINDOW).is_none() {
        // Closed with X: make it again. Its page is not listening yet, so the
        // command goes in its address.
        // Before the set-up is done (no kept sign-in) it opens the plain page,
        // so the pairing is not skipped.
        let signed_in = app
            .try_state::<Arc<DeviceStore>>()
            .is_some_and(|store| store.kept_now().ok().flatten().is_some());
        let page = if signed_in {
            main_page_for(&command)
        } else {
            crate::page()
        };
        crate::build_main_window(&app, &page).map_err(|error| error.to_string())?;
        return Ok(());
    }
    bring_main_window_forward(&app);
    app.emit_to(MAIN_WINDOW, LAUNCHER_COMMAND_EVENT, command)
        .map_err(|error| error.to_string())
}

/// Bring the main window forward, or make it when there is none.
pub(crate) fn bring_main_window_forward(app: &AppHandle) {
    let Some(main) = app.get_webview_window(MAIN_WINDOW) else {
        if let Err(error) = crate::build_main_window(app, &crate::page()) {
            eprintln!("heem: could not open the main window: {error}");
        }
        return;
    };
    let _ = main.unminimize();
    let _ = main.show();
    let _ = main.set_focus();
}

/// The page of a main window made again, opened where the command asks.
fn main_page_for(command: &LauncherCommand) -> String {
    match command {
        // The page reads `?view=settings` at start and opens the settings.
        LauncherCommand::OpenSettings => SETTINGS_PAGE.to_owned(),
        // Area keys are plain words; anything else opens the shared screens.
        LauncherCommand::OpenArea { area_key }
            if area_key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') =>
        {
            format!("{MAIN_PAGE}&area={area_key}")
        }
        LauncherCommand::OpenArea { .. } => MAIN_PAGE.to_owned(),
    }
}

/// Show the launcher centred on the monitor that holds the pointer, focus it,
/// and tell its page it opened. Already in front: hide it instead.
pub(crate) fn bring_launcher_forward(app: &AppHandle) {
    bring_launcher_forward_with(app, None);
}

/// As [`bring_launcher_forward`], with the activation token the portal gave for
/// the key press: a Wayland desktop only lets the window take focus with it.
pub(crate) fn bring_launcher_forward_with(app: &AppHandle, activation_token: Option<&str>) {
    let Some(window) = app.get_webview_window(LAUNCHER_WINDOW) else {
        return;
    };
    if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) {
        let _ = window.hide();
        return;
    }
    // Placed before and after it is shown: a window manager may place a
    // window itself when it is mapped, and ignore a position set while it
    // was hidden.
    let centre = |window: &tauri::WebviewWindow| {
        if let Ok(pointer) = app.cursor_position()
            && let Ok(Some(monitor)) = app.monitor_from_point(pointer.x, pointer.y)
            && let Ok(size) = window.outer_size()
        {
            let area = monitor.work_area();
            let x = area.position.x + (area.size.width as i32 - size.width as i32) / 2;
            let y = area.position.y + (area.size.height as i32 - size.height as i32) / 2;
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
    };
    centre(&window);
    #[cfg(target_os = "linux")]
    if let Some(token) = activation_token {
        // GTK uses the startup id as the activation token when it presents the
        // window. Queued on the main thread before the show and focus below.
        let (token, target) = (token.to_owned(), window.clone());
        let _ = window.run_on_main_thread(move || {
            if let Ok(gtk_window) = target.gtk_window() {
                gtk::prelude::GtkWindowExt::set_startup_id(&gtk_window, &token);
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = activation_token;
    let _ = window.show();
    centre(&window);
    let _ = window.set_focus();
    if let Err(error) = app.emit_to(LAUNCHER_WINDOW, LAUNCHER_OPEN_EVENT, ()) {
        eprintln!("heem: could not tell the page to open the launcher: {error}");
    }
}

/// Give the launcher window the size of its open view (logical pixels), centred
/// on the screen it is on. The position is worked out from the new size, since
/// the window reports its old size until the window manager has applied it.
#[tauri::command]
pub fn launcher_set_size(app: AppHandle, width: f64, height: f64) {
    let Some(window) = app.get_webview_window(LAUNCHER_WINDOW) else {
        return;
    };
    let size = LogicalSize::new(width, height);
    let _ = window.set_size(size);
    if let Ok(Some(monitor)) = window.current_monitor() {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let x = area.position.x + (area.size.width as i32 - (width * scale) as i32) / 2;
        let y = area.position.y + (area.size.height as i32 - (height * scale) as i32) / 2;
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_main_window_made_again_for_open_settings_opens_the_settings() {
        assert!(main_page_for(&LauncherCommand::OpenSettings).contains("view=settings"));
    }
}
