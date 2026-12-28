//! The launcher's Rust side: the usage of its actions (two commands on the
//! device store) and bringing its window forward.
//! The launcher is a window of its own, made hidden at start; its global key
//! (`command_keys`) shows it, and Esc or a lost focus hides it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};

use crate::assistant_window::ASSISTANT_WINDOW;
use crate::card_window::{CARDS_APART_SCRIPT, CARDS_WINDOW};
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

/// The event the page hears before the app gives the launcher window a size, so
/// it can tell that size from one a person gave.
const LAUNCHER_SIZING_EVENT: &str = "launcher-sizing";

/// The size the launcher is to have, in logical pixels: the one of its view, or
/// the one a person gave it. On a small screen the window itself is smaller.
struct WantedSize(Mutex<(f64, f64)>);

/// The size that fits on a screen with this room.
fn fitted(wanted: (f64, f64), room: (f64, f64)) -> (f64, f64) {
    (wanted.0.min(room.0), wanted.1.min(room.1))
}

/// Give the window the wanted size, as far as it fits on this screen, in its
/// middle. The position is worked out from that size, since the window reports
/// its old one until the window manager has applied it.
fn place(window: &tauri::WebviewWindow, monitor: &Monitor) {
    let app = window.app_handle();
    let wanted = *app
        .state::<WantedSize>()
        .0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let room = area.size.to_logical::<f64>(scale);
    let (width, height) = fitted(wanted, (room.width, room.height));
    give_size(window, width, height);
    let x = area.position.x + (area.size.width as i32 - (width * scale) as i32) / 2;
    let y = area.position.y + (area.size.height as i32 - (height * scale) as i32) / 2;
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

/// Size the window, and tell its page before it.
fn give_size(window: &tauri::WebviewWindow, width: f64, height: f64) {
    let size = LogicalSize::new(width, height);
    if let Err(error) = window.emit_to(LAUNCHER_WINDOW, LAUNCHER_SIZING_EVENT, size) {
        eprintln!("heem: could not tell the page the launcher's size: {error}");
    }
    let _ = window.set_size(size);
}

/// What a part of the app asks to open.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum LauncherCommand {
    /// An area: in the launcher, or in the main window where that has them.
    OpenArea {
        area_key: String,
    },
    OpenSettings,
}

/// The event the launcher or the main window hears when it gets a command.
pub const LAUNCHER_COMMAND_EVENT: &str = "launcher-command";

/// Tells the pages of the main window and the launcher that the launcher has
/// the areas: after the set-up the main window is only the settings.
pub const AREAS_IN_LAUNCHER_SCRIPT: &str = "window.__HEEM_AREAS_IN_LAUNCHER__ = true;";

/// Whether the launcher has every area, as on a person's own computer. The main
/// window is then the set-up, and after it the window of the settings.
///
/// Not where the cards or the assistant have no window of their own, such as
/// GNOME on Wayland without the extension: there the main window stays as it
/// is, or its cards would show nowhere. Nor with the fake core.
pub fn has_the_areas(manager: &impl Manager<tauri::Wry>) -> bool {
    manager.get_webview_window(LAUNCHER_WINDOW).is_some() && may_have_the_areas(manager)
}

/// As [`has_the_areas`], for a launcher that is made now.
fn may_have_the_areas(manager: &impl Manager<tauri::Wry>) -> bool {
    manager.try_state::<Arc<DeviceStore>>().is_some()
        && [CARDS_WINDOW, ASSISTANT_WINDOW]
            .iter()
            .all(|label| manager.get_webview_window(label).is_some())
}

/// Whether the launcher has the areas and somebody has set the app up, so that
/// opening the app opens the launcher.
pub fn stands_for_the_app(manager: &impl Manager<tauri::Wry>) -> bool {
    has_the_areas(manager)
        && a_person_is_signed_in(manager)
        && manager
            .try_state::<Arc<DeviceStore>>()
            .is_some_and(|store| !crate::voice_step_is_left(&store))
}

