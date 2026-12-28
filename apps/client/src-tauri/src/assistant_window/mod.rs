//! The assistant's own window, on a person's own computer: the bar, the small
//! window and the large one are three sizes of one window with one page. The
//! page (`apps/client/src/assistantWindow/AssistantRoot.tsx`) lives as long as
//! the app, hidden when the window is closed, so a conversation goes on while
//! the size changes and, when the person chose so, while the window is closed.
//!
//! The page decides which size shows and what closing does. This side places
//! the window, keeps it on top where that was chosen, and keeps the choices
//! ([`store`]). On Wayland the desktop places the window and may not keep it on
//! top.

mod store;

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PixelUnit, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent, WindowSizeConstraints,
};

use crate::launcher::{LauncherCommand, has_the_areas, launcher_hand_over, launcher_hide};
#[cfg(target_os = "linux")]
use crate::linux::login_start;
use crate::listening::ListeningControl;
use crate::listening::call::end_conversation;
use crate::storage::DeviceStore;

/// The label of the assistant's window.
pub const ASSISTANT_WINDOW: &str = "assistant";

/// Tells the main window's page that the assistant has a window of its own.
pub const ASSISTANT_APART_SCRIPT: &str = "window.__HEEM_ASSISTANT_APART__ = true;";

/// The commands the page of the window calls. It gets no other one of the
/// app's: it shows words and cards that come from outside.
pub const ASSISTANT_COMMANDS: [&str; 20] = [
    "bridge_send",
    "bridge_ready",
    "bridge_closed",
    "app_log_lines_keep",
    "window_message_send",
    "assistant_window_ready",
    "assistant_window_close_taken",
    "assistant_window_show",
    "assistant_window_arrange",
    "assistant_window_hide",
    "assistant_window_settings",
    "main_window_is_open",
    "conversation_end",
    "listening_setting",
    "listening_set_muted",
    "listening_set_conversation_muted",
    "media_relay_address",
    "media_relay_youtube_address",
    "open_page",
    "open_email_in_mail",
];

/// The page of the window: the same bundle as the main window.
const ASSISTANT_PAGE: &str = "index.html?window=assistant";

/// The page hears that the person asked for the window, with its size.
const OPEN_EVENT: &str = "assistant-window-open";
/// The page hears that the desktop asked to close the window, such as Alt F4,
/// with the number of that request.
const CLOSE_EVENT: &str = "assistant-window-close";

/// How long the page has to take a request to close. A page that hangs, or is
/// gone, never does: then this side ends the conversation and hides the window.
const CLOSE_WAIT: Duration = Duration::from_millis(1500);

/// How long after the click a request still opens the window and starts a
/// conversation. Later nobody expects it any more.
const REQUEST_LASTS_MS: i64 = 15_000;
/// Every page hears the choices when they change.
const SETTINGS_EVENT: &str = "assistant-window:settings";

/// The distance to the edges of the screen, in logical pixels.
const EDGE: f64 = 16.0;

/// One of the three sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowSize {
    Bar,
    Small,
    Large,
}

impl WindowSize {
    pub const ALL: [Self; 3] = [Self::Bar, Self::Small, Self::Large];

    /// The name it is kept under.
    pub fn name(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Small => "small",
            Self::Large => "large",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.name() == name)
    }

    /// The width and height in logical pixels. The bar is longer with words.
    fn measures(self, words_in_bar: bool) -> (f64, f64) {
        match self {
            Self::Bar if words_in_bar => (456.0, 56.0),
            Self::Bar => BAR_SIZE,
            Self::Small => (300.0, 380.0),
            Self::Large => (720.0, 480.0),
        }
    }

    /// How small and how large the window can get: only the large one is
    /// resized by hand. The others have one size. GTK gives a window that is
    /// not resizable a height of at least 200, which the bar does not have, so
    /// the window stays resizable and these limits keep its size.
    fn limits(self, words_in_bar: bool) -> WindowSizeConstraints {
        let unit = |length: f64| Some(PixelUnit::Logical(length.into()));
        let (width, height) = self.measures(words_in_bar);
        match self {
            Self::Large => WindowSizeConstraints {
                min_width: unit(LARGE_LEAST.0),
                min_height: unit(LARGE_LEAST.1),
                ..WindowSizeConstraints::default()
            },
            Self::Bar | Self::Small => WindowSizeConstraints {
                min_width: unit(width),
                min_height: unit(height),
                max_width: unit(width),
                max_height: unit(height),
            },
        }
    }
}

