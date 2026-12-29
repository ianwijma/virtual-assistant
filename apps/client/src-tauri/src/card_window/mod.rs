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
//! (`layer_shell`). GNOME on Wayland has none: our GNOME extension places the
//! window there (`by_gnome`). Where nothing works, such as GNOME without the
//! extension, there is no such window and the main window draws the cards. A
//! ringing timer is then a system notification while the main window is not in
//! front (`system_notification`).

#[cfg(target_os = "linux")]
pub mod by_gnome;
#[cfg(target_os = "linux")]
mod layer_shell;
#[cfg(target_os = "linux")]
mod system_notification;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::assistant_window::{ASSISTANT_COMMANDS, ASSISTANT_WINDOW};
use crate::card_text::CardDetail;
use crate::storage::DeviceStore;

/// The label of the window of the cards.
pub const CARDS_WINDOW: &str = "cards";

/// Its title, by which the GNOME extension knows it.
const TITLE: &str = "Heem notifications";

/// The page of the window: the same bundle as the main window.
const CARDS_PAGE: &str = "index.html?window=cards";

/// The event the pages hear when [`CardSurroundings`] changed.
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
    /// How much a card shows: less while the screen is shared.
    pub detail: CardDetail,
}

/// The surroundings, in the app's state.
#[derive(Default)]
pub struct Surroundings {
    now: Mutex<CardSurroundings>,
    /// Whether the cards have a window of their own, once it is known. It
    /// stays unknown on a household computer, whose full screen has them.
    apart: OnceLock<bool>,
    /// The GNOME extension places the window. Set when that is so.
    by_gnome: OnceLock<()>,
    /// Goes up with each wish of the page to show or hide the window, so that
    /// a wish that had to wait never undoes a later one.
    latest_wish: AtomicU64,
}

impl Surroundings {
    fn lock(&self) -> MutexGuard<'_, CardSurroundings> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn new_wish(&self) -> u64 {
        self.latest_wish.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is_latest(&self, wish: u64) -> bool {
        self.latest_wish.load(Ordering::SeqCst) == wish
    }
}

/// Whether only the main window can show the cards, so that nothing shows while
/// it is closed.
#[cfg(target_os = "linux")]
fn only_in_main_window(app: &AppHandle) -> bool {
    app.try_state::<Surroundings>()
        .is_some_and(|surroundings| surroundings.apart.get() == Some(&false))
}

/// The commands the page of the cards calls. It gets no other one of the app's.
const CARD_COMMANDS: [&str; 10] = [
    "bridge_send",
    "bridge_ready",
    "bridge_closed",
    "app_log_lines_keep",
    "card_surroundings",
    "cards_show",
    "cards_hide",
    "timer_card_click",
    "notification_sound",
    "clipboard_arrival_sound",
];

/// Whether the page of the window `label` may call this command. The cards and
/// the assistant's window have a list of their own. Opening the Timers area is
/// the one thing of the launcher that a card does.
fn may_call(label: &str, command: &str) -> bool {
    match label {
        CARDS_WINDOW => CARD_COMMANDS.contains(&command) || command == "launcher_hand_over",
        ASSISTANT_WINDOW => ASSISTANT_COMMANDS.contains(&command),
        _ => true,
    }
}

/// The app's commands, with those a page does not use refused to the pages that
/// have a list.
pub fn guarded(
    commands: impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    move |invoke| {
        let message = &invoke.message;
        if may_call(message.webview_ref().label(), message.command()) {
            return commands(invoke);
        }
        invoke.resolver.reject("not a command of this window");
        true
    }
}

