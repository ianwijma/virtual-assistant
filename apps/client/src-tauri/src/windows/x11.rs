//! Window actions on X11, done through EWMH: the window manager is asked with
//! client messages to the root window.

use std::time::{Duration, Instant};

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

/// Pick the window a command is about. `windows` are in stacking order, the
/// topmost last (the window used last). Matching ignores case.
///
/// 1. The candidates are the windows that contain every given text: the
///    application name in either name of `WM_CLASS`, the title in the title.
/// 2. The exact ones are the candidates whose name or whose title (each given
///    one) equals the wanted text.
/// 3. One exact window is picked. Of several, the topmost is picked.
/// 4. With no exact window, one candidate is picked, and several are `Several`.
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
    let name_matches = |window: &WindowNames, same: fn(&str, &str) -> bool| {
        application_name.as_ref().is_some_and(|wanted| {
            window
                .class_names
                .iter()
                .any(|name| same(&name.to_lowercase(), wanted))
        })
    };
    let title_matches = |window: &WindowNames, same: fn(&str, &str) -> bool| {
        window_title
            .as_ref()
            .is_some_and(|wanted| same(&window.title.to_lowercase(), wanted))
    };
    let contains = |name: &str, wanted: &str| name.contains(wanted);
    let equals = |name: &str, wanted: &str| name == wanted;
    let candidates: Vec<usize> = windows
        .iter()
        .enumerate()
        .filter(|(_, window)| {
            (application_name.is_none() || name_matches(window, contains))
                && (window_title.is_none() || title_matches(window, contains))
        })
        .map(|(index, _)| index)
        .collect();
    let exact = candidates.iter().copied().rfind(|index| {
        name_matches(&windows[*index], equals) || title_matches(&windows[*index], equals)
    });
    if let Some(index) = exact {
        return PickedWindow::One(index);
    }
    match candidates.len() {
        0 => PickedWindow::None,
        1 => PickedWindow::One(candidates[0]),
        _ => PickedWindow::Several(candidates),
    }
}

/// The window manager features the window actions need.
const REQUIRED_FEATURES: [&str; 7] = [
    "_NET_CLIENT_LIST",
    "_NET_CLIENT_LIST_STACKING",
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
    let mut windows = Vec::new();
    let mut names: Vec<WindowNames> = Vec::new();
    for window in client_windows(&connection, root).map_err(|error| error.to_string())? {
        // The app's own windows are never a target.
        if window_process(&connection, window).map_err(|error| error.to_string())?
            == Some(std::process::id())
        {
            continue;
        }
        names.push(window_names(&connection, window).map_err(|error| error.to_string())?);
        windows.push(window);
    }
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
    let sent = match action {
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
    };
    sent.map_err(|error| error.to_string())?;
    // The window manager may ignore the request, so Done is told only when the
    // window is seen in its new state.
    let deadline = Instant::now() + STATE_WAIT;
    loop {
        if reached(&connection, root, window, action).map_err(|error| error.to_string())? {
            return Ok(DeviceCommandResult::Done);
        }
        if Instant::now() >= deadline {
            return Ok(DeviceCommandResult::Failed);
        }
        std::thread::sleep(STATE_POLL);
    }
}

/// How long to wait for the window manager to apply an action.
const STATE_WAIT: Duration = Duration::from_secs(1);
/// How often the window state is looked at while waiting.
const STATE_POLL: Duration = Duration::from_millis(50);

/// Whether the window is now in the state `action` asks for.
fn reached(
    connection: &RustConnection,
    root: Window,
    window: Window,
    action: WindowActionKind,
) -> Result<bool, X11Error> {
    match action {
        WindowActionKind::BringForward => {
            if is_hidden(connection, window)? {
                return Ok(false);
            }
            let active = atom_list(connection, root, "_NET_ACTIVE_WINDOW", AtomEnum::WINDOW)?;
            if active.first() == Some(&window) {
                return Ok(true);
            }
            Ok(client_windows(connection, root)?.last() == Some(&window))
        }
        WindowActionKind::Minimize => is_hidden(connection, window),
        WindowActionKind::Maximize => {
            let vertical = atom(connection, "_NET_WM_STATE_MAXIMIZED_VERT")?;
            let horizontal = atom(connection, "_NET_WM_STATE_MAXIMIZED_HORZ")?;
            let states = atom_list(connection, window, "_NET_WM_STATE", AtomEnum::ATOM)?;
            Ok(states.contains(&vertical) && states.contains(&horizontal))
        }
        WindowActionKind::Close => {
            let list = atom_list(connection, root, "_NET_CLIENT_LIST", AtomEnum::WINDOW)?;
            Ok(!list.contains(&window))
        }
    }
}

