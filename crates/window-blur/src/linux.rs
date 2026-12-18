//! The Linux side: Wayland protocols and the KDE X11 property.

use std::collections::HashSet;
use std::ffi::c_void;
use std::fmt;
use std::sync::Mutex;

use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_region::WlRegion;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::{
    self, Capability, ExtBackgroundEffectManagerV1,
};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols_plasma::blur::client::org_kde_kwin_blur::OrgKdeKwinBlur;
use wayland_protocols_plasma::blur::client::org_kde_kwin_blur_manager::OrgKdeKwinBlurManager;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
use x11rb::wrapper::ConnectionExt as _;

use crate::{BlurMethod, WaylandOffer, choose_wayland_method};

/// Why asking for the blur failed.
#[derive(Debug)]
pub struct BlurError(String);

impl fmt::Display for BlurError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "window blur: {}", self.0)
    }
}

impl std::error::Error for BlurError {}

fn failed(what: &str, error: impl fmt::Display) -> BlurError {
    BlurError(format!("{what}: {error}"))
}

/// The surfaces that have a live blur handle, by address. A second effect
/// object on one surface is a protocol error that kills the whole client
/// (`background_effect_exists`), so a second request is refused.
#[derive(Debug, Default)]
struct LiveSurfaces(HashSet<usize>);

impl LiveSurfaces {
    /// Claim a surface; false when it is already claimed.
    fn claim(&mut self, surface: usize) -> bool {
        self.0.insert(surface)
    }

    fn release(&mut self, surface: usize) {
        self.0.remove(&surface);
    }
}

static LIVE_SURFACES: Mutex<Option<LiveSurfaces>> = Mutex::new(None);

fn with_live_surfaces<T>(action: impl FnOnce(&mut LiveSurfaces) -> T) -> T {
    let mut guard = LIVE_SURFACES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    action(guard.get_or_insert_with(LiveSurfaces::default))
}

/// The protocol objects that keep the blur on. Dropping the handle sends the
/// protocol destructors and flushes, which ends the blur. The handle holds the
/// foreign `wl_display`'s connection, so it must be dropped before that
/// display goes away (see [`blur_wayland_surface`]).
pub struct BlurHandle {
    method: BlurMethod,
    surface_address: usize,
    connection: Connection,
    surface: WlSurface,
    ext_manager: Option<ExtBackgroundEffectManagerV1>,
    effect: Option<ExtBackgroundEffectSurfaceV1>,
    kde_manager: Option<OrgKdeKwinBlurManager>,
    kde_blur: Option<OrgKdeKwinBlur>,
}

impl BlurHandle {
    /// The method that was used.
    #[must_use]
    pub fn method(&self) -> BlurMethod {
        self.method
    }
}

impl Drop for BlurHandle {
    fn drop(&mut self) {
        let mut changed = false;
        if let Some(effect) = self.effect.take() {
            effect.destroy();
            changed = true;
        }
        if let Some(manager) = self.ext_manager.take() {
            manager.destroy();
        }
        if let Some(blur) = self.kde_blur.take() {
            if let Some(manager) = &self.kde_manager {
                manager.unset(&self.surface);
            }
            blur.release();
            changed = true;
        }
        if changed {
            // The removal takes effect with the surface's next commit.
            self.surface.commit();
        }
        // Nothing more can be done about a failed flush while dropping.
        let _ = self.connection.flush();
        with_live_surfaces(|live| live.release(self.surface_address));
    }
}

/// Collects what the compositor says about the blur.
#[derive(Default)]
struct State {
    ext_can_blur: bool,
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtBackgroundEffectManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities { flags } = event {
            state.ext_can_blur = match flags {
                WEnum::Value(flags) => flags.contains(Capability::Blur),
                WEnum::Unknown(raw) => raw & 1 != 0,
            };
        }
    }
}

