//! Where the windows of the app stand on GNOME with Wayland. An app cannot
//! place its own window there, so our GNOME extension does it
//! (`apps/client/gnome-extension`, `windows.js`): the app names a window by its
//! title and gives a rule for it.
//!
//! The calls wait for an answer. After the start, make them off the main thread.

use std::time::Duration;

use dbus::arg::{PropMap, Variant};
use dbus::blocking::Connection;
use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;

const NAME: &str = "app.heem.Shell";
const PATH: &str = "/app/heem/Shell";
/// How long GNOME may take to answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(1);

/// The first version of the extension's interface with `KeepWindow`.
pub const KEEPS_WINDOWS_SINCE: u32 = 2;

/// How the extension keeps a window.
#[derive(Clone, Copy, Debug)]
pub struct WindowRule {
    /// The distance to the top and the right edge of the screen's free area,
    /// in logical pixels. The screen is the one with the pointer when the
    /// window shows.
    pub distance_to_top_right: u32,
    /// Above every other window, a full-screen one too.
    pub above: bool,
    pub on_every_workspace: bool,
    /// False: it never gets the keyboard, also not with a click.
    pub takes_keyboard: bool,
    /// Whether the overview and the window switcher show it. GNOME before 49
    /// always does.
    pub in_window_lists: bool,
    /// Not seen for the first moment of a share or a recording, so that the app
    /// has the time to hide its text.
    pub hides_when_sharing_starts: bool,
}

/// The version of the interface of the extension that GNOME runs now. None
/// without the extension, also while the computer is locked.
pub fn running_version() -> Option<u32> {
    let connection = Connection::new_session().ok()?;
    connection
        .with_proxy(NAME, PATH, ANSWER_TIMEOUT)
        .get(NAME, "Version")
        .ok()
}

/// Whether the extension can keep windows now.
pub fn keeps_windows() -> bool {
    running_version().is_some_and(|version| version >= KEEPS_WINDOWS_SINCE)
}

/// Have the window of this process with this title kept by this rule, from now
/// on. The extension takes the process from the call and from the window. In a
/// sandbox such as Flatpak a call comes from the sandbox's own helper, so there
/// the two would differ and no rule would hold: the app ships in none.
pub fn keep_window(title: &str, rule: &WindowRule) -> Result<(), dbus::Error> {
    let mut values = PropMap::new();
    values.insert(
        "distance_to_top_right".to_owned(),
        Variant(Box::new(rule.distance_to_top_right)),
    );
    for (name, value) in [
        ("above", rule.above),
        ("on_every_workspace", rule.on_every_workspace),
        ("takes_keyboard", rule.takes_keyboard),
        ("in_window_lists", rule.in_window_lists),
        ("hides_when_sharing_starts", rule.hides_when_sharing_starts),
    ] {
        values.insert(name.to_owned(), Variant(Box::new(value)));
    }
    let connection = Connection::new_session()?;
    connection
        .with_proxy(NAME, PATH, ANSWER_TIMEOUT)
        .method_call(NAME, "KeepWindow", (title, values))
}
