//! `figure.toml`: only the fields the runtime uses. Unknown fields are ignored.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::error::FigureError;

/// The newest manifest format this build reads.
pub const KNOWN_FORMAT: u32 = 1;

/// The settings of one clip.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ClipSettings {
    /// Whether the clip repeats. A clip that does not loop holds its last frame.
    #[serde(default)]
    pub loops: bool,
}

/// The manifest of a figure package.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Manifest {
    /// The manifest format.
    pub format: u32,
    /// The figure's id.
    pub id: String,
    /// The figure's version.
    pub version: String,
    /// The figure's display name.
    pub name: String,
    /// The path of the model, relative to the zip root.
    pub model: String,
    /// State name to clip path, relative to the zip root.
    #[serde(default)]
    pub states: BTreeMap<String, String>,
    /// Clip name (the file name without its extension) to its settings.
    #[serde(default)]
    pub clips: BTreeMap<String, ClipSettings>,
}

impl Manifest {
    /// Reads a manifest. A format newer than [`KNOWN_FORMAT`] is refused.
    pub fn parse(text: &str) -> Result<Self, FigureError> {
        #[derive(Deserialize)]
        struct FormatOnly {
            format: u32,
        }
        // The format is checked first: a newer manifest may not fit the fields below.
        let format_only: FormatOnly =
            toml::from_str(text).map_err(|error| FigureError::Manifest(error.to_string()))?;
        if format_only.format > KNOWN_FORMAT {
            return Err(FigureError::NewerFormat {
                found: format_only.format,
                known: KNOWN_FORMAT,
            });
        }
        toml::from_str(text).map_err(|error| FigureError::Manifest(error.to_string()))
    }

    /// Whether the clip at `clip_path` loops. The clip's name is its file stem.
    pub fn clip_loops(&self, clip_path: &str) -> bool {
        let file_name = clip_path.rsplit('/').next().unwrap_or(clip_path);
        let stem = file_name.split('.').next().unwrap_or(file_name);
        // The manifest names a clip `idle` for `clips/idle.vrma`; `listen` for `listen.vrma`.
        self.clips.get(stem).is_some_and(|settings| settings.loops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AXOLOTL: &str = include_str!("../../../figures/axolotl/figure.toml");

    #[test]
    fn the_axolotl_manifest_reads() {
        let manifest = Manifest::parse(AXOLOTL).unwrap();
        assert_eq!(manifest.id, "axolotl");
        assert_eq!(manifest.model, "axolotl.vrm");
        assert_eq!(manifest.states["idle"], "clips/idle.vrma");
        assert!(manifest.clips["idle"].loops);
        assert!(!manifest.clips["listen"].loops);
        assert!(manifest.clip_loops("clips/think.vrma"));
    }

    #[test]
    fn bad_toml_gives_a_clear_error() {
        let error = Manifest::parse("format = [").unwrap_err();
        assert!(error.to_string().starts_with("figure.toml is not valid"));
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let text = "format = 1\nid = \"a\"\nversion = \"1\"\nname = \"A\"\nmodel = \"a.vrm\"\nfuture = 3\n[extra]\nx = 1\n";
        assert_eq!(Manifest::parse(text).unwrap().id, "a");
    }

    #[test]
    fn a_newer_format_is_refused() {
        let error = Manifest::parse("format = 2\nunknown = true\n").unwrap_err();
        assert_eq!(error, FigureError::NewerFormat { found: 2, known: 1 });
    }
}
