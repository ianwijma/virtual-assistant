//! Window actions on X11, done through EWMH: the window manager is asked with
//! client messages to the root window.

use heem_protocol::device_control::{DeviceCommandResult, WindowActionKind};
use x11rb::CURRENT_TIME;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, Window,
};
use x11rb::rust_connection::RustConnection;

/// The `WM_CHANGE_STATE` state of a minimized window.
const ICONIC_STATE: u32 = 3;
/// The `_NET_WM_STATE` request to add a state.
const STATE_ADD: u32 = 1;
/// The source of a request: a normal application.
const SOURCE_APPLICATION: u32 = 1;
/// The source of an activation, by the same numbering: a pager or a tool.
const SOURCE_PAGER: u32 = 2;

/// What a window is called, for picking it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowNames {
    /// The instance name and the class name of `WM_CLASS`.
    pub class_names: Vec<String>,
    /// `_NET_WM_NAME`, or `WM_NAME` when that is missing.
    pub title: String,
}

/// Whether this session is X11: the session type says so, or there is no
/// Wayland display and there is an X display.
pub fn session_is_x11() -> bool {
    session_is_x11_from(
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
        std::env::var_os("DISPLAY").is_some(),
    )
}

fn session_is_x11_from(session_type: Option<&str>, has_wayland: bool, has_display: bool) -> bool {
    match session_type {
        Some("x11") => true,
        Some("wayland") => false,
        _ => !has_wayland && has_display,
    }
}

/// Which window a command picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickedWindow {
    /// No window matches.
    None,
    /// The index of the one window that is picked.
    One(usize),
    /// The indexes of the several windows that match.
    Several(Vec<usize>),
}

/// Pick the window a command is about. Matching ignores case; the application
/// name is tried against both names of `WM_CLASS`, and when both the name and
/// the title are given, both must match. A window whose given names are all
/// equal to the wanted ones wins; when there is none, the windows that contain
/// the wanted text count. Either way, several windows are `Several`.
pub fn pick_window(
    windows: &[WindowNames],
    application_name: Option<&str>,
    window_title: Option<&str>,
) -> PickedWindow {
    if application_name.is_none() && window_title.is_none() {
        return PickedWindow::None;
    }
    let application_name = application_name.map(str::to_lowercase);
    let window_title = window_title.map(str::to_lowercase);
    let matching = |same: fn(&str, &str) -> bool| -> Vec<usize> {
        windows
            .iter()
            .enumerate()
            .filter(|(_, window)| {
                let application_matches = application_name.as_ref().is_none_or(|wanted| {
                    window
                        .class_names
                        .iter()
                        .any(|name| same(&name.to_lowercase(), wanted))
                });
                let title_matches = window_title
                    .as_ref()
                    .is_none_or(|wanted| same(&window.title.to_lowercase(), wanted));
                application_matches && title_matches
            })
            .map(|(index, _)| index)
            .collect()
    };
    let mut found = matching(|name, wanted| name == wanted);
    if found.is_empty() {
        found = matching(|name, wanted| name.contains(wanted));
    }
    match found.len() {
        0 => PickedWindow::None,
        1 => PickedWindow::One(found[0]),
        _ => PickedWindow::Several(found),
    }
}

/// The window manager features the window actions need.
const REQUIRED_FEATURES: [&str; 6] = [
    "_NET_CLIENT_LIST",
    "_NET_ACTIVE_WINDOW",
    "_NET_CLOSE_WINDOW",
    "_NET_WM_STATE",
    "_NET_WM_STATE_MAXIMIZED_VERT",
    "_NET_WM_STATE_MAXIMIZED_HORZ",
];

/// Whether X11 can be reached and the window manager says (`_NET_SUPPORTED`
/// on the root window) that it supports every feature the window actions need.
pub fn window_control_supported() -> bool {
    session_is_x11() && supports_required_features().unwrap_or(false)
}

