//! The tags a figure has: read from its `figure.toml`, and what to do with a tag it cannot show.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};

use serde::Deserialize;
use zip::ZipArchive;

use super::actions::ComputedKind;
use crate::error::FigureError;
use crate::package::MANIFEST_FILE;

/// Tags a figure falls back to when it lacks the tag or cannot show it.
const FALLBACK_TABLE: [(&str, &str); 2] = [("laugh", "smile"), ("wink", "smile")];
/// Tags that are not for the figure at all: dropped without a log.
const NON_FIGURE_TAGS: [&str; 3] = ["pause", "listen", "end"];
/// How many fallbacks are followed before a tag is given up.
const MAX_FALLBACK_STEPS: usize = 4;

fn default_weight() -> f64 {
    1.0
}

/// One `[[tag]]` of the manifest. Fields the drive does not use are ignored.
#[derive(Clone, Debug, Deserialize)]
pub struct TagDef {
    /// The tag's name, such as `smile`.
    pub name: String,
    /// `expression`, `gesture` or `reaction`. Other kinds are not shown.
    #[serde(default)]
    pub kind: String,
    /// The expression to hold.
    #[serde(default)]
    pub expression: Option<String>,
    /// The weight the expression is held at.
    #[serde(default = "default_weight")]
    pub weight: f64,
    /// How long the expression is held, in seconds.
    #[serde(default)]
    pub hold: Option<f64>,
    /// The clip a gesture plays, as the zip names it.
    #[serde(default)]
    pub clip: Option<String>,
    /// A computed motion, such as `laugh-shake`.
    #[serde(default)]
    pub computed: Option<String>,
    /// The tag to use when this one cannot be shown.
    #[serde(default)]
    pub fallback: Option<String>,
    /// Whether the figure can show the tag at all. Set after the clips are loaded.
    #[serde(skip)]
    pub showable: bool,
}

#[derive(Debug, Default, Deserialize)]
struct ClipSettings {
    #[serde(default)]
    channels: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ManifestTagFile {
    #[serde(default)]
    tag: Vec<TagDef>,
    #[serde(default)]
    clips: BTreeMap<String, ClipSettings>,
}

/// The tags and clip channels read from a manifest, before the clips are loaded.
#[derive(Debug, Default)]
pub struct ParsedTags {
    /// The `[[tag]]` entries.
    pub tags: Vec<TagDef>,
    /// Clip name (the file stem) to its channels. Absent or empty means every bone.
    pub clip_channels: BTreeMap<String, Vec<String>>,
}

impl ParsedTags {
    /// Reads the tags and clip channels from the `figure.toml` in a package zip.
    pub fn from_zip(package_bytes: &[u8]) -> Result<Self, FigureError> {
        let mut archive = open_zip(package_bytes)?;
        let manifest_bytes = read_entry(&mut archive, MANIFEST_FILE)
            .ok_or_else(|| FigureError::MissingFile(MANIFEST_FILE.to_string()))?;
        let text = String::from_utf8(manifest_bytes)
            .map_err(|_| FigureError::Manifest("it is not UTF-8 text".to_string()))?;
        let file: ManifestTagFile =
            toml::from_str(&text).map_err(|error| FigureError::Manifest(error.to_string()))?;
        Ok(Self {
            tags: file.tag,
            clip_channels: file
                .clips
                .into_iter()
                .map(|(name, settings)| (name, settings.channels))
                .collect(),
        })
    }
}

/// Opens a zip held in memory.
pub fn open_zip(bytes: &[u8]) -> Result<ZipArchive<Cursor<&[u8]>>, FigureError> {
    ZipArchive::new(Cursor::new(bytes)).map_err(|error| FigureError::Zip(error.to_string()))
}

/// The bytes of one file in the zip, or `None` when it is not there.
pub fn read_entry(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<Vec<u8>> {
    let mut entry = archive.by_name(name).ok()?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// Whether a tag is meant for the figure. `pause`, `listen` and `end` are not.
pub fn is_figure_tag(name: &str) -> bool {
    !NON_FIGURE_TAGS.contains(&name)
}

/// The tags a figure has, by name.
pub struct TagTable {
    tags: BTreeMap<String, TagDef>,
}

impl TagTable {
    /// Builds the table. `loaded_clips` holds the clip paths that were found in the package.
    pub fn new(parsed: Vec<TagDef>, loaded_clips: &BTreeSet<String>) -> Self {
        let tags = parsed
            .into_iter()
            .map(|mut tag| {
                let has_motion = tag
                    .clip
                    .as_ref()
                    .is_some_and(|path| loaded_clips.contains(path))
                    || tag
                        .computed
                        .as_deref()
                        .and_then(ComputedKind::from_name)
                        .is_some();
                tag.showable = match tag.kind.as_str() {
                    "expression" => tag.expression.is_some(),
                    "gesture" | "reaction" => tag.expression.is_some() || has_motion,
                    _ => false,
                };
                (tag.name.clone(), tag)
            })
            .collect();
        Self { tags }
    }

    /// The tag to play for `name`: the tag itself, or its fallback, or the fixed table's.
    /// `None` when nothing can be shown.
    pub fn resolve(&self, name: &str) -> Option<&TagDef> {
        let mut current = name.to_string();
        for _ in 0..MAX_FALLBACK_STEPS {
            if let Some(tag) = self.tags.get(&current) {
                if tag.showable {
                    return Some(tag);
                }
                if let Some(fallback) = &tag.fallback {
                    current = fallback.clone();
                    continue;
                }
            }
            let (_, next) = FALLBACK_TABLE.iter().find(|(from, _)| *from == current)?;
            current = (*next).to_string();
        }
        None
    }
}
