//! The window of the cards on GNOME with Wayland, where our GNOME extension
//! places it at the top right and keeps it off the keyboard
//! (`linux::gnome_windows`). Hidden and shown again it is a new window there.
//!
//! GNOME switches the extension off while the computer is locked, and a person
//! can switch it off. Without it the window would come in the middle of the
//! screen and take the keyboard, so then it does not show at all.

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, LogicalSize, Manager, WebviewWindow};

use super::{CARDS_WINDOW, Surroundings, TITLE, layer_shell, take_clicks_on_cards_only};
use crate::card_text::{self, CardDetail};
use crate::linux::gnome_windows::{WindowRule, keep_window, keeps_windows};

/// The room around the cards is inside the window (`ROOM`), so the window goes
/// right into the corner.
fn rule(app: &AppHandle) -> WindowRule {
    WindowRule {
        distance_to_top_right: 0,
        above: true,
        on_every_workspace: true,
        takes_keyboard: false,
        in_window_lists: false,
        // Nothing to wait for when the cards then show everything.
        hides_when_sharing_starts: card_text::choices(app).detail_while_shared
            != CardDetail::Everything,
    }
}

/// GNOME's bar at the top, with room to spare: the app cannot ask how high it
/// is, and the window starts below it.
const TOP_BAR: f64 = 48.0;

/// After an unlock GNOME needs a moment to switch the extension on again.
const TRIES: u32 = 8;
const NEXT_TRY: Duration = Duration::from_millis(500);

/// Whether the extension can place the window. It is asked once, at the start.
pub fn take_over(app: &tauri::App) -> bool {
    let can = keeps_windows();
    if can {
        let _ = app.state::<Surroundings>().by_gnome.set(());
    }
    can
}

pub fn places_the_window(app: &AppHandle) -> bool {
    app.try_state::<Surroundings>()
        .is_some_and(|surroundings| surroundings.by_gnome.get().is_some())
}

/// Whether the extension placed the window and is gone since. On a locked
/// computer that is as it should be.
pub async fn is_gone(app: &AppHandle) -> bool {
    places_the_window(app)
        && !app.state::<Surroundings>().lock().locked
        && !tauri::async_runtime::spawn_blocking(keeps_windows)
            .await
            .unwrap_or(false)
}

/// Show the window once the extension has the rule for it. One that shows
/// already only gets its new height.
pub fn show_when_kept(app: AppHandle, height: f64, wish: u64) {
    tauri::async_runtime::spawn_blocking(move || {
        let shows = app
            .get_webview_window(CARDS_WINDOW)
            .is_some_and(|window| window.is_visible().unwrap_or(false));
        if shows || is_kept(&app, wish) {
            super::show_if_still_wanted(&app, height, wish);
        }
    });
}

/// The person chose something else: a card that shows now gets its rule again.
/// One that comes later gets it then.
pub fn choices_changed(app: &AppHandle) {
    if !places_the_window(app) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Without the extension there is no card that shows.
        let _ = give_rule(&app);
    });
}

fn give_rule(app: &AppHandle) -> Result<(), dbus::Error> {
    // One at a time, so that the last one sent has the last choice.
    static SENDING: Mutex<()> = Mutex::new(());
    let _sending = SENDING.lock().unwrap_or_else(|e| e.into_inner());
    keep_window(TITLE, &rule(app))
}

fn is_kept(app: &AppHandle, wish: u64) -> bool {
    let surroundings = app.state::<Surroundings>();
    for _ in 0..TRIES {
        if !surroundings.is_latest(wish) {
            return false;
        }
        match give_rule(app) {
            Ok(()) => return true,
            Err(_) => std::thread::sleep(NEXT_TRY),
        }
    }
    eprintln!("heem: the GNOME extension is gone, so the cards do not show");
    false
}

/// On the main thread, as every change of a window.
pub fn show(window: &WebviewWindow, width: f64, height: f64) {
    let Ok(gtk_window) = window.gtk_window() else {
        return;
    };
    let height = layer_shell::on_the_smallest_screen(&gtk_window, height + TOP_BAR) - TOP_BAR;
    // Not resizable by hand, so it is made resizable for the change only.
    let _ = window.set_resizable(true);
    let _ = window.set_size(LogicalSize::new(width, height));
    let _ = window.set_resizable(false);
    take_clicks_on_cards_only(&gtk_window, width, height);
    let _ = window.show();
}
