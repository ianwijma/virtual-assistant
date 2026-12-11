//! Figure files: which figure package each assistant of a device shows, and where
//! the device fetches it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::AssistantId;

/// A figure package: which figure, which version, and the hash that names its zip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FigurePackageRef {
    /// The figure, for example `axolotl`.
    pub figure_id: String,
    /// The version of the figure.
    pub figure_version: String,
    /// The SHA-256 of the package's zip, as lower-case hex.
    pub package_hash: String,
    /// The choice made for each option: option name to choice name.
    pub choices: BTreeMap<String, String>,
}

/// The figure of one assistant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AssistantFigure {
    /// The assistant.
    pub assistant_id: AssistantId,
    /// Its figure. `None` means the assistant shows the sound wave.
    pub figure: Option<FigurePackageRef>,
}

/// Server to device: the figure of each assistant this device shows. Sent when
/// the device connects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AssistantFigures {
    /// One entry per assistant on the device.
    pub assistants: Vec<AssistantFigure>,
}

impl Message for AssistantFigures {
    const TYPE: &'static str = "figure_files.assistant_figures";
}

/// The largest figure package: 50 MB. The server does not serve a bigger one and a
/// device refuses one.
pub const FIGURE_PACKAGE_MAX_BYTES: usize = 50 * 1024 * 1024;

/// The path on the server where a package's zip is fetched (`GET`, with
/// `Authorization: Bearer <device credential>`).
pub fn figure_package_path(package_hash: &str) -> String {
    format!("/figures/{package_hash}.zip")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_names_the_hash() {
        assert_eq!(figure_package_path("ab12"), "/figures/ab12.zip");
    }
}