fn supports_required_features() -> Result<bool, X11Error> {
    let (connection, screen_number) = RustConnection::connect(None)?;
    let root = connection.setup().roots[screen_number].root;
    let supported = atom(&connection, "_NET_SUPPORTED")?;
    let reply = connection
        .get_property(false, root, supported, AtomEnum::ATOM, 0, 4096)?
        .reply()?;
    let supported: Vec<Atom> = reply
        .value32()
        .map(|atoms| atoms.collect())
        .unwrap_or_default();
    for feature in REQUIRED_FEATURES {
        if !supported.contains(&atom(&connection, feature)?) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Do `action` on the window that is picked. With no window picked, or several,
/// nothing is done and the result says so.
pub fn act_on_window(
    action: WindowActionKind,
    application_name: Option<&str>,
    window_title: Option<&str>,
) -> Result<DeviceCommandResult, String> {
    let (connection, screen_number) =
        RustConnection::connect(None).map_err(|error| error.to_string())?;
    let root = connection.setup().roots[screen_number].root;
    let windows = client_windows(&connection, root).map_err(|error| error.to_string())?;
    let names: Vec<WindowNames> = windows
        .iter()
        .map(|window| window_names(&connection, *window))
        .collect();
    let index = match pick_window(&names, application_name, window_title) {
        PickedWindow::One(index) => index,
        PickedWindow::None => return Ok(DeviceCommandResult::NoMatch),
        PickedWindow::Several(indexes) => {
            return Ok(DeviceCommandResult::Ambiguous {
                window_titles: indexes
                    .into_iter()
                    .map(|index| names[index].title.clone())
                    .collect(),
            });
        }
    };
    let window = windows[index];
    match action {
        WindowActionKind::BringForward => send_to_root(
            &connection,
            root,
            window,
            "_NET_ACTIVE_WINDOW",
            [SOURCE_PAGER, CURRENT_TIME, 0, 0, 0],
        ),
        WindowActionKind::Minimize => send_to_root(
            &connection,
            root,
            window,
            "WM_CHANGE_STATE",
            [ICONIC_STATE, 0, 0, 0, 0],
        ),
        WindowActionKind::Maximize => {
            let vertical = atom(&connection, "_NET_WM_STATE_MAXIMIZED_VERT")
                .map_err(|error| error.to_string())?;
            let horizontal = atom(&connection, "_NET_WM_STATE_MAXIMIZED_HORZ")
                .map_err(|error| error.to_string())?;
            send_to_root(
                &connection,
                root,
                window,
                "_NET_WM_STATE",
                [STATE_ADD, vertical, horizontal, SOURCE_APPLICATION, 0],
            )
        }
        WindowActionKind::Close => send_to_root(
            &connection,
            root,
            window,
            "_NET_CLOSE_WINDOW",
            [CURRENT_TIME, SOURCE_APPLICATION, 0, 0, 0],
        ),
    }
    .map_err(|error| error.to_string())?;
    Ok(DeviceCommandResult::Done)
}

type X11Error = Box<dyn std::error::Error>;

fn atom(connection: &RustConnection, name: &str) -> Result<Atom, X11Error> {
    Ok(connection
        .intern_atom(false, name.as_bytes())?
        .reply()?
        .atom)
}

/// The windows the window manager manages, from `_NET_CLIENT_LIST`.
fn client_windows(connection: &RustConnection, root: Window) -> Result<Vec<Window>, X11Error> {
    let list = atom(connection, "_NET_CLIENT_LIST")?;
    let reply = connection
        .get_property(false, root, list, AtomEnum::WINDOW, 0, 4096)?
        .reply()?;
    Ok(reply
        .value32()
        .map(|windows| windows.collect())
        .unwrap_or_default())
}

fn window_names(connection: &RustConnection, window: Window) -> WindowNames {
    WindowNames {
        class_names: window_class(connection, window).unwrap_or_default(),
        title: window_title(connection, window).unwrap_or_default(),
    }
}

/// `WM_CLASS` holds the instance name and the class name, each ended by a nul.
fn window_class(connection: &RustConnection, window: Window) -> Result<Vec<String>, X11Error> {
    let reply = connection
        .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 1024)?
        .reply()?;
    Ok(reply
        .value
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect())
}

/// `_NET_WM_NAME`, falling back to `WM_NAME`.
fn window_title(connection: &RustConnection, window: Window) -> Result<String, X11Error> {
    let net_name = atom(connection, "_NET_WM_NAME")?;
    let utf8 = atom(connection, "UTF8_STRING")?;
    let reply = connection
        .get_property(false, window, net_name, utf8, 0, 1024)?
        .reply()?;
    if !reply.value.is_empty() {
        return Ok(String::from_utf8_lossy(&reply.value).into_owned());
    }
    let reply = connection
        .get_property(false, window, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 1024)?
        .reply()?;
    Ok(String::from_utf8_lossy(&reply.value).into_owned())
}

/// Ask the window manager, through the root window, to do something to `window`.
fn send_to_root(
    connection: &RustConnection,
    root: Window,
    window: Window,
    message: &str,
    data: [u32; 5],
) -> Result<(), X11Error> {
    let event = ClientMessageEvent::new(32, window, atom(connection, message)?, data);
    connection.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    )?;
    // A round trip: the connection is dropped on return, and a request that the
    // X server has not read yet can be lost with it (seen under load: the
    // outcome was "done" and the window manager never got the message).
    connection.get_input_focus()?.reply()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(class_names: &[&str], title: &str) -> WindowNames {
        WindowNames {
            class_names: class_names.iter().map(|name| name.to_string()).collect(),
            title: title.to_string(),
        }
    }

    #[test]
    fn one_exact_match_wins_over_substring_matches() {
        let windows = [
            window(&["code", "Code"], "main.rs"),
            window(&["code-insiders", "Code-insiders"], "lib.rs"),
        ];
        assert_eq!(
            pick_window(&windows, Some("CODE"), None),
            PickedWindow::One(0)
        );
        assert_eq!(
            pick_window(&windows, None, Some("lib.rs")),
            PickedWindow::One(1)
        );
    }

    #[test]
    fn several_exact_matches_are_ambiguous() {
        let windows = [
            window(&["navigator", "Firefox"], "Inbox - Mail"),
            window(&["gnome-terminal", "Gnome-terminal"], "ian@box: ~"),
            window(&["navigator", "Firefox"], "Docs"),
        ];
        assert_eq!(
            pick_window(&windows, Some("firefox"), None),
            PickedWindow::Several(vec![0, 2])
        );
    }

    #[test]
    fn with_no_exact_match_one_substring_match_is_picked() {
        let windows = [
            window(&["navigator", "Firefox"], "Inbox - Mail"),
            window(&["gnome-terminal", "Gnome-terminal"], "ian@box: ~"),
        ];
        assert_eq!(
            pick_window(&windows, Some("fire"), None),
            PickedWindow::One(0)
        );
        assert_eq!(
            pick_window(&windows, None, Some("ian@")),
            PickedWindow::One(1)
        );
    }

    #[test]
    fn with_no_exact_match_several_substring_matches_are_ambiguous_and_none_is_no_match() {
        let windows = [
            window(&["navigator", "Firefox"], "Inbox - Mail"),
            window(&["navigator", "Firefox"], "Docs"),
            window(&["gnome-terminal", "Gnome-terminal"], "ian@box: ~"),
        ];
        assert_eq!(
            pick_window(&windows, Some("fire"), None),
            PickedWindow::Several(vec![0, 1])
        );
        assert_eq!(
            pick_window(&windows, Some("terminal"), Some("docs")),
            PickedWindow::None
        );
        assert_eq!(pick_window(&windows, None, None), PickedWindow::None);
    }

    #[test]
    fn x11_is_told_by_the_session_type_then_by_the_displays() {
        assert!(session_is_x11_from(Some("x11"), true, true));
        assert!(!session_is_x11_from(Some("wayland"), false, true));
        assert!(session_is_x11_from(None, false, true));
        assert!(!session_is_x11_from(None, true, true));
        assert!(!session_is_x11_from(None, false, false));
    }
}