/// Objects that have no events of interest.
macro_rules! silent {
    ($($interface:ty),+) => {$(
        impl Dispatch<$interface, ()> for State {
            fn event(
                _: &mut Self,
                _: &$interface,
                _: <$interface as Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )+};
}
silent!(
    WlCompositor,
    WlRegion,
    ExtBackgroundEffectSurfaceV1,
    OrgKdeKwinBlurManager,
    OrgKdeKwinBlur
);

/// Blur the desktop behind a Wayland surface that someone else (GTK) owns.
/// Keep the returned handle as long as the window lives; dropping it ends the
/// blur. A compositor with no blur gives a handle whose method is
/// [`BlurMethod::Unsupported`]. A second request for a surface that still has
/// a live handle is an error: the first handle keeps the blur.
///
/// # Safety
/// `display` must be a live `wl_display*` and `surface` a live `wl_surface*`
/// of that display. Both stay owned by the caller. The display must outlive
/// the returned handle and every clone of its connection: the handle sends
/// requests on drop and destroys its proxies on that display. Requests are
/// sent from the calling thread on a queue of our own; the owner's event
/// queue is not read.
pub unsafe fn blur_wayland_surface(
    display: *mut c_void,
    surface: *mut c_void,
) -> Result<BlurHandle, BlurError> {
    let surface_address = surface as usize;
    if !with_live_surfaces(|live| live.claim(surface_address)) {
        return Err(BlurError("this surface already has a blur".to_owned()));
    }
    // SAFETY: the caller's promises are those of `build_handle`.
    let result = unsafe { build_handle(display, surface, surface_address) };
    if result.is_err() {
        with_live_surfaces(|live| live.release(surface_address));
    }
    result
}

/// # Safety
/// As [`blur_wayland_surface`]. The surface address is already claimed; the
/// returned handle releases it on drop.
unsafe fn build_handle(
    display: *mut c_void,
    surface: *mut c_void,
    surface_address: usize,
) -> Result<BlurHandle, BlurError> {
    // SAFETY: the caller promises the display is live.
    let backend = unsafe { Backend::from_foreign_display(display.cast()) };
    let connection = Connection::from_backend(backend);
    let (globals, mut queue) =
        registry_queue_init::<State>(&connection).map_err(|e| failed("registry", e))?;
    let handle = queue.handle();
    let mut state = State::default();

    let ext_manager = globals
        .bind::<ExtBackgroundEffectManagerV1, _, _>(&handle, 1..=1, ())
        .ok();
    let kde_manager = globals
        .bind::<OrgKdeKwinBlurManager, _, _>(&handle, 1..=1, ())
        .ok();
    // The manager's capabilities arrive as its first event.
    queue
        .roundtrip(&mut state)
        .map_err(|e| failed("roundtrip", e))?;

    let method = choose_wayland_method(WaylandOffer {
        has_ext_background_effect: ext_manager.is_some(),
        ext_background_effect_can_blur: state.ext_can_blur,
        has_kde_blur: kde_manager.is_some(),
    });

    // SAFETY: the caller promises the surface is live and of this display.
    let surface_id = unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.cast()) }
        .map_err(|e| failed("surface", e))?;
    let surface = WlSurface::from_id(&connection, surface_id).map_err(|e| failed("surface", e))?;

    let mut effect = None;
    let mut kde_blur = None;
    match (method, &ext_manager, &kde_manager) {
        (BlurMethod::ExtBackgroundEffect, Some(manager), _) => {
            let compositor = globals
                .bind::<WlCompositor, _, _>(&handle, 1..=6, ())
                .map_err(|e| failed("compositor", e))?;
            let region = compositor.create_region(&handle, ());
            region.add(0, 0, i32::MAX, i32::MAX);
            let surface_effect = manager.get_background_effect(&surface, &handle, ());
            surface_effect.set_blur_region(Some(&region));
            region.destroy();
            surface.commit();
            effect = Some(surface_effect);
        }
        (BlurMethod::KdeWaylandBlur, _, Some(manager)) => {
            let blur = manager.create(&surface, &handle, ());
            // No region: the whole surface.
            blur.set_region(None);
            blur.commit();
            surface.commit();
            kde_blur = Some(blur);
        }
        _ => {}
    }
    connection.flush().map_err(|e| failed("flush", e))?;
    Ok(BlurHandle {
        method,
        surface_address,
        connection,
        surface,
        ext_manager,
        effect,
        kde_manager,
        kde_blur,
    })
}

/// Whether the desktop name list (`XDG_CURRENT_DESKTOP`) names KDE.
fn names_kde(current_desktop: &str) -> bool {
    current_desktop
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("KDE"))
}

/// Blur the desktop behind an X11 window by setting KDE's window property.
/// Only KDE reads it, so under any other desktop this does nothing and gives
/// [`BlurMethod::Unsupported`].
pub fn blur_x11_window(window_id: u32) -> Result<BlurMethod, BlurError> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if !names_kde(&desktop) {
        return Ok(BlurMethod::Unsupported);
    }
    let (connection, _screen) = x11rb::connect(None).map_err(|e| failed("x11 connect", e))?;
    let property = connection
        .intern_atom(false, b"_KDE_NET_WM_BLUR_BEHIND_REGION")
        .map_err(|e| failed("x11 atom", e))?
        .reply()
        .map_err(|e| failed("x11 atom", e))?
        .atom;
    // An empty region means the whole window.
    connection
        .change_property32(
            PropMode::REPLACE,
            window_id,
            property,
            AtomEnum::CARDINAL,
            &[],
        )
        .map_err(|e| failed("x11 property", e))?;
    connection.flush().map_err(|e| failed("x11 flush", e))?;
    Ok(BlurMethod::KdeX11Property)
}

#[cfg(test)]
mod tests {
    use super::{LiveSurfaces, names_kde};

    #[test]
    fn a_surface_can_be_claimed_once_until_released() {
        let mut live = LiveSurfaces::default();
        assert!(live.claim(7));
        assert!(!live.claim(7));
        assert!(live.claim(8));
        live.release(7);
        assert!(live.claim(7));
    }

    #[test]
    fn kde_is_found_in_a_desktop_list() {
        assert!(names_kde("KDE"));
        assert!(names_kde("ubuntu:KDE"));
        assert!(!names_kde("GNOME"));
        assert!(!names_kde(""));
    }
}
