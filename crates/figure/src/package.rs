//! The figure package: one stored zip with `figure.toml`, the model and the clips.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::path::Path;

use heem_protocol::figure_files::FIGURE_PACKAGE_MAX_BYTES;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::FigureError;
use crate::glb::Glb;
use crate::manifest::Manifest;

/// The manifest's name in the zip.
pub const MANIFEST_FILE: &str = "figure.toml";

/// A package read into memory.
#[derive(Clone, Debug)]
pub struct FigurePackage {
    /// The manifest.
    pub manifest: Manifest,
    /// The bytes of the model file.
    pub model: Vec<u8>,
    /// Clip path (as the manifest writes it) to the clip file's bytes: every clip a state names.
    pub clips: BTreeMap<String, Vec<u8>>,
}

fn zip_error(error: impl std::fmt::Display) -> FigureError {
    FigureError::Zip(error.to_string())
}

fn read_entry(archive: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<Vec<u8>, FigureError> {
    let mut entry = archive
        .by_name(name)
        .map_err(|_| FigureError::MissingFile(name.to_string()))?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).map_err(zip_error)?;
    Ok(bytes)
}

impl FigurePackage {
    /// Reads a package: the manifest, the model and every clip a state names.
    pub fn from_zip(bytes: &[u8]) -> Result<Self, FigureError> {
        if bytes.len() > FIGURE_PACKAGE_MAX_BYTES {
            return Err(FigureError::PackageTooLarge);
        }
        let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(zip_error)?;
        let manifest_bytes = read_entry(&mut archive, MANIFEST_FILE)?;
        let manifest_text = String::from_utf8(manifest_bytes)
            .map_err(|_| FigureError::Manifest("it is not UTF-8 text".to_string()))?;
        let manifest = Manifest::parse(&manifest_text)?;
        let model = read_entry(&mut archive, &manifest.model)?;
        let mut clips = BTreeMap::new();
        for clip_path in manifest.states.values() {
            if !clips.contains_key(clip_path) {
                clips.insert(clip_path.clone(), read_entry(&mut archive, clip_path)?);
            }
        }
        Ok(Self {
            manifest,
            model,
            clips,
        })
    }
}

/// The still picture of the figure for these choices, option name to choice name. `None` when
/// the package holds none. An unknown or missing choice falls back to the first. The model is
/// not read, so this also works where the figure cannot be drawn.
pub fn still_picture(
    bytes: &[u8],
    choices: &BTreeMap<String, String>,
) -> Result<Option<Vec<u8>>, FigureError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(zip_error)?;
    let manifest_text = String::from_utf8(read_entry(&mut archive, MANIFEST_FILE)?)
        .map_err(|_| FigureError::Manifest("it is not UTF-8 text".to_string()))?;
    let manifest = Manifest::parse(&manifest_text)?;
    let first = BTreeMap::new();
    for wanted in [choices, &first] {
        if let Some(path) = manifest.still_picture_path(wanted)
            && let Ok(picture) = read_entry(&mut archive, path)
        {
            return Ok(Some(picture));
        }
    }
    Ok(None)
}

/// Writes a stored (uncompressed) zip from named files.
pub fn write_zip(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, FigureError> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, bytes) in files {
        writer.start_file(name, options).map_err(zip_error)?;
        writer.write_all(bytes).map_err(zip_error)?;
    }
    Ok(writer.finish().map_err(zip_error)?.into_inner())
}

fn read_file(path: &Path) -> Result<Vec<u8>, FigureError> {
    std::fs::read(path).map_err(|error| FigureError::Io(format!("{}: {error}", path.display())))
}

/// The names of the nodes and meshes in a glb.
fn model_names(model_name: &str, model: &[u8]) -> Result<BTreeSet<String>, FigureError> {
    let glb = Glb::parse(model_name, model)?;
    let mut names = BTreeSet::new();
    for list in ["nodes", "meshes"] {
        for entry in glb
            .json
            .get(list)
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if let Some(name) = entry.get("name").and_then(|v| v.as_str()) {
                names.insert(name.to_string());
            }
        }
    }
    Ok(names)
}

