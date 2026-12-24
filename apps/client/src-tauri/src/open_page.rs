//! Opening the page a card in Chat points at. The app does it itself: the
//! opener plugin starts the browser with the app's own environment, which in
//! an AppImage makes it crash (see [`crate::child_environment`]).

// On Linux nothing here uses the plugin; the phone and the other desktops do,
// so it stays a dependency of them all.
#[cfg(target_os = "linux")]
use tauri_plugin_opener as _;

/// Open `url` in the person's browser. Only the main window shows cards, so
/// only it may ask.
#[tauri::command]
pub fn open_page(window: tauri::WebviewWindow, url: String) -> Result<(), String> {
    let allowed = url.starts_with("https://") || (cfg!(desktop) && url.starts_with("http://"));
    if window.label() != "main" || !allowed {
        return Err("The page may not be opened.".to_owned());
    }
    #[cfg(desktop)]
    {
        use crate::device_clipboard::{Opener, SystemOpener};
        SystemOpener
            .open(url.as_ref())
            .map_err(|error| error.to_string())
    }
    #[cfg(mobile)]
    {
        use tauri_plugin_opener::OpenerExt;
        window
            .opener()
            .open_url(url, None::<&str>)
            .map_err(|error| error.to_string())
    }
}
