//! Wallpapers: the rules a device follows to show its gallery, with no input or output.

pub mod book;
pub mod rotation;

pub use book::WallpaperBook;
pub use rotation::{WallpaperRotation, pictures_to_drop};