/// The bar without words: the lowest the window gets.
const BAR_SIZE: (f64, f64) = (320.0, 56.0);

/// The smallest a person can make the large window: the figure, the buttons
/// and the chat still fit.
const LARGE_LEAST: (f64, f64) = (360.0, 480.0);

/// What closing the window does during a conversation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClosingChoice {
    /// The conversation goes on in the bar.
    #[default]
    Bar,
    /// The window closes and the conversation goes on.
    GoesOn,
    /// The conversation ends.
    Ends,
}

impl ClosingChoice {
    fn name(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::GoesOn => "goes_on",
            Self::Ends => "ends",
        }
    }

    fn named(name: &str) -> Option<Self> {
        [Self::Bar, Self::GoesOn, Self::Ends]
            .into_iter()
            .find(|choice| choice.name() == name)
    }
}

/// What a person chooses about the window, on the settings page "Assistant
/// window".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantWindowSettings {
    pub closing: ClosingChoice,
    pub words_in_bar: bool,
    pub bar_on_top: bool,
    pub small_on_top: bool,
    pub large_on_top: bool,
    /// The app starts when the person logs in. The desktop keeps this one, not
    /// the device store: see `linux::login_start`.
    pub starts_at_login: bool,
}

impl Default for AssistantWindowSettings {
    fn default() -> Self {
        Self {
            closing: ClosingChoice::Bar,
            words_in_bar: false,
            bar_on_top: true,
            small_on_top: false,
            large_on_top: false,
            starts_at_login: true,
        }
    }
}

impl AssistantWindowSettings {
    fn on_top(&self, size: WindowSize) -> bool {
        match size {
            WindowSize::Bar => self.bar_on_top,
            WindowSize::Small => self.small_on_top,
            WindowSize::Large => self.large_on_top,
        }
    }

    fn on_top_mut(&mut self, size: WindowSize) -> &mut bool {
        match size {
            WindowSize::Bar => &mut self.bar_on_top,
            WindowSize::Small => &mut self.small_on_top,
            WindowSize::Large => &mut self.large_on_top,
        }
    }
}

/// Where the app put the window last, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Placed {
    left: i32,
    top: i32,
    width: i32,
}

impl Placed {
    /// How far off a window manager may tell the place of a window that nobody
    /// moved. GNOME's is a few pixels off, and each change of the size would
    /// move the window that much further.
    const SLACK: i32 = 8;

    fn is_near(&self, told: &Self) -> bool {
        [
            self.left - told.left,
            self.top - told.top,
            self.width - told.width,
        ]
        .iter()
        .all(|off| off.abs() <= Self::SLACK)
    }

    /// The nearest place that lies in an area of a screen, at `start` with this
    /// `size`. A window larger than the area keeps its top right in sight,
    /// where its buttons are.
    fn within(self, start: (i32, i32), size: (i32, i32), height: i32) -> Self {
        let right = start.0 + size.0;
        let left = self.left.max(start.0).min(right - self.width);
        let top = self.top.min(start.1 + size.1 - height).max(start.1);
        Self { left, top, ..self }
    }
}

/// The last place, in the app's state. In memory only.
#[derive(Default)]
struct LastPlace(Mutex<Option<Placed>>);

/// What the page hears when the person asks for the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenRequest {
    size: WindowSize,
    /// When the person asked, in milliseconds since 1970.
    asked_at: i64,
    /// When the person asked to start a conversation too.
    start_asked_at: Option<i64>,
}

impl OpenRequest {
    fn new(size: WindowSize, start: bool, now: i64) -> Self {
        Self {
            size,
            asked_at: now,
            start_asked_at: start.then_some(now),
        }
    }

