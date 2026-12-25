//! The window of the notification cards: at the top right of the screen as long
//! as the app runs, also when the main window is closed (decision 2004). It
//! holds the whole stack of cards, never takes the keyboard focus, and lets
//! every click through except on the cards.
//!
//! The page (`apps/client/src/notifications/CardsRoot.tsx`) decides which cards
//! there are and asks for the size it needs. This side places the window, keeps
//! it hidden while the computer is locked, and says whether the person sees the
//! Timers area.
//!
//! On X11 the app places the window itself. On Wayland it is a layer surface
//! (`layer_shell`). Where neither works, such as GNOME on Wayland, there is no
//! such window and the main window draws the cards.

#[cfg(target_os = "linux")]
mod layer_shell;

use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::storage::DeviceStore;

/// The label of the window of the cards.
pub const CARDS_WINDOW: &str = "cards";

/// The page of the window: the same bundle as the main window.
const CARDS_PAGE: &str = "index.html?window=cards";

/// The event the page of the cards hears when [`CardSurroundings`] changed.
const SURROUNDINGS_EVENT: &str = "card-surroundings";

/// The size the window is built with, in logical pixels: one card with the
/// room around it. The page cannot get smaller than this.
const BUILT_SIZE: (f64, f64) = (372.0, 120.0);

/// The room around the cards inside the window, in logical pixels: the
/// distance to the edge of the screen, and the place of the shadow.
const ROOM: f64 = 16.0;
/// The room below the cards, where the shadow falls.
const ROOM_BELOW: f64 = 32.0;

/// Tells the main window's page that the cards have a window of their own.
pub const CARDS_APART_SCRIPT: &str = "window.__HEEM_CARDS_APART__ = true;";

/// What decides beside the cards themselves whether they show. In memory only:
/// it is read or said again at each start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CardSurroundings {
    /// The computer is locked: no card shows, and none times out.
    pub locked: bool,
    /// The person has the Timers area in front of them, where a ringing timer
    /// shows already.
    pub timers_in_sight: bool,
}

/// The surroundings, in the app's state.
#[derive(Default)]
pub struct Surroundings(Mutex<CardSurroundings>);

impl Surroundings {
    fn lock(&self) -> MutexGuard<'_, CardSurroundings> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Create the window, hidden, so its page listens from the start. Call it
/// before the main window is made: the main window draws the cards itself when
/// this one does not exist.
pub fn create(app: &tauri::App) {
    if !can_be_placed() {
        eprintln!(
            "heem: this desktop lets no app place a window, so the main window has the cards"
        );
        return;
    }
    if let Err(error) = build(app) {
        eprintln!("heem: could not make the window of the cards: {error}");
        if let Some(window) = app.get_webview_window(CARDS_WINDOW) {
            let _ = window.destroy();
        }
        return;
    }
    // What arrives before the page is ready is kept for it.
    if let Some(pages) = app.try_state::<heem_bridge::tauri::ServedPages>() {
        pages.await_page(CARDS_WINDOW);
    }
    let handle = app.handle().clone();
    // A lock state that cannot be read does not hold the cards back.
    crate::listening::watch_lock(move |locked| {
        let locked = locked.unwrap_or(false);
        // First, so that nothing shows the window again after it is hidden.
        change(&handle, |now| now.locked = locked);
        if locked {
            on_main_thread(&handle, hide);
        }
    });
}

fn build(app: &tauri::App) -> tauri::Result<()> {
    let (width, height) = BUILT_SIZE;
    let window = WebviewWindowBuilder::new(app, CARDS_WINDOW, WebviewUrl::App(CARDS_PAGE.into()))
        .title("Heem notifications")
        .inner_size(width, height)
        .visible(false)
        .focused(false)
        .focusable(false)
        .decorations(false)
        .shadow(false)
        .transparent(true)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .resizable(false)
        .build()?;
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::GtkWindowExt;
        let gtk_window = window.gtk_window()?;
        // A window manager puts a notification above a full-screen window, and
        // gives it no focus when it is shown.
        gtk_window.set_type_hint(gtk::gdk::WindowTypeHint::Notification);
        gtk_window.set_focus_on_map(false);
        if !display_is_x11() {
            layer_shell::take_over(&window)?;
        }
    }
    let _ = window;
    Ok(())
}

