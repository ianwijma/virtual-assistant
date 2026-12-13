//! The wallpapers: galleries of pictures that household devices show in turn.
//!
//! The admin panel manages galleries by message; pictures go up and come down over HTTP,
//! and the server keeps one scaled copy of each. A household device is pushed the gallery
//! it shows.

mod routes;
mod scale;
mod service;
mod store;

#[cfg(test)]
mod tests;

pub use routes::{WALLPAPER_UPLOAD_LIMIT_BYTES, get_picture, post_picture};
pub use scale::{ScaleError, ScaledPicture, WALLPAPER_MAX_SIDE_PX, scale_picture};
pub use service::{AddError, WallpaperService};