    /// What of it still counts now.
    fn still_wanted(self, now: i64) -> Option<Self> {
        let recent = |asked_at: i64| now - asked_at < REQUEST_LASTS_MS;
        recent(self.asked_at).then_some(Self {
            start_asked_at: self.start_asked_at.filter(|asked_at| recent(*asked_at)),
            ..self
        })
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// The requests of the desktop to close the window. Each is taken once: by the
/// page, or by this side when the page is too late. In memory only.
#[derive(Default)]
struct CloseRequests(Mutex<Closing>);

#[derive(Default)]
struct Closing {
    last: u64,
    /// The newest request, while nobody took it.
    open: Option<u64>,
}

impl CloseRequests {
    fn lock(&self) -> MutexGuard<'_, Closing> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ask(&self) -> u64 {
        let mut closing = self.lock();
        closing.last += 1;
        closing.open = Some(closing.last);
        closing.last
    }

    /// Take the request `number`. False when it was taken already, or a newer
    /// one took its place.
    fn take(&self, number: u64) -> bool {
        let mut closing = self.lock();
        let is_open = closing.open == Some(number);
        if is_open {
            closing.open = None;
        }
        is_open
    }
}

/// The page takes the request to close with this number, and does what the
/// person chose. False when it was too late: the window is closed already.
#[tauri::command]
pub fn assistant_window_close_taken(app: AppHandle, number: u64) -> bool {
    app.try_state::<CloseRequests>()
        .is_some_and(|requests| requests.take(number))
}

/// The desktop asks to close the window: ask the page. When it does not take
/// that in time, nobody could end the conversation any more, so this side does.
fn close_requested(window: &WebviewWindow) {
    let Some(requests) = window.try_state::<CloseRequests>() else {
        return;
    };
    let number = requests.ask();
    let told = window.emit_to(ASSISTANT_WINDOW, CLOSE_EVENT, number);
    if let Err(error) = &told {
        eprintln!("heem: could not ask the assistant's page to close: {error}");
    }
    let wait = if told.is_ok() {
        CLOSE_WAIT
    } else {
        Duration::ZERO
    };
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(wait).await;
        let is_late = window
            .try_state::<CloseRequests>()
            .is_some_and(|requests| requests.take(number));
        if !is_late {
            return;
        }
        eprintln!("heem: the assistant's page did not close its window");
        if let Err(error) = end_conversation(window.app_handle()).await {
            eprintln!("heem: could not end the conversation: {error}");
        }
        let _ = window.hide();
    });
}

/// A request to open the window is kept until the page listens: at the start of
/// the app, or while the page loads again. In memory only.
#[derive(Default)]
struct OpenRequests(Mutex<Listening>);

#[derive(Default)]
struct Listening {
    page_listens: bool,
    kept: Option<OpenRequest>,
}

impl OpenRequests {
    fn lock(&self) -> MutexGuard<'_, Listening> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What to send to the page now. Nothing when it does not listen yet: the
    /// request is kept, and one that asked to start stays one.
    fn ask(&self, request: OpenRequest) -> Option<OpenRequest> {
        let mut requests = self.lock();
        if requests.page_listens {
            return Some(request);
        }
        let start_asked_at = request
            .start_asked_at
            .or(requests.kept.and_then(|kept| kept.start_asked_at));
        requests.kept = Some(OpenRequest {
            start_asked_at,
            ..request
        });
        None
    }

    /// The page listens from now on. Gives what was asked shortly before.
    fn page_listens(&self, now: i64) -> Option<OpenRequest> {
        let mut requests = self.lock();
        requests.page_listens = true;
        requests.kept.take()?.still_wanted(now)
    }

    fn page_gone(&self) {
        self.lock().page_listens = false;
    }
}

/// The page listens: it gets the request that came before, once.
#[tauri::command]
pub fn assistant_window_ready(app: AppHandle) -> Option<OpenRequest> {
    app.try_state::<OpenRequests>()?.page_listens(now_ms())
}

/// The page of the window `label` went away or loads again. A new page knows of
/// no window that shows, so nothing could close it: it is hidden.
pub fn page_gone(app: &AppHandle, label: &str) {
    if label != ASSISTANT_WINDOW {
        return;
    }
    if let Some(requests) = app.try_state::<OpenRequests>() {
        requests.page_gone();
    }
    assistant_window_hide(app.clone());
}

/// Whether the computer is known to be locked: no window opens then.
fn known_locked(app: &AppHandle) -> bool {
    app.try_state::<ListeningControl>()
        .is_some_and(|control| control.known_locked())
}

