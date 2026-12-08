//! The figure framework: loads, poses and moves the character.

pub mod clip;
pub mod drive;
pub mod drivers;
pub mod error;
pub mod glb;
pub mod manifest;
pub mod math;
pub mod model;
pub mod package;
pub mod runtime;
#[cfg(feature = "wasm")]
pub mod wasm;

pub use clip::HumanoidClip;
pub use error::FigureError;
pub use manifest::Manifest;
pub use package::{FigurePackage, pack_folder};
pub use runtime::FigureRuntime;