/// A manifest that names no mesh the model lacks: such names leave `optional`, a choice that
/// shows one is dropped, and an option left with nothing to change is dropped. The manifest is
/// returned as written when nothing is missing (the rewrite loses its comments).
fn drop_missing_meshes(
    model_name: &str,
    model: &[u8],
    manifest_text: &str,
    manifest_bytes: Vec<u8>,
) -> Result<Vec<u8>, FigureError> {
    use toml::{Table, Value};
    let present = model_names(model_name, model)?;
    let mut table: Table =
        toml::from_str(manifest_text).map_err(|error| FigureError::Manifest(error.to_string()))?;
    let missing = |name: &Value| name.as_str().is_some_and(|name| !present.contains(name));
    let mut changed = false;
    if let Some(Value::Array(optional)) = table.get_mut("optional") {
        let before = optional.len();
        optional.retain(|name| !missing(name));
        changed |= optional.len() != before;
    }
    if let Some(Value::Array(options)) = table.get_mut("option") {
        for option in options.iter_mut() {
            let Some(Value::Array(choices)) = option.get_mut("choice") else {
                continue;
            };
            let before = choices.len();
            choices.retain(|choice| {
                !choice
                    .get("show")
                    .and_then(Value::as_array)
                    .is_some_and(|show| show.iter().any(missing))
            });
            if choices.len() == before {
                continue;
            }
            changed = true;
            // Left with no choice that shows a mesh or holds an expression: it changes nothing.
            let changes = |choice: &Value| {
                choice
                    .get("show")
                    .and_then(Value::as_array)
                    .is_some_and(|show| !show.is_empty())
                    || choice
                        .get("expressions")
                        .and_then(Value::as_table)
                        .is_some_and(|expressions| !expressions.is_empty())
            };
            if !choices.iter().any(changes) {
                choices.clear();
            }
        }
        options.retain(|option| {
            option
                .get("choice")
                .and_then(Value::as_array)
                .is_none_or(|choices| !choices.is_empty())
        });
    }
    if !changed {
        return Ok(manifest_bytes);
    }
    toml::to_string(&table)
        .map(String::into_bytes)
        .map_err(|error| FigureError::Manifest(error.to_string()))
}

