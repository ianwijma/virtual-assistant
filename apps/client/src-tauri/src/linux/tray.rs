//! The tray icon (decisions 313, 366, 451): the solid small logo, and a menu
//! with the launcher, the settings, the state of the connection and quit.
//! On Linux it needs `libayatana-appindicator3` at run time.

use std::sync::{Mutex, OnceLock};

use heem_bridge::relay::SessionEvent;
use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::launcher::{LauncherCommand, bring_launcher_forward, launcher_hand_over};

const MENU_LAUNCHER: &str = "tray-launcher";
const MENU_SETTINGS: &str = "tray-settings";
const MENU_QUIT: &str = "tray-quit";

/// The logo in one mid grey, 64x64 (decision 451). Tauri has no template icon on
/// Linux, so the grey is chosen to read on a light and a dark panel.
const ICON_PNG: &[u8] = include_bytes!("../../icons/tray.png");

/// The state of the connection to the server, as the menu shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Connected,
    Disconnected,
}

impl ConnectionState {
    fn label(self) -> &'static str {
        match self {
            Self::Connected => "Connected",
            Self::Disconnected => "Not connected",
        }
    }
}

/// The app whose tray follows the connection, set once the tray exists.
static APP: OnceLock<AppHandle> = OnceLock::new();

/// The last state of the connection seen, kept even before the tray exists:
/// the relay may sign in before the app's setup builds the tray.
static LAST_STATE: Mutex<ConnectionState> = Mutex::new(ConnectionState::Disconnected);

/// The menu line that shows the connection state, kept to change its text.
struct ConnectionLine(Mutex<MenuItem<Wry>>);

fn logo() -> Result<Image<'static>, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(ICON_PNG))
        .read_info()
        .map_err(|error| error.to_string())?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("icon too large")?];
    let frame = reader
        .next_frame(&mut pixels)
        .map_err(|error| error.to_string())?;
    pixels.truncate(frame.buffer_size());
    Ok(Image::new_owned(pixels, frame.width, frame.height))
}

/// Put the icon in the system tray. A failure is logged and does not stop the app.
pub fn build_tray(app: &AppHandle) {
    if let Err(error) = try_build_tray(app) {
        eprintln!("heem: could not make the tray icon: {error}");
    }
}

fn try_build_tray(app: &AppHandle) -> Result<(), String> {
    let launcher = MenuItem::with_id(app, MENU_LAUNCHER, "Open the launcher", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let settings = MenuItem::with_id(app, MENU_SETTINGS, "Settings", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let connection = MenuItem::with_id(
        app,
        "tray-connection",
        ConnectionState::Disconnected.label(),
        false,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let line = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let quit =
        MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>).map_err(|e| e.to_string())?;
    let menu = Menu::with_items(app, &[&launcher, &settings, &connection, &line, &quit])
        .map_err(|e| e.to_string())?;
    TrayIconBuilder::with_id("heem")
        .icon(logo()?)
        .tooltip("Heem")
        .menu(&menu)
        .on_menu_event(on_menu_event)
        .build(app)
        .map_err(|e| e.to_string())?;
    app.manage(ConnectionLine(Mutex::new(connection)));
    let _ = APP.set(app.clone());
    // Apply what the relay already told, before the tray existed.
    let last = *LAST_STATE.lock().unwrap_or_else(|e| e.into_inner());
    set_connection_state(app, last);
    Ok(())
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        MENU_LAUNCHER => bring_launcher_forward(app),
        MENU_SETTINGS => {
            if let Err(error) = launcher_hand_over(app.clone(), LauncherCommand::OpenSettings) {
                eprintln!("heem: could not open the settings from the tray: {error}");
            }
        }
        MENU_QUIT => app.exit(0),
        _ => {}
    }
}

/// Follow the connection to the server: signed in shows "Connected", an
/// ended connection "Not connected".
pub fn on_session_event(event: &SessionEvent) {
    let state = match event {
        SessionEvent::SignedIn(_) => ConnectionState::Connected,
        SessionEvent::Ended(_) => ConnectionState::Disconnected,
        SessionEvent::Started(_) => return,
    };
    *LAST_STATE.lock().unwrap_or_else(|e| e.into_inner()) = state;
    if let Some(app) = APP.get() {
        set_connection_state(app, state);
    }
}

/// Show the state of the connection in the tray menu.
pub fn set_connection_state(app: &AppHandle, state: ConnectionState) {
    // `set_text` waits for the main thread: no lock is held across it.
    let item = app
        .try_state::<ConnectionLine>()
        .and_then(|line| line.0.lock().ok().map(|item| item.clone()));
    if let Some(item) = item
        && let Err(error) = item.set_text(state.label())
    {
        eprintln!("heem: could not update the tray's connection line: {error}");
    }
}
