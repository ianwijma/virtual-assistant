//! `figure.toml`: only the fields the runtime uses. Unknown fields are ignored.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::error::FigureError;

/// The newest manifest format this build reads.
pub const KNOWN_FORMAT: u32 = 1;

/// The settings of one clip.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ClipSettings {
    /// Whether the clip repeats. A clip that does not loop holds its last frame.
    #[serde(default)]
    pub loops: bool,
    /// The driver values the clip's part tracks amount to, by driver name.
    #[serde(default)]
    pub parts: BTreeMap<String, f64>,
}

/// What kind of motion a driver computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DriverKind {
    /// Turns each bone between two angles, set by a value from 0 to 1.
    Between,
    /// Swings each bone back and forth, scaled by the value.
    Beat,
}

/// The axis a driver turns about, in the node's own local axes.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum DriverAxis {
    /// `"x"`, `"y"` or `"z"`: one of the node's own axes.
    Letter(String),
    /// A vector `[x, y, z]` in the node's own axes.
    Vector([f64; 3]),
    /// A vector for each bone, by the bone's name.
    ByBone(BTreeMap<String, [f64; 3]>),
}

/// An angle for each bone of a driver, or one for all.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum PerBone {
    /// The same for every bone.
    All(f64),
    /// One for each bone, by the bone's place in the driver's `bones`, counting a left and
    /// right twin (`wing-fore.L.1` and `wing-fore.R.1`) once: the twins share one entry.
    Each(Vec<f64>),
}

impl Default for PerBone {
    fn default() -> Self {
        Self::All(0.0)
    }
}

/// Bones that trail a beat, such as a wing's tip.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DriverFollow {
    /// The bones that trail the beat.
    pub bones: Vec<String>,
    /// The axis they turn about.
    pub axis: DriverAxis,
    /// Degrees each way.
    pub amplitude: f64,
    /// How far behind the beat they are, as a fraction of a beat.
    #[serde(default)]
    pub lag: f64,
}

/// Further bones and axes that a between driver's value also moves.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DriverAlso {
    /// The bones it moves.
    pub bones: Vec<String>,
    /// The axis they turn about.
    pub axis: DriverAxis,
    /// The angle at value 0.
    #[serde(default)]
    pub from: f64,
    /// The angle at value 0.5, when given.
    pub middle: Option<f64>,
    /// The angle at value 1.
    #[serde(default)]
    pub to: f64,
}

/// A computed motion of extra bones, set by a value.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Driver {
    /// The driver's name, as clips and tags set it.
    pub name: String,
    /// What kind of motion it is.
    pub kind: DriverKind,
    /// The bones it moves (the glTF node names, both sides).
    pub bones: Vec<String>,
    /// The axis the bones turn about, for the `.L` side.
    pub axis: DriverAxis,
    /// Between: the angle at value 0.
    #[serde(default)]
    pub from: f64,
    /// Between: the angle at value 0.5, when given.
    pub middle: Option<f64>,
    /// Between: the angle at value 1.
    #[serde(default)]
    pub to: f64,
    /// Between: the value the figure rests at.
    #[serde(default)]
    pub rest: f64,
    /// Between: further bones the same value moves.
    #[serde(default)]
    pub also: Vec<DriverAlso>,
    /// Beat: degrees each way.
    #[serde(default)]
    pub amplitude: PerBone,
    /// Beat: the angle the beat swings about.
    #[serde(default)]
    pub centre: f64,
    /// Beat: beats a second.
    #[serde(default)]
    pub rate: f64,
    /// Beat: the phase in radians between one bone and the next.
    #[serde(default)]
    pub lag: f64,
    /// Beat: bones that trail the beat.
    pub follow: Option<DriverFollow>,
}

/// One choice of an option.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct OptionChoice {
    /// The choice's name, which stays stable across versions.
    pub name: String,
    /// The optional meshes this choice shows.
    #[serde(default)]
    pub show: Vec<String>,
    /// Material name to the path of its texture, relative to the zip root.
    #[serde(default)]
    pub textures: BTreeMap<String, String>,
    /// Expressions held at a fixed weight while this choice is chosen.
    #[serde(default)]
    pub expressions: BTreeMap<String, f64>,
    /// The path of the still picture of this choice, relative to the zip root.
    pub preview: Option<String>,
}

/// An option a person can choose.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct FigureOption {
    /// The option's name.
    pub name: String,
    /// Its choices. The first is the default.
    #[serde(default, rename = "choice")]
    pub choices: Vec<OptionChoice>,
}

