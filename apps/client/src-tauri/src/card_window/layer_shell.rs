//! The window of the cards as a layer surface, on the Wayland desktops that
//! have the layer shell: KDE, Hyprland, Sway, niri and COSMIC. GNOME has none.
//!
//! It goes through the system's `libgtk-layer-shell` (MIT and LGPL-3.0),
//! loaded while the app runs: the app also starts where it is not installed,
//! and on X11, which does not need it.
//!
//! Everything here runs on the app's main thread.

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_int};
use std::sync::OnceLock;

use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use libloading::Library;
use tauri::WebviewWindow;

const LIBRARY: &str = "libgtk-layer-shell.so.0";
const NAMESPACE: &CStr = c"heem-notifications";
/// `GTK_LAYER_SHELL_LAYER_OVERLAY`: above a full-screen window.
const LAYER_OVERLAY: c_int = 3;
/// `GTK_LAYER_SHELL_EDGE_RIGHT` and `GTK_LAYER_SHELL_EDGE_TOP`.
const EDGE_RIGHT: c_int = 1;
const EDGE_TOP: c_int = 2;

type GtkWindow = *mut gtk::ffi::GtkWindow;

/// The functions of the library that the window needs. The keyboard mode is
/// left as it starts: the surface never gets the keyboard.
struct LayerShell {
    init_for_window: unsafe extern "C" fn(GtkWindow),
    set_namespace: unsafe extern "C" fn(GtkWindow, *const c_char),
    set_layer: unsafe extern "C" fn(GtkWindow, c_int),
    set_anchor: unsafe extern "C" fn(GtkWindow, c_int, c_int),
}

thread_local! {
    /// The layer surface with the page of the cards, once [`take_over`] made it.
    static SURFACE: RefCell<Option<gtk::ApplicationWindow>> = const { RefCell::new(None) };
}

/// The library, when it is installed and this desktop has the layer shell.
fn layer_shell() -> Option<&'static LayerShell> {
    static LOADED: OnceLock<Option<LayerShell>> = OnceLock::new();
    LOADED.get_or_init(load).as_ref()
}

fn load() -> Option<LayerShell> {
    // SAFETY: the names and signatures are those of gtk-layer-shell.h, whose
    // interface is stable for this library version (.so.0). The library is
    // never unloaded, so the functions stay valid.
    unsafe {
        let library = match Library::new(LIBRARY) {
            Ok(library) => Box::leak(Box::new(library)),
            Err(error) => {
                eprintln!("heem: no {LIBRARY}: {error}");
                return None;
            }
        };
        let is_supported = library
            .get::<unsafe extern "C" fn() -> c_int>(b"gtk_layer_is_supported\0")
            .ok()?;
        if is_supported() == 0 {
            return None;
        }
        Some(LayerShell {
            init_for_window: *library.get(b"gtk_layer_init_for_window\0").ok()?,
            set_namespace: *library.get(b"gtk_layer_set_namespace\0").ok()?,
            set_layer: *library.get(b"gtk_layer_set_layer\0").ok()?,
            set_anchor: *library.get(b"gtk_layer_set_anchor\0").ok()?,
        })
    }
}

/// Whether the window of the cards can be a layer surface here.
pub fn available() -> bool {
    layer_shell().is_some()
}

/// Move the page of `window` to a layer surface at the top right. Tauri's own
/// window exists already as an ordinary one, which cannot become a layer
/// surface, so it stays hidden and empty.
pub fn take_over(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(shell) = layer_shell() else {
        return Ok(());
    };
    let own = window.gtk_window()?;
    let page = window.default_vbox()?;
    let surface = gtk::ApplicationWindow::builder()
        .decorated(false)
        .resizable(false)
        .accept_focus(false)
        .app_paintable(true)
        .build();
    surface.set_application(own.application().as_ref());
    // The page is transparent beside the cards.
    if let Some(visual) = GtkWindowExt::screen(&surface).and_then(|screen| screen.rgba_visual()) {
        surface.set_visual(Some(&visual));
    }
    own.remove(&page);
    surface.add(&page);
    let pointer: GtkWindow = surface.upcast_ref::<gtk::Window>().to_glib_none().0;
    // SAFETY: the pointer is a live window that is not realized yet, and this
    // is the main thread, as the library asks.
    unsafe {
        (shell.init_for_window)(pointer);
        (shell.set_namespace)(pointer, NAMESPACE.as_ptr());
        (shell.set_layer)(pointer, LAYER_OVERLAY);
        (shell.set_anchor)(pointer, EDGE_TOP, 1);
        (shell.set_anchor)(pointer, EDGE_RIGHT, 1);
    }
    SURFACE.set(Some(surface));
    Ok(())
}

/// Show the layer surface at this size. The desktop picks the screen, usually
/// the one with the focus. False when there is no layer surface.
pub fn show(width: f64, height: f64) -> bool {
    SURFACE.with_borrow(|surface| {
        let Some(surface) = surface else {
            return false;
        };
        let height = on_the_smallest_screen(surface, height);
        surface.set_size_request(width as i32, height as i32);
        surface.resize(width as i32, height as i32);
        super::take_clicks_on_cards_only(surface, width, height);
        surface.show_all();
        true
    })
}

/// The height, but not above that of the smallest screen, so the list can
/// scroll. On Wayland an app does not know the screen its window comes on.
pub fn on_the_smallest_screen(window: &impl IsA<gtk::Widget>, height: f64) -> f64 {
    let display = WidgetExt::display(window);
    (0..display.n_monitors())
        .filter_map(|index| display.monitor(index))
        .map(|monitor| f64::from(monitor.workarea().height()))
        .filter(|screen| *screen > 0.0)
        .fold(height, f64::min)
}

/// Hide the layer surface. False when there is none.
pub fn hide() -> bool {
    SURFACE.with_borrow(|surface| {
        let Some(surface) = surface else {
            return false;
        };
        surface.hide();
        true
    })
}