/// Whether the window is minimized: `_NET_WM_STATE_HIDDEN` is set, or the old
/// `WM_STATE` says iconic.
fn is_hidden(connection: &RustConnection, window: Window) -> Result<bool, X11Error> {
    let hidden = atom(connection, "_NET_WM_STATE_HIDDEN")?;
    let states = atom_list(connection, window, "_NET_WM_STATE", AtomEnum::ATOM)?;
    if states.contains(&hidden) {
        return Ok(true);
    }
    let wm_state = atom(connection, "WM_STATE")?;
    let legacy = connection
        .get_property(false, window, wm_state, wm_state, 0, 2)?
        .reply()?;
    Ok(legacy.value32().and_then(|mut values| values.next()) == Some(ICONIC_STATE))
}

/// The process that owns the window, from `_NET_WM_PID`, when it says.
fn window_process(connection: &RustConnection, window: Window) -> Result<Option<u32>, X11Error> {
    Ok(
        atom_list(connection, window, "_NET_WM_PID", AtomEnum::CARDINAL)?
            .first()
            .copied(),
    )
}

/// The 32-bit values of a property, empty when the property is not set.
fn atom_list(
    connection: &RustConnection,
    window: Window,
    property: &str,
    property_type: AtomEnum,
) -> Result<Vec<u32>, X11Error> {
    let property = atom(connection, property)?;
    let reply = connection
        .get_property(false, window, property, property_type, 0, 4096)?
        .reply()?;
    Ok(reply
        .value32()
        .map(|values| values.collect())
        .unwrap_or_default())
}

type X11Error = Box<dyn std::error::Error>;

fn atom(connection: &RustConnection, name: &str) -> Result<Atom, X11Error> {
    Ok(connection
        .intern_atom(false, name.as_bytes())?
        .reply()?
        .atom)
}

/// The windows the window manager manages, bottom to top, from
/// `_NET_CLIENT_LIST_STACKING`. The window manager must support it (the
/// capability check requires it), because "the window used last" is read from
/// this order.
fn client_windows(connection: &RustConnection, root: Window) -> Result<Vec<Window>, X11Error> {
    atom_list(
        connection,
        root,
        "_NET_CLIENT_LIST_STACKING",
        AtomEnum::WINDOW,
    )
}

fn window_names(connection: &RustConnection, window: Window) -> Result<WindowNames, X11Error> {
    Ok(WindowNames {
        class_names: window_class(connection, window)?,
        title: window_title(connection, window)?,
    })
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
    fn of_several_exact_matches_the_topmost_is_picked() {
        // In stacking order, the topmost last.
        let windows = [
            window(&["navigator", "Firefox"], "Inbox - Mail"),
            window(&["gnome-terminal", "Gnome-terminal"], "ian@box: ~"),
            window(&["navigator", "Firefox"], "Docs"),
        ];
        assert_eq!(
            pick_window(&windows, Some("firefox"), None),
            PickedWindow::One(2)
        );
    }

    #[test]
    fn an_exact_match_on_the_name_or_the_title_beats_a_partial_match_on_the_other() {
        let windows = [
            window(&["Navigator", "Firefox"], "Firefox / Inbox - Mail"),
            window(
                &["navigator", "Firefox-beta"],
                "Firefox Beta / Inbox - Work",
            ),
        ];
        assert_eq!(
            pick_window(&windows, Some("firefox"), Some("inbox")),
            PickedWindow::One(0)
        );
        // The same windows in the other stacking order give the same answer.
        let reversed = [windows[1].clone(), windows[0].clone()];
        assert_eq!(
            pick_window(&reversed, Some("firefox"), Some("inbox")),
            PickedWindow::One(1)
        );
    }

    #[test]
    fn no_candidate_is_no_match_even_when_another_window_matches_one_criterion() {
        let windows = [window(&["navigator", "Firefox"], "Inbox - Mail")];
        assert_eq!(
            pick_window(&windows, Some("firefox"), Some("docs")),
            PickedWindow::None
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
