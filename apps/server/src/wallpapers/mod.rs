//! The wallpapers: galleries of pictures that household devices show in turn.
//!
//! The admin panel manages galleries by message; pictures go up and come down over HTTP,
//! and the server keeps each one as it was uploaded. Every change is also an event in the
//! household log, so a household device follows the galleries like any other record.

mod event_log;
mod routes;
mod service;
mod store;

#[cfg(test)]
mod tests;

pub use event_log::WallpapersEventLog;
pub use routes::{WALLPAPER_UPLOAD_LIMIT_BYTES, get_picture, post_picture};
pub use service::{AddError, WallpaperService, may_assign};
