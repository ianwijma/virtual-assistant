//! Blur of the real desktop behind a Tauri window, through `heem-window-blur`.
//! Tauri's window gives its Wayland surface or X11 id through its raw window
//! handle, so no GTK crate is needed here.

use heem_window_blur::{BlurHandle, BlurMethod, blur_wayland_surface, blur_x11_window};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use tauri::WebviewWindow;

/// What keeps the blur on: hold it as long as the window lives.
pub enum WindowBlur {
    Wayland(Box<BlurHandle>),
    X11,
    None,
}

impl WindowBlur {
    /// The method that was used.
    pub fn method(&self) -> BlurMethod {
        match self {
            Self::Wayland(handle) => handle.method(),
            Self::X11 => BlurMethod::KdeX11Property,
            Self::None => BlurMethod::Unsupported,
        }
    }
}

/// Ask the desktop to blur what is behind the window. Call it after the
/// window is shown (its surface exists then). Where the desktop cannot blur,
/// the result's method is [`BlurMethod::Unsupported`] and the page keeps its
/// own backdrop.
pub fn blur_behind(window: &WebviewWindow) -> Result<WindowBlur, String> {
    let display = window.display_handle().map_err(|e| e.to_string())?.as_raw();
    let handle = window.window_handle().map_err(|e| e.to_string())?.as_raw();
    match (display, handle) {
        (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(surface)) => {
            // SAFETY: both pointers belong to the live window. The display is
            // GDK's default display, which GTK never closes before the process
            // exits, so it outlives the returned handle. The handle is kept
            // only in `WindowBlur`, which the caller holds for the window's
            // life and drops no later than process exit.
            unsafe { blur_wayland_surface(display.display.as_ptr(), surface.surface.as_ptr()) }
                .map(|handle| WindowBlur::Wayland(Box::new(handle)))
                .map_err(|e| e.to_string())
        }
        (_, RawWindowHandle::Xlib(window)) => blur_x11_window(window.window as u32)
            .map(|method| match method {
                BlurMethod::KdeX11Property => WindowBlur::X11,
                _ => WindowBlur::None,
            })
            .map_err(|e| e.to_string()),
        (_, RawWindowHandle::Xcb(window)) => blur_x11_window(window.window.get())
            .map(|method| match method {
                BlurMethod::KdeX11Property => WindowBlur::X11,
                _ => WindowBlur::None,
            })
            .map_err(|e| e.to_string()),
        _ => Ok(WindowBlur::None),
    }
}