/// Whether the main window is open with the areas, for the page: it has a
/// conversation of its own to show then, and its music. With the areas in the
/// launcher it is only the set-up and the settings.
#[tauri::command]
pub fn main_window_is_open(app: AppHandle) -> bool {
    app.get_webview_window("main").is_some() && !has_the_areas(&app)
}

/// Create the window, hidden, so its page listens from the start. Without it
/// the main window keeps the assistant.
pub fn create(app: &tauri::App) {
    app.manage(LastPlace::default());
    app.manage(OpenRequests::default());
    app.manage(CloseRequests::default());
    let Err(error) = build(app) else { return };
    eprintln!("heem: could not make the assistant's window: {error}");
    if let Some(window) = app.get_webview_window(ASSISTANT_WINDOW) {
        let _ = window.destroy();
    }
}

fn build(app: &tauri::App) -> tauri::Result<()> {
    let (width, height) = BAR_SIZE;
    let window = WebviewWindowBuilder::new(
        app,
        ASSISTANT_WINDOW,
        WebviewUrl::App(ASSISTANT_PAGE.into()),
    )
    .title("Heem assistant")
    .inner_size(width, height)
    .visible(false)
    .decorations(false)
    .transparent(true)
    .build()?;
    // The page stays alive: it decides what closing does.
    let closing = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            close_requested(&closing);
        }
    });
    Ok(())
}

fn settings_of(app: &AppHandle) -> AssistantWindowSettings {
    app.try_state::<Arc<DeviceStore>>()
        .and_then(|store| {
            store::read_settings(&store)
                .inspect_err(|error| {
                    eprintln!("heem: could not read the assistant window's settings: {error}");
                })
                .ok()
        })
        .unwrap_or_default()
}

/// Ask the page to show the window in the size that was used last. Before the
/// set-up is done, or without the window, the main window comes forward.
pub fn open(app: &AppHandle, start: bool) {
    if known_locked(app) {
        return;
    }
    let signed_in = app
        .try_state::<Arc<DeviceStore>>()
        .is_none_or(|store| store.kept_now().ok().flatten().is_some());
    if !signed_in || app.get_webview_window(ASSISTANT_WINDOW).is_none() {
        let assistant = LauncherCommand::OpenArea {
            area_key: "assistant".to_owned(),
        };
        if let Err(error) = launcher_hand_over(app.clone(), assistant) {
            eprintln!("heem: could not open the assistant: {error}");
        }
        return;
    }
    let size = app
        .try_state::<Arc<DeviceStore>>()
        .and_then(|store| store::read_last_size(&store).ok())
        .unwrap_or(WindowSize::Small);
    let request = app
        .state::<OpenRequests>()
        .ask(OpenRequest::new(size, start, now_ms()));
    if let Some(request) = request
        && let Err(error) = app.emit_to(ASSISTANT_WINDOW, OPEN_EVENT, request)
    {
        eprintln!("heem: could not open the assistant: {error}");
    }
}

/// Another window opens the assistant: the launcher's "Talk to" and "Ask", or
/// the main window. `start` also starts a conversation.
#[tauri::command]
pub fn assistant_window_open(app: AppHandle, start: bool) {
    launcher_hide(app.clone());
    open(&app, start);
}