fn a_person_is_signed_in(manager: &impl Manager<tauri::Wry>) -> bool {
    manager
        .try_state::<Arc<DeviceStore>>()
        .is_some_and(|store| store.signed_in_person().ok().flatten().is_some())
}

/// Create the launcher window, hidden, so its page listens from the start and
/// misses no notification.
pub fn create_launcher_window(app: &mut tauri::App) -> tauri::Result<()> {
    let (width, height) = LAUNCHER_NARROW_SIZE;
    app.manage(WantedSize(Mutex::new((width, height))));
    let scripts = if may_have_the_areas(app) {
        // Its Timers area says when the person has a ringing timer in sight.
        format!("{AREAS_IN_LAUNCHER_SCRIPT}{CARDS_APART_SCRIPT}")
    } else {
        String::new()
    };
    let window =
        WebviewWindowBuilder::new(app, LAUNCHER_WINDOW, WebviewUrl::App(LAUNCHER_PAGE.into()))
            .initialization_script(scripts)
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
    // Losing the focus closes the launcher: the page hears it and calls
    // `launcher_hide`.
    app.manage(LostFocus(AtomicBool::new(false)));
    let lost = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(focused) = event {
            lost.state::<LostFocus>()
                .0
                .store(!focused, Ordering::Relaxed);
            if *focused {
                return;
            }
            #[cfg(target_os = "linux")]
            if edge_is_dragged(&lost) {
                look_again_after_drag(&lost);
                return;
            }
            tell_focus_lost(&lost);
        }
    });
    #[cfg(target_os = "linux")]
    if crate::card_window::display_is_x11() {
        take_keyboard_when_mapped(&window)?;
    }
    Ok(())
}

/// Ask for the keyboard each time the window is on the screen. Tao drops
/// `set_focus` on a window that is not mapped yet, as at the start of the app, and
/// not every window manager gives a new window the keyboard by itself.
#[cfg(target_os = "linux")]
fn take_keyboard_when_mapped(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    use gtk::prelude::*;

    window.gtk_window()?.connect_map_event(|shown, _| {
        shown.present_with_time(gtk::gdk::ffi::GDK_CURRENT_TIME as u32);
        gtk::glib::Propagation::Proceed
    });
    Ok(())
}

/// Whether the launcher had the focus and lost it.
pub struct LostFocus(AtomicBool);

/// The launcher's page hears from now on when the window loses the focus. At
/// the start of the app the window is there before its page: a click elsewhere
/// in that moment closes it now.
#[tauri::command]
pub fn launcher_page_listens(app: AppHandle, lost: tauri::State<'_, LostFocus>) {
    if lost.0.load(Ordering::Relaxed) {
        launcher_hide(app);
    }
}

fn tell_focus_lost(window: &tauri::WebviewWindow) {
    if let Err(error) = window.emit_to(LAUNCHER_WINDOW, LAUNCHER_FOCUS_LOST_EVENT, ()) {
        eprintln!("heem: could not tell the page the launcher lost the focus: {error}");
        let _ = window.hide();
    }
}

/// The focus went while an edge seemed to be dragged. It may also have been a
/// click on another window, just beside this one: once the button is up, or
/// after half a minute, a launcher without the focus closes after all.
#[cfg(target_os = "linux")]
fn look_again_after_drag(window: &tauri::WebviewWindow) {
    use std::time::Duration;

    use gtk::glib::{ControlFlow, timeout_add_local, timeout_add_local_once};

    const LOOK_EVERY: Duration = Duration::from_millis(50);
    /// The window manager gives the focus back a moment after the drag.
    const FOCUS_RETURNS_IN: Duration = Duration::from_millis(200);

    let window = window.clone();
    let mut looks_left = 600;
    timeout_add_local(LOOK_EVERY, move || {
        looks_left -= 1;
        if looks_left > 0 && held_pointer(&window).is_some() {
            return ControlFlow::Continue;
        }
        let window = window.clone();
        timeout_add_local_once(FOCUS_RETURNS_IN, move || {
            if window.is_visible().unwrap_or(false) && !window.is_focused().unwrap_or(false) {
                tell_focus_lost(&window);
            }
        });
        ControlFlow::Break
    });
}

