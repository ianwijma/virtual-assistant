//! Where a copy came from: whether a password manager put it on the clipboard,
//! and the application that was active when it was copied.
//!
//! A password manager marks its copy with the format `x-kde-passwordManagerHint`
//! holding `secret` (the KeePassXC convention, keepassxreboot/keepassxc#1969).
//! On X11 the formats are read from the CLIPBOARD selection (x11rb); on Wayland
//! through the data-control protocol (wl-clipboard-rs). The active application is
//! read on X11 only: Wayland gives an app no way to see the focused window.

/// The format a password manager offers next to its copy.
pub const PASSWORD_MANAGER_HINT_MIME: &str = "x-kde-passwordManagerHint";

/// What the watcher asks the system about a new copy. A seam, so a test can
/// inject the answers.
pub trait CopySources {
    /// Whether a password manager put the current copy on the clipboard.
    fn copied_by_password_manager(&self) -> bool;
    /// The name of the application that is active now, when it can be told.
    fn active_application_name(&self) -> Option<String>;
    /// Whether the clipboard is still the copy that was read, checked after the
    /// hint. `read_again` re-reads it and compares.
    fn clipboard_unchanged(&self, _read_again: &dyn Fn() -> bool) -> bool {
        true
    }
    /// Who owns the clipboard now. Read before the text and again after the hint.
    fn selection_owner(&self) -> SelectionOwner {
        SelectionOwner::NotTracked
    }
}

/// The owner of the clipboard at one moment, to show that the text and the hint
/// come from the same owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionOwner {
    /// The X11 window that owns the CLIPBOARD selection.
    Window(u32),
    /// The owner should be readable and is not (X11 without an owner, or no answer).
    Unreadable,
    /// The platform gives no owner to compare (Wayland, and other systems).
    NotTracked,
}

/// Whether the owner is shown to be the same before and after. An owner that
/// cannot be read, or that changed, means the two reads may be of different copies.
pub fn same_owner(before: SelectionOwner, after: SelectionOwner) -> bool {
    match (before, after) {
        (SelectionOwner::Unreadable, _) | (_, SelectionOwner::Unreadable) => false,
        (before, after) => before == after,
    }
}

/// The answers of the running system.
pub struct SystemSources;

impl CopySources for SystemSources {
    fn copied_by_password_manager(&self) -> bool {
        password_manager_hint()
    }

    fn active_application_name(&self) -> Option<String> {
        active_application_name()
    }

    fn clipboard_unchanged(&self, read_again: &dyn Fn() -> bool) -> bool {
        read_again()
    }

    fn selection_owner(&self) -> SelectionOwner {
        selection_owner()
    }
}

/// The owner of the clipboard. Wayland's data-control protocol hands out offers,
/// not owners, so there it is not tracked; the hint lookup alone vouches there.
#[cfg(target_os = "linux")]
fn selection_owner() -> SelectionOwner {
    if on_wayland() {
        return SelectionOwner::NotTracked;
    }
    x11::selection_owner().map_or(SelectionOwner::Unreadable, SelectionOwner::Window)
}

#[cfg(not(target_os = "linux"))]
fn selection_owner() -> SelectionOwner {
    SelectionOwner::NotTracked
}

/// Whether the clipboard offers the password-manager hint with the value `secret`.
/// When the formats or the hint cannot be read (on Linux), the answer is `true`:
/// a copy that cannot be vouched for stays on this device.
pub fn password_manager_hint() -> bool {
    let offered = offered_mime_types();
    #[cfg(target_os = "linux")]
    if offered.is_empty() {
        return true;
    }
    if !offered
        .iter()
        .any(|mime| mime == PASSWORD_MANAGER_HINT_MIME)
    {
        return false;
    }
    read_hint().is_none_or(|value| value.trim_matches('\0').trim() == "secret")
}

#[cfg(target_os = "linux")]
fn on_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty())
}

/// The formats the clipboard offers now. Empty when they cannot be read.
#[cfg(target_os = "linux")]
pub fn offered_mime_types() -> Vec<String> {
    if on_wayland() {
        // No fall back to XWayland: its formats may lack the hint of the offer that
        // supplied the text, so a failed lookup leaves the copy local.
        return wl_clipboard_rs::paste::get_mime_types_ordered(
            wl_clipboard_rs::paste::ClipboardType::Regular,
            wl_clipboard_rs::paste::Seat::Unspecified,
        )
        .unwrap_or_default();
    }
    x11::offered_mime_types()
}

#[cfg(target_os = "linux")]
fn read_hint() -> Option<String> {
    use std::io::Read;
    if on_wayland() {
        // A failed read is `None`, which counts as a password: no XWayland fall back.
        let (reader, _) = wl_clipboard_rs::paste::get_contents(
            wl_clipboard_rs::paste::ClipboardType::Regular,
            wl_clipboard_rs::paste::Seat::Unspecified,
            wl_clipboard_rs::paste::MimeType::Specific(PASSWORD_MANAGER_HINT_MIME),
        )
        .ok()?;
        let mut value = String::new();
        reader.take(64).read_to_string(&mut value).ok()?;
        return Some(value);
    }
    x11::read_target(PASSWORD_MANAGER_HINT_MIME).map(|bytes| String::from_utf8_lossy(&bytes).into())
}