/// The manifest of a figure package.
#[derive(Clone, Debug, PartialEq, Deserialize)]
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
    /// The drivers that move the extra bones.
    #[serde(default, rename = "driver")]
    pub drivers: Vec<Driver>,
    /// Meshes hidden unless a chosen choice shows them.
    #[serde(default)]
    pub optional: Vec<String>,
    /// The options a person can choose.
    #[serde(default, rename = "option")]
    pub options: Vec<FigureOption>,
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
        let manifest: Self =
            toml::from_str(text).map_err(|error| FigureError::Manifest(error.to_string()))?;
        manifest.check_finite()?;
        Ok(manifest)
    }

    /// TOML allows `nan` and `inf`; a pose built from them would silently collapse bones.
    fn check_finite(&self) -> Result<(), FigureError> {
        fn axis_numbers(axis: &DriverAxis) -> Vec<f64> {
            match axis {
                DriverAxis::Letter(_) => Vec::new(),
                DriverAxis::Vector(vector) => vector.to_vec(),
                DriverAxis::ByBone(vectors) => vectors.values().flatten().copied().collect(),
            }
        }
        let bad = |what: String| {
            FigureError::Manifest(format!(
                "{what} is not a finite number (nan and inf are refused)"
            ))
        };
        for (clip, settings) in &self.clips {
            if settings.parts.values().any(|value| !value.is_finite()) {
                return Err(bad(format!("a part value of clip {clip}")));
            }
        }
        for option in &self.options {
            for choice in &option.choices {
                if choice.expressions.values().any(|value| !value.is_finite()) {
                    return Err(bad(format!(
                        "an expression weight of choice {}",
                        choice.name
                    )));
                }
            }
        }
        for driver in &self.drivers {
            let mut numbers = vec![driver.from, driver.to, driver.rest, driver.centre];
            numbers.extend([driver.rate, driver.lag]);
            numbers.extend(driver.middle);
            numbers.extend(axis_numbers(&driver.axis));
            match &driver.amplitude {
                PerBone::All(value) => numbers.push(*value),
                PerBone::Each(values) => numbers.extend(values),
            }
            for also in &driver.also {
                numbers.extend([also.from, also.to]);
                numbers.extend(also.middle);
                numbers.extend(axis_numbers(&also.axis));
            }
            if let Some(follow) = &driver.follow {
                numbers.extend([follow.amplitude, follow.lag]);
                numbers.extend(axis_numbers(&follow.axis));
            }
            if numbers.iter().any(|value| !value.is_finite()) {
                return Err(bad(format!("a number of driver {}", driver.name)));
            }
        }
        Ok(())
    }

    /// The settings of the clip at `clip_path`. The clip's name is its file stem:
    /// `idle` for `clips/idle.vrma`.
    pub fn clip_settings(&self, clip_path: &str) -> Option<&ClipSettings> {
        let file_name = clip_path.rsplit('/').next().unwrap_or(clip_path);
        let stem = file_name.split('.').next().unwrap_or(file_name);
        self.clips.get(stem)
    }

    /// Whether the clip at `clip_path` loops.
    pub fn clip_loops(&self, clip_path: &str) -> bool {
        self.clip_settings(clip_path)
            .is_some_and(|settings| settings.loops)
    }

    /// The choice each option uses: the first. No person's choice is kept yet; an unknown
    /// or missing one falls back to the first choice too.
    pub fn chosen_choices(&self) -> Vec<&OptionChoice> {
        self.options
            .iter()
            .filter_map(|option| option.choices.first())
            .collect()
    }

    /// The path of the still picture for these choices, option name to choice name. An unknown
    /// or missing choice falls back to the option's first, and a choice without a picture to
    /// the picture of the first choice.
    pub fn still_picture_path(&self, choices: &BTreeMap<String, String>) -> Option<&str> {
        self.options.iter().find_map(|option| {
            let chosen = option
                .choices
                .iter()
                .find(|choice| choices.get(&option.name) == Some(&choice.name));
            chosen
                .and_then(|choice| choice.preview.as_deref())
                .or_else(|| option.choices.first()?.preview.as_deref())
        })
    }

    /// The choices that have no still picture, as `option/choice`.
    pub fn choices_without_picture(&self) -> Vec<String> {
        self.options
            .iter()
            .flat_map(|option| {
                option
                    .choices
                    .iter()
                    .filter(|choice| choice.preview.is_none())
                    .map(|choice| format!("{}/{}", option.name, choice.name))
            })
            .collect()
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
    fn every_figure_manifest_reads_with_its_drivers_and_options() {
        let texts = [
            include_str!("../../../figures/axolotl/figure.toml"),
            include_str!("../../../figures/bee/figure.toml"),
            include_str!("../../../figures/butterfly/figure.toml"),
        ];
        for text in texts {
            let manifest = Manifest::parse(text).unwrap();
            assert!(
                !manifest.drivers.is_empty(),
                "{} has no drivers",
                manifest.id
            );
            assert!(
                !manifest.options.is_empty(),
                "{} has no options",
                manifest.id
            );
        }
        let butterfly = Manifest::parse(texts[2]).unwrap();
        assert_eq!(butterfly.clips["fly"].parts["wing-beat"], 1.0);
        let beat = butterfly
            .drivers
            .iter()
            .find(|d| d.name == "wing-beat")
            .unwrap();
        assert_eq!(beat.kind, DriverKind::Beat);
        assert_eq!(beat.follow.as_ref().unwrap().bones.len(), 4);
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

    #[test]
    fn a_driver_number_that_is_not_finite_is_refused() {
        let text = "format = 1\nid = \"a\"\nversion = \"1\"\nname = \"A\"\nmodel = \"a.vrm\"\n\
            [[driver]]\nname = \"d\"\nkind = \"beat\"\nbones = [\"w\"]\naxis = \"x\"\nrate = nan\n";
        assert!(matches!(
            Manifest::parse(text),
            Err(FigureError::Manifest(_))
        ));
    }
}