/// Whether the app can put a window at the top right of the screen.
fn can_be_placed() -> bool {
    #[cfg(target_os = "linux")]
    {
        display_is_x11() || layer_shell::available()
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

/// Whether the app draws on X11, which includes XWayland.
#[cfg(target_os = "linux")]
fn display_is_x11() -> bool {
    use gtk::gdk::prelude::*;
    gtk::gdk::Display::default().is_some_and(|display| display.backend().is_x11())
}

/// Do `act` on the app's main thread, where the windows live.
fn on_main_thread(app: &AppHandle, act: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || act(&handle)) {
        eprintln!("heem: could not reach the window of the cards: {error}");
    }
}

/// Change the surroundings and tell the page of the cards when they differ.
fn change(app: &AppHandle, change: impl FnOnce(&mut CardSurroundings)) {
    let Some(surroundings) = app.try_state::<Surroundings>() else {
        return;
    };
    // Emitted under the lock, so the page hears the changes in order.
    let mut now = surroundings.lock();
    let before = *now;
    change(&mut now);
    if *now != before
        && let Err(error) = app.emit_to(CARDS_WINDOW, SURROUNDINGS_EVENT, *now)
    {
        eprintln!("heem: could not tell the cards what changed: {error}");
    }
}

/// The page of the cards asks for the surroundings at its start.
#[tauri::command]
pub fn card_surroundings(surroundings: tauri::State<'_, Surroundings>) -> CardSurroundings {
    *surroundings.lock()
}

/// The main window says whether the person has its Timers area in front of
/// them: it is open there, and the window has the focus.
#[tauri::command]
pub fn timers_in_sight(app: AppHandle, in_sight: bool) {
    change(&app, |now| now.timers_in_sight = in_sight);
}

/// The main window is gone, and its Timers area with it.
pub fn main_window_gone(app: &AppHandle) {
    change(app, |now| now.timers_in_sight = false);
}

/// Show the window as high as the cards need (logical pixels, with the room
/// around them), or make it that high when it shows already.
#[tauri::command]
pub fn cards_show(app: AppHandle, height: f64) {
    on_main_thread(&app, move |app| {
        // Locked since the page asked: it shows them again after the unlock.
        if app
            .try_state::<Surroundings>()
            .is_some_and(|surroundings| surroundings.lock().locked)
        {
            return;
        }
        if let Some(window) = app.get_webview_window(CARDS_WINDOW) {
            show(app, &window, height);
        }
    });
}

/// Hide the window: no card is left.
#[tauri::command]
pub fn cards_hide(app: AppHandle) {
    on_main_thread(&app, hide);
}

fn hide(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    if layer_shell::hide() {
        return;
    }
    if let Some(window) = app.get_webview_window(CARDS_WINDOW) {
        let _ = window.hide();
    }
}

fn show(app: &AppHandle, window: &WebviewWindow, height: f64) {
    let (width, least) = BUILT_SIZE;
    let height = height.max(least);
    #[cfg(target_os = "linux")]
    if layer_shell::show(width, height) {
        return;
    }
    // The screen with the pointer when the first card comes. The cards stay
    // there while they show.
    let monitor = if window.is_visible().unwrap_or(false) {
        window.current_monitor().ok().flatten()
    } else {
        app.cursor_position()
            .ok()
            .and_then(|pointer| app.monitor_from_point(pointer.x, pointer.y).ok().flatten())
    };
    let Some(monitor) = monitor.or_else(|| app.primary_monitor().ok().flatten()) else {
        eprintln!("heem: no screen to show the cards on");
        return;
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let height = height.min(f64::from(area.size.height) / scale);
    let left = left_of(area.position.x, area.size.width, width * scale);
    let place = PhysicalPosition::new(left, area.position.y);
    // Not resizable by hand, so it is made resizable for the change only.
    let _ = window.set_resizable(true);
    let _ = window.set_size(LogicalSize::new(width, height));
    let _ = window.set_resizable(false);
    #[cfg(target_os = "linux")]
    if let Ok(gtk_window) = window.gtk_window() {
        take_clicks_on_cards_only(&gtk_window, width, height);
    }
    // Placed before and after it is shown, as the launcher is: a window
    // manager may place a window itself when it is mapped.
    let _ = window.set_position(place);
    let _ = window.show();
    let _ = window.set_position(place);
}

/// Where a window of this width (physical pixels) starts, to end at the right
/// edge of the area.
fn left_of(area_left: i32, area_width: u32, width: f64) -> i32 {
    area_left + area_width as i32 - width.round() as i32
}

/// Let the clicks beside the cards go to what is under the window.
#[cfg(target_os = "linux")]
fn take_clicks_on_cards_only(
    window: &impl gtk::prelude::IsA<gtk::Widget>,
    width: f64,
    height: f64,
) {
    use gtk::cairo::{RectangleInt, Region};
    use gtk::prelude::WidgetExt;
    let cards = RectangleInt::new(
        ROOM as i32,
        ROOM as i32,
        (width - 2.0 * ROOM) as i32,
        (height - ROOM - ROOM_BELOW) as i32,
    );
    window.input_shape_combine_region(Some(&Region::create_rectangle(&cards)));
}

/// What a click on the card of a ringing timer does on this device: `stop` or
/// `open_timers`.
#[tauri::command]
pub fn timer_card_click(app: AppHandle) -> String {
    match app.try_state::<Arc<DeviceStore>>() {
        Some(store) => crate::sounds::own_alert_settings(&store),
        None => Default::default(),
    }
    .timer_card_click
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_ends_at_the_right_edge_of_its_screen() {
        assert_eq!(left_of(0, 1920, 372.0), 1548);
        // A second screen to the right, at twice the scale.
        assert_eq!(left_of(1920, 3840, 744.0), 5016);
        // A screen to the left of the first.
        assert_eq!(left_of(-2560, 2560, 372.0), -372);
    }
}