/// Show the window in this size. `asked`: the person asked for it, so it gets
/// the keyboard and is the size used last. Without it the window comes by
/// itself, as the sign that the assistant hears: it does not take the keyboard,
/// and a person can go to it. False when it does not show, as on a locked
/// computer.
#[tauri::command]
pub fn assistant_window_show(app: AppHandle, size: WindowSize, asked: bool) -> bool {
    let Some(window) = app.get_webview_window(ASSISTANT_WINDOW) else {
        return false;
    };
    if known_locked(&app) {
        return false;
    }
    if asked
        && let Some(store) = app.try_state::<Arc<DeviceStore>>()
        && let Err(error) = store::write_last_size(&store, size, now_ms())
    {
        eprintln!("heem: could not keep the assistant window's size: {error}");
    }
    let place = arrange(&app, &window, size);
    #[cfg(target_os = "linux")]
    if let Ok(gtk_window) = window.gtk_window() {
        gtk::prelude::GtkWindowExt::set_focus_on_map(&gtk_window, asked);
    }
    // Placed before and after it is shown, as the launcher is.
    let _ = window.show();
    if let Some(place) = place {
        let _ = window.set_position(place);
    }
    if asked {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    true
}

/// Give the window that shows in this size what was chosen for it: a choice
/// changed. It keeps the keyboard when it has it.
#[tauri::command]
pub fn assistant_window_arrange(app: AppHandle, size: WindowSize) {
    if let Some(window) = app.get_webview_window(ASSISTANT_WINDOW) {
        // The size a person gave to the large one stays.
        if size == WindowSize::Large {
            let _ = window.set_always_on_top(settings_of(&app).on_top(size));
        } else {
            arrange(&app, &window, size);
        }
    }
}

/// Give the window this size, on top or not, and put it in its place, which is
/// given back. The corner at the top right stays where it is.
fn arrange(
    app: &AppHandle,
    window: &WebviewWindow,
    size: WindowSize,
) -> Option<PhysicalPosition<i32>> {
    let settings = settings_of(app);
    let (width, height) = size.measures(settings.words_in_bar);
    let corner = right_corner(app, window);
    // The limits first: a size outside the old ones would be ignored.
    let _ = window.set_size_constraints(size.limits(settings.words_in_bar));
    let _ = window.set_size(LogicalSize::new(width, height));
    let _ = window.set_always_on_top(settings.on_top(size));
    let _ = window.set_skip_taskbar(size == WindowSize::Bar);
    let (right, top, scale) = corner?;
    let width = (width * scale).round() as i32;
    let mut placed = Placed {
        left: right - width,
        top,
        width,
    };
    // The screen it was on may be gone, or the larger size may not fit.
    let middle = f64::from(placed.left + width / 2);
    let monitor = app
        .monitor_from_point(middle, f64::from(top))
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let area = monitor.work_area();
        placed = placed.within(
            (area.position.x, area.position.y),
            (area.size.width as i32, area.size.height as i32),
            (height * scale).round() as i32,
        );
    }
    if let Some(last) = app.try_state::<LastPlace>() {
        *last.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(placed);
    }
    let place = PhysicalPosition::new(placed.left, placed.top);
    let _ = window.set_position(place);
    Some(place)
}

