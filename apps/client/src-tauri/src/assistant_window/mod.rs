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

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PixelUnit, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent, WindowSizeConstraints,
};

use crate::launcher::{LauncherCommand, launcher_hand_over, launcher_hide};
use crate::storage::DeviceStore;

/// The label of the assistant's window.
pub const ASSISTANT_WINDOW: &str = "assistant";

/// Tells the main window's page that the assistant has a window of its own.
pub const ASSISTANT_APART_SCRIPT: &str = "window.__HEEM_ASSISTANT_APART__ = true;";

/// The page of the window: the same bundle as the main window.
const ASSISTANT_PAGE: &str = "index.html?window=assistant";

/// The page hears that the person asked for the window, with its size.
const OPEN_EVENT: &str = "assistant-window-open";
/// The page hears that the desktop asked to close the window, such as Alt F4.
const CLOSE_EVENT: &str = "assistant-window-close";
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
}

impl Default for AssistantWindowSettings {
    fn default() -> Self {
        Self {
            closing: ClosingChoice::Bar,
            words_in_bar: false,
            bar_on_top: true,
            small_on_top: false,
            large_on_top: false,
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
}

/// The last place, in the app's state. In memory only.
#[derive(Default)]
struct LastPlace(Mutex<Option<Placed>>);

/// What the page hears when the person asks for the window.
#[derive(Clone, Copy, Debug, Serialize)]
struct OpenRequest {
    size: WindowSize,
    /// A conversation starts too.
    start: bool,
}

/// Create the window, hidden, so its page listens from the start. Without it
/// the main window keeps the assistant.
pub fn create(app: &tauri::App) {
    app.manage(LastPlace::default());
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
            if let Err(error) = closing.emit_to(ASSISTANT_WINDOW, CLOSE_EVENT, ()) {
                eprintln!("heem: could not ask the assistant's page to close: {error}");
                let _ = closing.hide();
            }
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
    if let Err(error) = app.emit_to(ASSISTANT_WINDOW, OPEN_EVENT, OpenRequest { size, start }) {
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
/// itself, as the sign that the assistant hears, and takes no keyboard.
#[tauri::command]
pub fn assistant_window_show(app: AppHandle, size: WindowSize, asked: bool) {
    let Some(window) = app.get_webview_window(ASSISTANT_WINDOW) else {
        return;
    };
    if asked
        && let Some(store) = app.try_state::<Arc<DeviceStore>>()
        && let Err(error) =
            store::write_last_size(&store, size, chrono::Utc::now().timestamp_millis())
    {
        eprintln!("heem: could not keep the assistant window's size: {error}");
    }
    let place = arrange(&app, &window, size);
    let _ = window.set_focusable(asked);
    // Placed before and after it is shown, as the launcher is.
    let _ = window.show();
    if let Some(place) = place {
        let _ = window.set_position(place);
    }
    if asked {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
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
    let placed = Placed {
        left: right - width,
        top,
        width,
    };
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
    settings_of(&app)
}

/// Keep the choices, and tell every page.
#[tauri::command]
pub fn assistant_window_settings_save(
    app: AppHandle,
    settings: AssistantWindowSettings,
) -> Result<(), String> {
    let store = app
        .try_state::<Arc<DeviceStore>>()
        .ok_or("this app keeps no settings")?;
    store::write_settings(&store, &settings).map_err(|error| error.to_string())?;
    app.emit(SETTINGS_EVENT, settings)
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
