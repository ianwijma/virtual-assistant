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
const NON_FIGURE_TAGS: [&str; 4] = ["pause", "listen", "end", "converse"];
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
    /// `expression`, `gesture`, `reaction` or `part`. Other kinds are not shown. A `part` tag
    /// only sets drivers, for its `hold` seconds.
    #[serde(default)]
    pub kind: String,
    /// The expression to hold.
    #[serde(default)]
    pub expression: Option<String>,
    /// The weight the expression is held at.
    #[serde(default = "default_weight")]
    pub weight: f64,
    /// How long the expression is held, or a `part` tag's drivers, in seconds.
    #[serde(default)]
    pub hold: Option<f64>,
    /// The clip a gesture plays, as the zip names it.
    #[serde(default)]
    pub clip: Option<String>,
    /// A computed motion, such as `laugh-shake`.
    #[serde(default)]
    pub computed: Option<String>,
    /// The gesture lifts the body off the floor and holds it there while the reply is spoken:
    /// metres on top of the lift its clip has.
    #[serde(default)]
    pub lift: Option<f64>,
    /// The tag to use when this one cannot be shown.
    #[serde(default)]
    pub fallback: Option<String>,
    /// Driver values the tag sets while it plays, by driver name.
    #[serde(default)]
    pub set: BTreeMap<String, f64>,
    /// The parts of the figure the tag needs to be shown, such as `arms`.
    #[serde(default)]
    pub needs: Vec<String>,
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
    parts: Vec<String>,
    #[serde(default)]
    tag: Vec<TagDef>,
    #[serde(default)]
    clips: BTreeMap<String, ClipSettings>,
}

/// The tags and clip channels read from a manifest, before the clips are loaded.
#[derive(Debug, Default)]
pub struct ParsedTags {
    /// The figure's top-level `parts` list: the parts it has.
    pub parts: Vec<String>,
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
            parts: file.parts,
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
    shown_parts: BTreeSet<String>,
}

impl TagTable {
    /// Builds the table. `loaded_clips` holds the clip paths that were found in the package;
    /// `shown_parts` the parts the device shows.
    pub fn new(
        parsed: Vec<TagDef>,
        loaded_clips: &BTreeSet<String>,
        shown_parts: BTreeSet<String>,
    ) -> Self {
        let tags = parsed
            .into_iter()
            .map(|mut tag| {
                let has_motion = tag
                    .clip
                    .as_ref()
                    .is_some_and(|path| loaded_clips.contains(path))
                    || ComputedKind::for_tag(&tag).is_some();
                tag.showable = match tag.kind.as_str() {
                    "expression" => tag.expression.is_some(),
                    "gesture" | "reaction" => tag.expression.is_some() || has_motion,
                    "part" => !tag.set.is_empty(),
                    _ => false,
                };
                (tag.name.clone(), tag)
            })
            .collect();
        Self { tags, shown_parts }
    }

    /// Sets the parts the device shows. A tag that needs another part cannot be shown.
    pub fn set_shown_parts(&mut self, shown_parts: BTreeSet<String>) {
        self.shown_parts = shown_parts;
    }

    /// Whether the tag can be shown: the figure can play it and every part it needs is shown.
    fn can_show(&self, tag: &TagDef) -> bool {
        tag.showable && tag.needs.iter().all(|part| self.shown_parts.contains(part))
    }

    /// The tag to play for `name`: the tag itself, or its own fallback, or the fixed table's.
    /// The fixed table is tried at every step of the chain. `None` when nothing can be shown.
    pub fn resolve(&self, name: &str) -> Option<&TagDef> {
        self.resolve_step(name, &mut Vec::new())
    }

    fn resolve_step<'a>(&'a self, name: &str, visited: &mut Vec<String>) -> Option<&'a TagDef> {
        if visited.len() >= MAX_FALLBACK_STEPS || visited.iter().any(|seen| seen == name) {
            return None;
        }
        visited.push(name.to_string());
        let tag = self.tags.get(name);
        if let Some(tag) = tag.filter(|tag| self.can_show(tag)) {
            return Some(tag);
        }
        if let Some(fallback) = tag.and_then(|tag| tag.fallback.as_deref())
            && let Some(found) = self.resolve_step(fallback, visited)
        {
            return Some(found);
        }
        let (_, next) = FALLBACK_TABLE.iter().find(|(from, _)| *from == name)?;
        self.resolve_step(next, visited)
    }
}
