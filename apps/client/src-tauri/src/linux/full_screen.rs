//! Whether another application is full screen on X11, such as a game or a film.
//! The launcher key makes way for it (`crate::command_keys`). The window
//! manager says which window is active, and each window says its own state.
//! Without these properties no application counts as full screen.

use std::convert::Infallible;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::randr::{ConnectionExt as _, NotifyMask};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, Window,
};
use x11rb::rust_connection::RustConnection;

type X11Error = Box<dyn std::error::Error>;

x11rb::atom_manager! {
    WindowAtoms: WindowAtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
    }
}

/// A part of the whole screen, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ScreenArea {
    left: i32,
    top: i32,
    width: u32,
    height: u32,
}

/// What the active window says of itself.
#[derive(Clone, Copy, Debug)]
struct ActiveWindow {
    /// A window of this app.
    is_own: bool,
    /// The desktop with its icons, which covers a monitor too.
    is_desktop: bool,
    has_full_screen_state: bool,
    is_maximized: bool,
    area: ScreenArea,
}

impl ActiveWindow {
    /// Whether it is another application's window in full screen: it says so, or
    /// it covers exactly one monitor, as a game without a border does. A
    /// maximized window covers one too where there is no panel.
    fn is_full_screen_application(&self, monitors: &[ScreenArea]) -> bool {
        let covers_a_monitor = !self.is_maximized && monitors.contains(&self.area);
        !self.is_own && !self.is_desktop && (self.has_full_screen_state || covers_a_monitor)
    }
}

/// A connection to the X server that asks about windows.
struct WindowReader {
    connection: RustConnection,
    root: Window,
    atoms: WindowAtoms,
}

impl WindowReader {
    fn connect() -> Result<Self, X11Error> {
        let (connection, screen_number) = RustConnection::connect(None)?;
        let root = connection.setup().roots[screen_number].root;
        let atoms = WindowAtoms::new(&connection)?.reply()?;
        Ok(Self {
            connection,
            root,
            atoms,
        })
    }

    /// The 32-bit values of a property, empty when it is not set.
    fn property_values(
        &self,
        window: Window,
        property: Atom,
        property_type: AtomEnum,
    ) -> Result<Vec<u32>, X11Error> {
        let reply = self
            .connection
            .get_property(false, window, property, property_type, 0, 1024)?
            .reply()?;
        Ok(reply.value32().map(Iterator::collect).unwrap_or_default())
    }

    fn active_window(&self) -> Result<Option<Window>, X11Error> {
        let property = self.atoms._NET_ACTIVE_WINDOW;
        let active = self.property_values(self.root, property, AtomEnum::WINDOW)?;
        Ok(active.first().copied().filter(|window| *window != 0))
    }

    /// The place of a window on the whole screen, without its frame.
    fn area(&self, window: Window) -> Result<ScreenArea, X11Error> {
        let size = self.connection.get_geometry(window)?.reply()?;
        let place = self
            .connection
            .translate_coordinates(window, self.root, 0, 0)?
            .reply()?;
        Ok(ScreenArea {
            left: place.dst_x.into(),
            top: place.dst_y.into(),
            width: size.width.into(),
            height: size.height.into(),
        })
    }

    /// The monitors, or the whole screen where the X server does not tell them.
    fn monitors(&self) -> Result<Vec<ScreenArea>, X11Error> {
        let asked = self.connection.randr_get_monitors(self.root, true).ok();
        let monitors: Vec<ScreenArea> = asked
            .and_then(|request| request.reply().ok())
            .map(|reply| reply.monitors)
            .unwrap_or_default()
            .iter()
            .map(|monitor| ScreenArea {
                left: monitor.x.into(),
                top: monitor.y.into(),
                width: monitor.width.into(),
                height: monitor.height.into(),
            })
            .collect();
        if monitors.is_empty() {
            return Ok(vec![self.area(self.root)?]);
        }
        Ok(monitors)
    }

    fn is_full_screen_application(&self, window: Window) -> Result<bool, X11Error> {
        let atoms = &self.atoms;
        let process = self.property_values(window, atoms._NET_WM_PID, AtomEnum::CARDINAL)?;
        let types = self.property_values(window, atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM)?;
        let states = self.property_values(window, atoms._NET_WM_STATE, AtomEnum::ATOM)?;
        let active = ActiveWindow {
            is_own: process.first() == Some(&std::process::id()),
            is_desktop: types.contains(&atoms._NET_WM_WINDOW_TYPE_DESKTOP),
            has_full_screen_state: states.contains(&atoms._NET_WM_STATE_FULLSCREEN),
            is_maximized: states.contains(&atoms._NET_WM_STATE_MAXIMIZED_HORZ)
                && states.contains(&atoms._NET_WM_STATE_MAXIMIZED_VERT),
            area: self.area(window)?,
        };
        Ok(active.is_full_screen_application(&self.monitors()?))
    }

    /// Hear of changes of `window`, or no longer.
    fn listen(&self, window: Window, events: EventMask) -> Result<(), X11Error> {
        let wanted = ChangeWindowAttributesAux::new().event_mask(events);
        // A window that is gone by now answers with an error event, which
        // nobody looks at.
        self.connection.change_window_attributes(window, &wanted)?;
        Ok(())
    }

