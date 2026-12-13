//! The wallpapers: galleries of pictures that household devices show in turn.
//!
//! The admin panel manages galleries by message; pictures go up and come down over HTTP,
//! and the server keeps one scaled copy of each. Every change is also an event in the
//! household log, so a household device follows the galleries like any other record.

mod event_log;
mod routes;
mod scale;
mod service;
mod store;

#[cfg(test)]
mod tests;

pub use event_log::WallpapersEventLog;
pub use routes::{WALLPAPER_UPLOAD_LIMIT_BYTES, get_picture, post_picture};
pub use scale::{ScaleError, ScaledPicture, WALLPAPER_MAX_SIDE_PX, scale_picture};
pub use service::{AddError, WallpaperService};