/// Whether a person may drag an edge of the window now: the button is down near
/// it. Some window managers (Openbox) take the keyboard for a drag, which looks
/// like a lost focus.
#[cfg(target_os = "linux")]
fn edge_is_dragged(window: &tauri::WebviewWindow) -> bool {
    /// How near to its edge the window takes a press as a drag, with room for
    /// what the pointer moved since.
    const NEAR: i32 = 12;

    let Some((surface, x, y)) = held_pointer(window) else {
        return false;
    };
    let near = |place: i32, length: i32| place.abs() <= NEAR || (place - length).abs() <= NEAR;
    let along = |place: i32, length: i32| (-NEAR..=length + NEAR).contains(&place);
    let (width, height) = (surface.width(), surface.height());
    along(x, width) && along(y, height) && (near(x, width) || near(y, height))
}

/// Where the pointer is in the window, wherever that is, while its button is
/// down.
#[cfg(target_os = "linux")]
fn held_pointer(window: &tauri::WebviewWindow) -> Option<(gtk::gdk::Window, i32, i32)> {
    use gtk::prelude::*;

    let surface = window.gtk_window().ok()?.window()?;
    let pointer = surface.display().default_seat()?.pointer()?;
    let (_, x, y, held) = surface.device_position(&pointer);
    held.contains(gtk::gdk::ModifierType::BUTTON1_MASK)
        .then_some((surface, x, y))
}

/// Hide the launcher: Esc at the top level of its page.
#[tauri::command]
pub fn launcher_hide(app: AppHandle) {
    if let Some(window) = app.get_webview_window(LAUNCHER_WINDOW) {
        let _ = window.hide();
    }
}