/// Packs a built figure folder into a stored zip: `figure.toml` (from `manifest_path`), the model,
/// every file under `clips/`, the textures and the still picture of every choice, and `LICENCE`
/// if it sits next to the manifest. The still pictures are read from next to the manifest too:
/// they are kept in the repository, and the built folder is not. A named file that is missing
/// is an error.
pub fn pack_folder(built_dir: &Path, manifest_path: &Path) -> Result<Vec<u8>, FigureError> {
    let manifest_bytes = read_file(manifest_path)?;
    let manifest_text = String::from_utf8(manifest_bytes.clone())
        .map_err(|_| FigureError::Manifest("it is not UTF-8 text".to_string()))?;
    let manifest = Manifest::parse(&manifest_text)?;

    let model = read_file(&built_dir.join(&manifest.model))?;
    let manifest_bytes =
        drop_missing_meshes(&manifest.model, &model, &manifest_text, manifest_bytes)?;
    // Without the choices that were dropped: the package names no picture of those.
    let packed_manifest = Manifest::parse(&String::from_utf8_lossy(&manifest_bytes))?;
    let mut files = vec![
        (MANIFEST_FILE.to_string(), manifest_bytes),
        (manifest.model.clone(), model),
    ];
    let clips_dir = built_dir.join("clips");
    if clips_dir.is_dir() {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(&clips_dir)
            .map_err(|error| FigureError::Io(format!("{}: {error}", clips_dir.display())))?
        {
            let entry = entry.map_err(|error| FigureError::Io(error.to_string()))?;
            if entry.path().is_file() {
                names.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        names.sort();
        for name in names {
            let bytes = read_file(&clips_dir.join(&name))?;
            files.push((format!("clips/{name}"), bytes));
        }
    }
    // Every texture a choice names, once: the choices may share one, such as the face's.
    let texture_paths: BTreeSet<&String> = manifest
        .options
        .iter()
        .flat_map(|option| &option.choices)
        .flat_map(|choice| choice.textures.values())
        .collect();
    for texture_path in texture_paths {
        files.push((
            texture_path.clone(),
            read_file(&built_dir.join(texture_path))?,
        ));
    }
    if let Some(folder) = manifest_path.parent() {
        let picture_paths: BTreeSet<&String> = packed_manifest
            .options
            .iter()
            .flat_map(|option| &option.choices)
            .filter_map(|choice| choice.preview.as_ref())
            .collect();
        for picture_path in picture_paths {
            let file = folder.join(picture_path);
            if !file.is_file() {
                return Err(FigureError::MissingFile(picture_path.clone()));
            }
            files.push((picture_path.clone(), read_file(&file)?));
        }
        let licence = folder.join("LICENCE");
        if licence.is_file() {
            files.push(("LICENCE".to_string(), read_file(&licence)?));
        }
    }
    // Every clip a state names must be in the package.
    for clip_path in manifest.states.values() {
        if !files.iter().any(|(name, _)| name == clip_path) {
            return Err(FigureError::MissingFile(clip_path.clone()));
        }
    }
    let zip = write_zip(&files)?;
    if zip.len() > FIGURE_PACKAGE_MAX_BYTES {
        return Err(FigureError::PackageTooLarge);
    }
    Ok(zip)
}

/// A package of the axolotl, for tests: its model and three clips, with a short manifest.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    const MODEL: &[u8] = include_bytes!("../tests/fixtures/axolotl/axolotl.vrm");
    const IDLE: &[u8] = include_bytes!("../tests/fixtures/axolotl/idle.vrma");
    const LISTEN: &[u8] = include_bytes!("../tests/fixtures/axolotl/listen.vrma");
    const THINK: &[u8] = include_bytes!("../tests/fixtures/axolotl/think.vrma");

    /// The manifest of the axolotl, cut to the three clips of the test files.
    pub const MANIFEST: &str = r#"
format = 1
id = "axolotl"
name = "Axolotl"
version = "0.2.0"
model = "axolotl.vrm"

[states]
idle = "clips/idle.vrma"
listening = "clips/listen.vrma"
thinking = "clips/think.vrma"
speaking = "clips/idle.vrma"

[clips]
idle = { loops = true }
listen = { loops = false }
think = { loops = true }
"#;

    /// The zip bytes, laid out as the manifest's paths say.
    pub fn axolotl_zip() -> Vec<u8> {
        write_zip(&[
            (MANIFEST_FILE.to_string(), MANIFEST.as_bytes().to_vec()),
            ("axolotl.vrm".to_string(), MODEL.to_vec()),
            ("clips/idle.vrma".to_string(), IDLE.to_vec()),
            ("clips/listen.vrma".to_string(), LISTEN.to_vec()),
            ("clips/think.vrma".to_string(), THINK.to_vec()),
        ])
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn a_package_over_the_size_limit_is_refused() {
        let bytes = vec![0u8; FIGURE_PACKAGE_MAX_BYTES + 1];
        assert_eq!(
            FigurePackage::from_zip(&bytes).unwrap_err(),
            FigureError::PackageTooLarge
        );
    }

    #[test]
    fn a_packed_figure_reads_back() {
        let package = FigurePackage::from_zip(&axolotl_zip()).unwrap();
        assert_eq!(package.manifest.id, "axolotl");
        assert!(package.model.starts_with(b"glTF"));
        assert_eq!(package.clips.len(), 3);
        assert!(package.clips["clips/think.vrma"].starts_with(b"glTF"));
    }

    #[test]
    fn a_missing_clip_is_named() {
        let zip = write_zip(&[
            (MANIFEST_FILE.to_string(), MANIFEST.as_bytes().to_vec()),
            ("axolotl.vrm".to_string(), vec![0]),
        ])
        .unwrap();
        let error = FigurePackage::from_zip(&zip).unwrap_err();
        assert_eq!(
            error,
            FigureError::MissingFile("clips/idle.vrma".to_string())
        );
    }

    #[test]
    fn a_choice_gives_its_picture_and_any_other_the_first() {
        let manifest = format!(
            "{MANIFEST}\n[[option]]\nname = \"colour\"\n\
             [[option.choice]]\nname = \"pink\"\npreview = \"previews/pink.webp\"\n\
             [[option.choice]]\nname = \"gold\"\npreview = \"previews/gold.webp\"\n\
             [[option.choice]]\nname = \"plain\"\n\
             [[option.choice]]\nname = \"lost\"\npreview = \"previews/lost.webp\"\n"
        );
        let zip = write_zip(&[
            (MANIFEST_FILE.to_string(), manifest.into_bytes()),
            ("previews/pink.webp".to_string(), b"pink".to_vec()),
            ("previews/gold.webp".to_string(), b"gold".to_vec()),
        ])
        .unwrap();
        let picture = |choices: &[(&str, &str)]| {
            let choices = choices
                .iter()
                .map(|(option, choice)| (option.to_string(), choice.to_string()))
                .collect();
            still_picture(&zip, &choices).unwrap().unwrap()
        };
        assert_eq!(picture(&[("colour", "gold")]), b"gold");
        for other in ["pink", "unknown", "plain", "lost"] {
            assert_eq!(picture(&[("colour", other)]), b"pink", "{other}");
        }
        assert_eq!(picture(&[]), b"pink");
        // A package without pictures is no error.
        assert_eq!(
            still_picture(&axolotl_zip(), &BTreeMap::new()).unwrap(),
            None
        );
    }

    #[test]
    fn garbage_is_not_a_zip() {
        assert!(matches!(
            FigurePackage::from_zip(b"nope"),
            Err(FigureError::Zip(_))
        ));
    }
}
