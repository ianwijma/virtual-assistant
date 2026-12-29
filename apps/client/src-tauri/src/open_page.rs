//! Opening the page a card in Chat points at. The app does it itself: the
//! opener plugin starts the browser with the app's own environment, which in
//! an AppImage makes it crash (see [`crate::child_environment`]).

// On Linux nothing here uses the plugin; the phone and the other desktops do,
// so it stays a dependency of them all.
#[cfg(target_os = "linux")]
use tauri_plugin_opener as _;

/// Whether `url` is a web address the page may have opened: `https://` or
/// `http://` on a desktop, `https://` only on the phone. Anything else, such as
/// a file, a `mailto:` or an option for the opener, is refused.
fn is_allowed(url: &str, on_desktop: bool) -> bool {
    url.starts_with("https://") || (on_desktop && url.starts_with("http://"))
}

/// Whether the window `label` has a conversation, with the cards in it: the
/// main window, the assistant's own and the launcher, which has the chats.
pub fn shows_cards(label: &str) -> bool {
    matches!(label, "main" | "assistant" | "launcher")
}

/// Open `url` in the person's browser. Only a window with a conversation shows
/// cards, so only such a one may ask. The address is one argument of the
/// opener, with no shell.
/// Not on the main thread: it waits a moment to see whether the opener fails.
#[tauri::command(async)]
pub fn open_page(window: tauri::WebviewWindow, url: String) -> Result<(), String> {
    if !shows_cards(window.label()) || !is_allowed(&url, cfg!(desktop)) {
        return Err("The page may not be opened.".to_owned());
    }
    #[cfg(desktop)]
    {
        crate::device_clipboard::SystemOpener
            .open_and_watch(url.as_ref())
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

#[cfg(test)]
mod tests {
    use super::is_allowed;

    #[test]
    fn web_addresses_are_opened() {
        assert!(is_allowed("https://example.com/a?b=1&c=$(id)", true));
        assert!(is_allowed("http://192.168.0.2/", true));
        assert!(is_allowed("https://example.com/", false));
    }

    #[test]
    fn anything_else_is_refused() {
        for url in [
            "",
            "example.com",
            "/etc/passwd",
            "file:///etc/passwd",
            "mailto:a@example.com",
            "javascript:alert(1)",
            "--help",
            " https://example.com/",
            "HTTPS://example.com/",
            "https:example.com",
        ] {
            assert!(!is_allowed(url, true), "{url}");
        }
        assert!(!is_allowed("http://example.com/", false));
    }
}
