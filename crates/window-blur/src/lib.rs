//! Blur of the real desktop behind a window, asked of the desktop itself.
//!
//! Tauri offers no such blur on Linux. This follows the approach of the Tauri
//! app Waypoint (see `docs/design/technical/clients/desktop.md`, "Glass over
//! the desktop"): on Wayland ask through `ext-background-effect-v1`, else
//! through KDE's blur protocol; on X11 under KDE set the KDE window property.
//! No GTK or WebKit is needed: the caller hands in raw pointers or an id.
//! libwayland is loaded at run time, so the crate builds without it.
//! The crate is empty off Linux.

/// How the desktop was asked to blur, or that it could not be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlurMethod {
    /// Wayland, `ext-background-effect-v1`.
    ExtBackgroundEffect,
    /// Wayland, KDE's `org_kde_kwin_blur_manager`.
    KdeWaylandBlur,
    /// X11 under KDE, the `_KDE_NET_WM_BLUR_BEHIND_REGION` property.
    KdeX11Property,
    /// The desktop offers no blur: the caller draws its own backdrop.
    Unsupported,
}

/// What a Wayland compositor advertises, as far as blur is concerned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaylandOffer {
    /// `ext_background_effect_manager_v1` is a global.
    pub has_ext_background_effect: bool,
    /// The manager's capabilities include `blur`.
    pub ext_background_effect_can_blur: bool,
    /// `org_kde_kwin_blur_manager` is a global.
    pub has_kde_blur: bool,
}

/// The method to use for what a compositor offers: the standard protocol
/// first, but only when it says it can blur.
#[must_use]
pub fn choose_wayland_method(offer: WaylandOffer) -> BlurMethod {
    if offer.has_ext_background_effect && offer.ext_background_effect_can_blur {
        BlurMethod::ExtBackgroundEffect
    } else if offer.has_kde_blur {
        BlurMethod::KdeWaylandBlur
    } else {
        BlurMethod::Unsupported
    }
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{BlurError, BlurHandle, blur_wayland_surface, blur_x11_window};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_protocol_wins_when_it_can_blur() {
        let offer = WaylandOffer {
            has_ext_background_effect: true,
            ext_background_effect_can_blur: true,
            has_kde_blur: true,
        };
        assert_eq!(
            choose_wayland_method(offer),
            BlurMethod::ExtBackgroundEffect
        );
    }

    #[test]
    fn kde_blur_is_used_when_the_standard_protocol_cannot_blur() {
        let offer = WaylandOffer {
            has_ext_background_effect: true,
            ext_background_effect_can_blur: false,
            has_kde_blur: true,
        };
        assert_eq!(choose_wayland_method(offer), BlurMethod::KdeWaylandBlur);
    }

    #[test]
    fn nothing_offered_means_unsupported() {
        assert_eq!(
            choose_wayland_method(WaylandOffer::default()),
            BlurMethod::Unsupported
        );
    }
}