/// Create the window, hidden, so its page listens from the start. Call it
/// before the main window is made: the main window draws the cards itself when
/// this one does not exist.
pub fn create(app: &tauri::App) {
    let made = can_be_placed(app) && made(app);
    let _ = app.state::<Surroundings>().apart.set(made);
    if !made {
        eprintln!("heem: the cards have no window here, so the main window has them");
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

/// Build the window. False when that failed, and then there is none.
fn made(app: &tauri::App) -> bool {
    let Err(error) = build(app) else {
        return true;
    };
    eprintln!("heem: could not make the window of the cards: {error}");
    if let Some(window) = app.get_webview_window(CARDS_WINDOW) {
        let _ = window.destroy();
    }
    false
}

/// A timer rings. Where the cards have no window of their own, a system
/// notification says so whenever the main window is not in front, until
/// `still_rings` ends. A click on it does what a click on the card does.
#[cfg(target_os = "linux")]
pub async fn notify_of_ring(
    app: AppHandle,
    ringing: crate::timers::Ringing,
    still_rings: impl Fn() -> bool,
) {
    // A timer that is due at the start can ring before the windows are made.
    for _ in 0..100 {
        if app.state::<Surroundings>().apart.get().is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    if !only_in_main_window(&app) && !by_gnome::is_gone(&app).await {
        return;
    }
    let detail = || app.state::<Surroundings>().lock().detail;
    // The window of the settings draws no cards.
    let in_front = || {
        !crate::launcher::has_the_areas(&app)
            && app
                .get_webview_window("main")
                .is_some_and(|window| window.is_focused().unwrap_or(false))
    };
    // The occurrence is in the id, so a later ring has a notification of its own.
    let id = format!("ringing-{}-{}", ringing.timer_id, ringing.due_at);
    while still_rings() {
        let shown_detail = detail();
        if in_front() || shown_detail == CardDetail::Nothing {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            continue;
        }
        let opens = timer_card_click(app.clone()) == "open_timers";
        let words = ring_words(&ringing.label, opens, shown_detail);
        // It goes too when the main window comes to the front, with its card,
        // and when sharing starts or stops: it comes back with other words.
        let ended = || !still_rings() || detail() != shown_detail || in_front();
        match system_notification::show(&id, &words, ended).await {
            Ok(system_notification::Gone::Clicked) if opens => {
                on_main_thread(&app, open_timers);
                // Time for the main window to come to the front.
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
            Ok(system_notification::Gone::Ended) => {}
            // A person who closes it has heard the timer.
            Ok(_) => return stop_ring(&app, ringing).await,
            Err(error) => {
                eprintln!("heem: could not show a ringing timer: {error}");
                return;
            }
        }
    }
}

/// What the system notification of a ringing timer says, with no more than this
/// detail: the same as a card (`cardDetail.tsx`).
#[cfg(target_os = "linux")]
fn ring_words(label: &str, opens: bool, detail: CardDetail) -> system_notification::Words<'_> {
    match detail {
        CardDetail::NewNotification | CardDetail::Nothing => system_notification::Words {
            title: "New notification",
            text: "Text hidden while you share",
            click: "Open",
        },
        CardDetail::Everything | CardDetail::Who => system_notification::Words {
            title: if detail == CardDetail::Who || label.is_empty() {
                "Timer"
            } else {
                label
            },
            text: if opens {
                "It is ringing. Click to open Timers."
            } else {
                "It is ringing. Click to stop it."
            },
            click: if opens { "Open Timers" } else { "Stop" },
        },
    }
}

/// Open the Timers area, in the launcher or in the main window.
#[cfg(target_os = "linux")]
fn open_timers(app: &AppHandle) {
    let timers = crate::launcher::LauncherCommand::OpenArea {
        area_key: "timers".to_owned(),
    };
    if let Err(error) = crate::launcher::launcher_hand_over(app.clone(), timers) {
        eprintln!("heem: could not open Timers: {error}");
    }
}

/// Stop the ring the way a page does.
#[cfg(target_os = "linux")]
async fn stop_ring(app: &AppHandle, ringing: crate::timers::Ringing) {
    use heem_protocol::ids::{TimerId, Timestamp};
    let stop = heem_protocol::device_copy::DeviceTimerStop {
        timer_id: TimerId(ringing.timer_id),
        due_at: Timestamp(ringing.due_at),
    };
    let message = heem_protocol::Envelope::new(heem_protocol::MessageId(STOP_ID), &stop)
        .and_then(|envelope| envelope.to_json());
    let (Ok(message), Some(bridge)) = (message, app.try_state::<heem_bridge::Bridge>()) else {
        return;
    };
    if let Err(error) = bridge.send(&message).await {
        eprintln!("heem: could not stop the timer: {error}");
    }
}

/// The id of the stop above, past the ids of every page. Nobody reads its answer.
#[cfg(target_os = "linux")]
const STOP_ID: u32 = 4_000_000_000;

fn build(app: &tauri::App) -> tauri::Result<()> {
    let (width, height) = BUILT_SIZE;
    let window = WebviewWindowBuilder::new(app, CARDS_WINDOW, WebviewUrl::App(CARDS_PAGE.into()))
        .title(TITLE)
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

/// Whether a window can come at the top right of the screen.
fn can_be_placed(app: &tauri::App) -> bool {
    #[cfg(target_os = "linux")]
    {
        display_is_x11() || layer_shell::available() || by_gnome::take_over(app)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        true
    }
}

/// Whether the app draws on X11, which includes XWayland.
#[cfg(target_os = "linux")]
pub(crate) fn display_is_x11() -> bool {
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

/// How much a card shows from now on (`card_text`).
pub fn set_detail(app: &AppHandle, detail: CardDetail) {
    change(app, |now| now.detail = detail);
}

/// Change the surroundings and tell the pages when they differ: that of the
/// cards, and the main window's, which has the cards where they have no window.
fn change(app: &AppHandle, change: impl FnOnce(&mut CardSurroundings)) {
    let Some(surroundings) = app.try_state::<Surroundings>() else {
        return;
    };
    // Emitted under the lock, so the page hears the changes in order.
    let mut now = surroundings.lock();
    let before = *now;
    change(&mut now);
    if *now != before
        && let Err(error) = app.emit(SURROUNDINGS_EVENT, *now)
    {
        eprintln!("heem: could not tell the cards what changed: {error}");
    }
}

/// A page with cards asks for the surroundings at its start.
#[tauri::command]
pub fn card_surroundings(surroundings: tauri::State<'_, Surroundings>) -> CardSurroundings {
    *surroundings.lock()
}

/// The window with the areas (the launcher, or the main window where that has
/// them) says whether the person has its Timers area in front of them: it is open
/// there, and the window has the focus.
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
    let wish = app.state::<Surroundings>().new_wish();
    #[cfg(target_os = "linux")]
    if by_gnome::places_the_window(&app) {
        return by_gnome::show_when_kept(app, height, wish);
    }
    show_if_still_wanted(&app, height, wish);
}

/// Show the window, unless the page asked for something else since, or the
/// computer was locked: the page shows the cards again after the unlock.
fn show_if_still_wanted(app: &AppHandle, height: f64, wish: u64) {
    on_main_thread(app, move |app| {
        let surroundings = app.state::<Surroundings>();
        if !surroundings.is_latest(wish) || surroundings.lock().locked {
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
    app.state::<Surroundings>().new_wish();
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
    #[cfg(target_os = "linux")]
    if by_gnome::places_the_window(app) {
        return by_gnome::show(window, width, height);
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
    fn the_assistants_window_gets_only_the_commands_it_uses() {
        for command in ["bridge_send", "conversation_end", "open_page"] {
            assert!(may_call(ASSISTANT_WINDOW, command), "{command}");
        }
        for command in [
            "launch_application",
            "command_keys_set",
            "listening_set_always",
            "listening_set_push_to_talk_keys",
            "assistant_window_settings_save",
            "reset_begin",
        ] {
            assert!(!may_call(ASSISTANT_WINDOW, command), "{command}");
            assert!(may_call("main", command), "{command}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_system_notification_of_a_ring_says_no_more_than_was_chosen() {
        let title = |detail| ring_words("Pills", false, detail).title;
        assert_eq!(title(CardDetail::Everything), "Pills");
        assert_eq!(title(CardDetail::Who), "Timer");
        let words = ring_words("Pills", true, CardDetail::NewNotification);
        let said = [words.title, words.text, words.click].join(" ");
        assert!(!said.contains("Timer") && !said.contains("ring"), "{said}");
    }

    #[test]
    fn the_window_ends_at_the_right_edge_of_its_screen() {
        assert_eq!(left_of(0, 1920, 372.0), 1548);
        // A second screen to the right, at twice the scale.
        assert_eq!(left_of(1920, 3840, 744.0), 5016);
        // A screen to the left of the first.
        assert_eq!(left_of(-2560, 2560, 372.0), -372);
    }
}