/// The top right corner the window keeps while its size changes, and the scale
/// of its screen: where it is now, or the top right of the screen with the
/// pointer when it is hidden.
fn right_corner(app: &AppHandle, window: &WebviewWindow) -> Option<(i32, i32, f64)> {
    if window.is_visible().unwrap_or(false)
        && let (Ok(place), Ok(size), Ok(scale)) = (
            window.outer_position(),
            window.outer_size(),
            window.scale_factor(),
        )
    {
        let told = Placed {
            left: place.x,
            top: place.y,
            width: size.width as i32,
        };
        let kept = app
            .try_state::<LastPlace>()
            .and_then(|last| *last.0.lock().unwrap_or_else(|e| e.into_inner()));
        let now = kept.filter(|kept| kept.is_near(&told)).unwrap_or(told);
        return Some((now.left + now.width, now.top, scale));
    }
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|pointer| app.monitor_from_point(pointer.x, pointer.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let edge = (EDGE * scale).round() as i32;
    Some((
        area.position.x + area.size.width as i32 - edge,
        area.position.y + edge,
        scale,
    ))
}

/// Hide the window. Its page goes on.
#[tauri::command]
pub fn assistant_window_hide(app: AppHandle) {
    if let Some(window) = app.get_webview_window(ASSISTANT_WINDOW) {
        let _ = window.hide();
    }
}

/// The choices as they are kept.
#[tauri::command]
pub fn assistant_window_settings(app: AppHandle) -> AssistantWindowSettings {
    AssistantWindowSettings {
        #[cfg(target_os = "linux")]
        starts_at_login: login_start::is_on(),
        ..settings_of(&app)
    }
}

/// Keep the choices, and tell every page. `starts_at_login`: the person moved
/// that switch. Without it the desktop's own choice stays, which may have
/// changed since the page read it.
#[tauri::command]
pub fn assistant_window_settings_save(
    app: AppHandle,
    settings: AssistantWindowSettings,
    starts_at_login: Option<bool>,
) -> Result<(), String> {
    let store = app
        .try_state::<Arc<DeviceStore>>()
        .ok_or("this app keeps no settings")?;
    #[cfg(target_os = "linux")]
    if let Some(on) = starts_at_login {
        login_start::set(on).map_err(|error| error.to_string())?;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = starts_at_login;
    store::write_settings(&store, &settings).map_err(|error| error.to_string())?;
    app.emit(SETTINGS_EVENT, assistant_window_settings(app.clone()))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_told_a_few_pixels_off_is_the_same_one() {
        let kept = Placed {
            left: 964,
            top: 16,
            width: 300,
        };
        let told = |left, top, width| kept.is_near(&Placed { left, top, width });
        assert!(told(960, 16, 300));
        // Moved, or resized from its right edge.
        assert!(!told(700, 16, 300));
        assert!(!told(964, 16, 340));
    }

    #[test]
    fn a_window_whose_screen_is_gone_comes_back_into_sight() {
        let placed = |left, top, width| Placed { left, top, width };
        let within = |place: Placed| place.within((0, 30), (1280, 770), 380);
        assert_eq!(within(placed(964, 46, 300)), placed(964, 46, 300));
        assert_eq!(within(placed(3000, -900, 300)), placed(980, 30, 300));
        assert_eq!(within(placed(-500, 2000, 300)), placed(0, 420, 300));
        // Wider than the screen: its right edge, with the buttons, shows.
        assert_eq!(within(placed(100, 46, 1400)).left, -120);
    }

    #[test]
    fn a_request_is_kept_until_the_page_listens() {
        let requests = OpenRequests::default();
        let small = |start, now| OpenRequest::new(WindowSize::Small, start, now);
        assert_eq!(requests.ask(small(true, 0)), None);
        // Opened once more meanwhile: the conversation still starts, and its
        // time counts from the click that asked for it.
        assert_eq!(requests.ask(small(false, 9_000)), None);
        let both = OpenRequest {
            start_asked_at: Some(0),
            ..small(false, 9_000)
        };
        assert_eq!(requests.page_listens(10_000), Some(both));
        assert_eq!(requests.page_listens(10_000), None);
        let now = small(false, 11_000);
        assert_eq!(requests.ask(now), Some(now));
    }

    #[test]
    fn a_request_that_nobody_expects_any_more_is_dropped() {
        let requests = OpenRequests::default();
        let small = |start, now| OpenRequest::new(WindowSize::Small, start, now);
        requests.ask(small(true, 0));
        requests.ask(small(false, 9_000));
        // The window still opens, and no conversation starts.
        assert_eq!(requests.page_listens(16_000), Some(small(false, 9_000)));
        // The page loads again, and takes long.
        requests.page_gone();
        requests.ask(small(true, 20_000));
        assert_eq!(requests.page_listens(35_000), None);
    }

    #[test]
    fn a_request_to_close_is_taken_once() {
        let requests = CloseRequests::default();
        // The page is in time: this side leaves it alone.
        let first = requests.ask();
        assert!(requests.take(first));
        assert!(!requests.take(first));
        // The page hangs: this side takes it, and the page is told so when it
        // comes back.
        let second = requests.ask();
        assert!(requests.take(second));
        assert!(!requests.take(second));
        // Asked twice: only the newest counts.
        let (older, newer) = (requests.ask(), requests.ask());
        assert!(!requests.take(older));
        assert!(requests.take(newer));
    }

    #[test]
    fn every_size_opens_within_its_own_limits() {
        let length = |unit: Option<PixelUnit>| unit.map(|unit| unit.to_logical::<f64>(1.0).0);
        for size in WindowSize::ALL {
            for words in [false, true] {
                let (width, height) = size.measures(words);
                let limits = size.limits(words);
                assert!(length(limits.min_width).is_none_or(|least| least <= width));
                assert!(length(limits.min_height).is_none_or(|least| least <= height));
                assert!(length(limits.max_width).is_none_or(|most| most >= width));
                assert!(length(limits.max_height).is_none_or(|most| most >= height));
            }
        }
    }
}