/// The class of the active window on X11. `None` on Wayland and when unknown.
#[cfg(target_os = "linux")]
pub fn active_application_name() -> Option<String> {
    x11::active_application_name()
}

#[cfg(not(target_os = "linux"))]
pub fn offered_mime_types() -> Vec<String> {
    Vec::new()
}

#[cfg(not(target_os = "linux"))]
fn read_hint() -> Option<String> {
    None
}

#[cfg(not(target_os = "linux"))]
pub fn active_application_name() -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
mod x11 {
    use std::time::{Duration, Instant};

    use x11rb::COPY_DEPTH_FROM_PARENT;
    use x11rb::CURRENT_TIME;
    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{
        Atom, AtomEnum, ConnectionExt, CreateWindowAux, EventMask, WindowClass,
    };
    use x11rb::rust_connection::RustConnection;

    /// How long the owner of the clipboard has to answer.
    const ANSWER_WITHIN: Duration = Duration::from_millis(300);

    fn atom(connection: &RustConnection, name: &str) -> Option<Atom> {
        Some(
            connection
                .intern_atom(false, name.as_bytes())
                .ok()?
                .reply()
                .ok()?
                .atom,
        )
    }

    /// Ask the owner of the CLIPBOARD selection for one target and return the
    /// value as 8-bit bytes, or as the raw bytes of a 32-bit list.
    fn read_selection(
        connection: &RustConnection,
        screen_number: usize,
        target_name: &str,
    ) -> Option<Vec<u8>> {
        let screen = connection.setup().roots.get(screen_number)?;
        let window = connection.generate_id().ok()?;
        connection
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                screen.root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_ONLY,
                0,
                &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
            )
            .ok()?;
        let value = (|| {
            let clipboard = atom(connection, "CLIPBOARD")?;
            let target = atom(connection, target_name)?;
            let property = atom(connection, "HEEM_CLIPBOARD_READ")?;
            connection
                .convert_selection(window, clipboard, target, property, CURRENT_TIME)
                .ok()?;
            connection.flush().ok()?;
            let deadline = Instant::now() + ANSWER_WITHIN;
            loop {
                match connection.poll_for_event().ok()? {
                    Some(Event::SelectionNotify(event)) => {
                        // The owner has no such target.
                        if event.property == u32::from(AtomEnum::NONE) {
                            return None;
                        }
                        let reply = connection
                            .get_property(true, window, property, AtomEnum::ANY, 0, 1024)
                            .ok()?
                            .reply()
                            .ok()?;
                        return Some(reply.value);
                    }
                    Some(_) => {}
                    None => {
                        if Instant::now() > deadline {
                            return None;
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            }
        })();
        let _ = connection.destroy_window(window);
        let _ = connection.flush();
        value
    }

    /// The window that owns the CLIPBOARD selection. `None` without an owner.
    pub fn selection_owner() -> Option<u32> {
        let (connection, _) = RustConnection::connect(None).ok()?;
        let clipboard = atom(&connection, "CLIPBOARD")?;
        let owner = connection
            .get_selection_owner(clipboard)
            .ok()?
            .reply()
            .ok()?
            .owner;
        (owner != 0).then_some(owner)
    }

    pub fn read_target(target_name: &str) -> Option<Vec<u8>> {
        let (connection, screen_number) = RustConnection::connect(None).ok()?;
        read_selection(&connection, screen_number, target_name)
    }

    pub fn offered_mime_types() -> Vec<String> {
        let Ok((connection, screen_number)) = RustConnection::connect(None) else {
            return Vec::new();
        };
        let Some(targets) = read_selection(&connection, screen_number, "TARGETS") else {
            return Vec::new();
        };
        targets
            .as_chunks::<4>()
            .0
            .iter()
            .filter_map(|chunk| {
                let reply = connection
                    .get_atom_name(u32::from_ne_bytes(*chunk))
                    .ok()?
                    .reply()
                    .ok()?;
                String::from_utf8(reply.name).ok()
            })
            .collect()
    }

    pub fn active_application_name() -> Option<String> {
        let (connection, screen_number) = RustConnection::connect(None).ok()?;
        let root = connection.setup().roots.get(screen_number)?.root;
        let active = atom(&connection, "_NET_ACTIVE_WINDOW")?;
        let reply = connection
            .get_property(false, root, active, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let window = reply.value32()?.next().filter(|window| *window != 0)?;
        let class = connection
            .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
            .ok()?
            .reply()
            .ok()?;
        // "instance\0Class\0": the class is what a person knows the app by.
        let mut parts = class
            .value
            .split(|byte| *byte == 0)
            .filter(|part| !part.is_empty());
        let instance = parts.next();
        let name = parts.next().or(instance)?;
        Some(String::from_utf8_lossy(name).into_owned())
    }
}