/// Open what the command asks for: an area in the launcher where that has them.
/// Everything else hides the launcher, brings the main window forward and gives
/// it the command.
#[tauri::command]
pub fn launcher_hand_over(app: AppHandle, command: LauncherCommand) -> Result<(), String> {
    let has_areas = has_the_areas(&app);
    let opens_area = matches!(command, LauncherCommand::OpenArea { .. });
    // Also with the voice step of the set-up left: a timer rings all the same.
    if opens_area && has_areas && a_person_is_signed_in(&app) {
        show_launcher(&app, None);
        return app
            .emit_to(LAUNCHER_WINDOW, LAUNCHER_COMMAND_EVENT, command)
            .map_err(|error| error.to_string());
    }
    launcher_hide(app.clone());
    if app.get_webview_window(MAIN_WINDOW).is_none() {
        // Closed with X: make it again. Its page is not listening yet, so the
        // command goes in its address.
        // Before the set-up is done (no kept sign-in) it opens the plain page,
        // so the pairing is not skipped. So it does for an area that this window
        // does not have.
        let signed_in = app
            .try_state::<Arc<DeviceStore>>()
            .is_some_and(|store| store.kept_now().ok().flatten().is_some());
        let page = if signed_in && !(opens_area && has_areas) {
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

/// The set-up is over: the launcher opens in place of its window. Not on a
/// computer that became a household one: that starts again without a launcher.
#[tauri::command]
pub fn launcher_after_set_up(app: AppHandle) {
    if !a_person_is_signed_in(&app) || !has_the_areas(&app) {
        return;
    }
    show_launcher(&app, None);
    if let Some(main) = app.get_webview_window(MAIN_WINDOW)
        && let Err(error) = main.destroy()
    {
        eprintln!("heem: could not close the window of the set-up: {error}");
    }
}

/// The page of the main window closes its own window, once it asked about what is
/// not saved. `is_busy`: it still has something to finish, such as a sign-out, so
/// the window only goes out of sight.
#[tauri::command]
pub fn main_window_close(window: tauri::WebviewWindow, is_busy: bool) -> Result<(), String> {
    if window.label() != MAIN_WINDOW {
        return Err("Only the main window closes itself.".to_owned());
    }
    let closed = if is_busy {
        window.hide()
    } else {
        window.destroy()
    };
    closed.map_err(|error| error.to_string())
}

/// What the main window still had to finish when it went out of sight did not
/// work: it comes back, so the person sees that.
#[tauri::command]
pub fn main_window_show_again(window: tauri::WebviewWindow) {
    if window.label() == MAIN_WINDOW {
        bring_main_window_forward(window.app_handle());
    }
}

/// The page of the main window went to the settings, or away from them: the
/// window is named after what it shows.
#[tauri::command]
pub fn main_window_shows(window: tauri::WebviewWindow, settings: bool) {
    if window.label() == MAIN_WINDOW {
        let _ = window.set_title(main_window_title(settings));
    }
}

/// The title of the main window, with the settings in it or anything else.
pub(crate) fn main_window_title(settings: bool) -> &'static str {
    if settings { "Heem settings" } else { "Heem" }
}

/// The person started the app again, such as with its icon: the launcher, or
/// the main window while the set-up is not done and where that has the areas.
pub(crate) fn bring_app_forward(app: &AppHandle, activation_token: Option<&str>) {
    if stands_for_the_app(app) {
        show_launcher(app, activation_token);
    } else {
        bring_main_window_forward(app);
    }
}

/// Bring the main window forward, or make it when there is none.
fn bring_main_window_forward(app: &AppHandle) {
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
    let in_front = app
        .get_webview_window(LAUNCHER_WINDOW)
        .is_some_and(|window| {
            window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false)
        });
    if in_front {
        launcher_hide(app.clone());
    } else {
        show_launcher(app, activation_token);
    }
}

/// As [`bring_launcher_forward_with`], and one that is in front already stays.
pub(crate) fn show_launcher(app: &AppHandle, activation_token: Option<&str>) {
    let Some(window) = app.get_webview_window(LAUNCHER_WINDOW) else {
        return;
    };
    // Placed before and after it is shown: a window manager may place a
    // window itself when it is mapped, and ignore a position set while it
    // was hidden.
    let centre = |window: &tauri::WebviewWindow| {
        if let Ok(pointer) = app.cursor_position()
            && let Ok(Some(monitor)) = app.monitor_from_point(pointer.x, pointer.y)
        {
            place(window, &monitor);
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
/// on the screen it is on.
#[tauri::command]
pub fn launcher_set_size(app: AppHandle, width: f64, height: f64) {
    let Some(window) = app.get_webview_window(LAUNCHER_WINDOW) else {
        return;
    };
    launcher_keep_size(app, width, height);
    match window.current_monitor() {
        Ok(Some(monitor)) => place(&window, &monitor),
        _ => give_size(&window, width, height),
    }
}

/// A person gave the launcher window this size: it opens with it again.
#[tauri::command]
pub fn launcher_keep_size(app: AppHandle, width: f64, height: f64) {
    if let Some(wanted) = app.try_state::<WantedSize>() {
        *wanted
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = (width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_larger_than_the_screen_is_made_to_fit() {
        assert_eq!(fitted((930.0, 460.0), (800.0, 570.0)), (800.0, 460.0));
        assert_eq!(fitted((440.0, 500.0), (1280.0, 770.0)), (440.0, 500.0));
    }

    #[test]
    fn a_main_window_made_again_for_open_settings_opens_the_settings() {
        assert!(main_page_for(&LauncherCommand::OpenSettings).contains("view=settings"));
    }
}