    /// Whether this event can change the answer.
    fn matters(&self, event: &Event) -> bool {
        match event {
            Event::PropertyNotify(change) => [
                self.atoms._NET_ACTIVE_WINDOW,
                self.atoms._NET_WM_STATE,
                self.atoms._NET_WM_WINDOW_TYPE,
            ]
            .contains(&change.atom),
            // A window manager may go on naming a closed window as the active one.
            Event::ConfigureNotify(_)
            | Event::DestroyNotify(_)
            | Event::RandrScreenChangeNotify(_) => true,
            _ => false,
        }
    }

    /// Tell `on_change` each time an application becomes full screen or stops
    /// being it. Returns only when the connection is lost.
    fn follow(&self, on_change: &mut impl FnMut(bool)) -> Result<Infallible, X11Error> {
        // The structure of the root changes with the monitors.
        self.listen(
            self.root,
            EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY,
        )?;
        // An X server without RandR has one monitor, the whole screen.
        let _ = self
            .connection
            .randr_select_input(self.root, NotifyMask::SCREEN_CHANGE);
        let mut followed = None;
        let mut was_full_screen = false;
        loop {
            let active = self.active_window()?;
            if let Some(window) = followed
                && active != followed
            {
                self.listen(window, EventMask::NO_EVENT)?;
            }
            // Before its state is read, so that no change is missed. Each time,
            // since a new window can have the number of one that closed.
            if let Some(window) = active {
                self.listen(
                    window,
                    EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY,
                )?;
            }
            followed = active;
            // An error is a window that closed meanwhile. A lost connection
            // ends the wait below.
            let is_full_screen = active
                .is_some_and(|window| self.is_full_screen_application(window).unwrap_or(false));
            if is_full_screen != was_full_screen {
                was_full_screen = is_full_screen;
                on_change(is_full_screen);
            }
            while !self.matters(&self.connection.wait_for_event()?) {}
            // A window that is dragged sends many.
            while self.connection.poll_for_event()?.is_some() {}
        }
    }
}

/// Whether another application is full screen and active now.
pub fn application_is_full_screen() -> bool {
    let look = || {
        let reader = WindowReader::connect()?;
        match reader.active_window()? {
            Some(window) => reader.is_full_screen_application(window),
            None => Ok(false),
        }
    };
    look().unwrap_or(false)
}

/// Call `on_change` on a thread of its own, each time another application
/// becomes full screen and active, or stops being it. With a lost connection
/// none is full screen any more.
pub fn follow_full_screen_applications(mut on_change: impl FnMut(bool) + Send + 'static) {
    std::thread::spawn(move || {
        let Err(error) = WindowReader::connect().and_then(|reader| reader.follow(&mut on_change));
        eprintln!("heem: full-screen applications are not followed: {error}");
        on_change(false);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT_MONITOR: ScreenArea = ScreenArea {
        left: 0,
        top: 0,
        width: 2560,
        height: 1440,
    };
    const RIGHT_MONITOR: ScreenArea = ScreenArea {
        left: 2560,
        top: 360,
        width: 1920,
        height: 1080,
    };

    /// A plain window of another application.
    fn window(area: ScreenArea) -> ActiveWindow {
        ActiveWindow {
            is_own: false,
            is_desktop: false,
            has_full_screen_state: false,
            is_maximized: false,
            area,
        }
    }

    fn counts(window: ActiveWindow) -> bool {
        window.is_full_screen_application(&[LEFT_MONITOR, RIGHT_MONITOR])
    }

    #[test]
    fn a_window_that_says_so_or_covers_exactly_a_monitor_is_full_screen() {
        let small = ScreenArea {
            width: 800,
            height: 600,
            ..LEFT_MONITOR
        };
        assert!(!counts(window(small)));
        assert!(counts(ActiveWindow {
            has_full_screen_state: true,
            ..window(small)
        }));
        assert!(counts(window(LEFT_MONITOR)));
        assert!(counts(window(RIGHT_MONITOR)));
        // The size of one monitor at the place of no monitor, and a part of one.
        assert!(!counts(window(ScreenArea {
            left: 100,
            ..LEFT_MONITOR
        })));
        assert!(!counts(window(ScreenArea {
            top: 32,
            height: 1408,
            ..LEFT_MONITOR
        })));
    }

    #[test]
    fn a_maximized_window_is_full_screen_only_when_it_says_so() {
        let maximized = ActiveWindow {
            is_maximized: true,
            ..window(LEFT_MONITOR)
        };
        assert!(!counts(maximized));
        // A browser that was maximized before its film went full screen.
        assert!(counts(ActiveWindow {
            has_full_screen_state: true,
            ..maximized
        }));
    }

    #[test]
    fn the_desktop_and_the_windows_of_this_app_never_count() {
        let full_screen = ActiveWindow {
            has_full_screen_state: true,
            ..window(LEFT_MONITOR)
        };
        assert!(!counts(ActiveWindow {
            is_desktop: true,
            ..full_screen
        }));
        assert!(!counts(ActiveWindow {
            is_desktop: true,
            ..window(LEFT_MONITOR)
        }));
        assert!(!counts(ActiveWindow {
            is_own: true,
            ..full_screen
        }));
    }
}
