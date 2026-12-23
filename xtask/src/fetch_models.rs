//! `cargo run -p heem-xtask -- fetch-models --to <dir> [--catalogue <file>]`:
//! download every model of `crates/voice/models.toml` into `<dir>`, laid out
//! as `HEEM_VOICE_MODELS` expects, and fail when a download does not match
//! its pinned SHA-256 or size. A model whose `installed_path` and `saved_as`
//! files are all in `<dir>` is left as it is. The files of a model are staged
//! in `<dir>/.partial` and put in place together, `installed_path` last.
//!
//! The model job in `.github/workflows/models.yml` runs this. It reads the
//! catalogue with its own small structs: this crate must not depend on
//! `heem-voice`, which builds sherpa-onnx and espeak-ng.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

const USAGE: &str =
    "usage: cargo run -p heem-xtask -- fetch-models --to <dir> [--catalogue <file>]";

#[derive(Deserialize)]
struct Catalogue {
    catalogue_models: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    model_key: String,
    installed_path: String,
    download_files: Vec<DownloadFile>,
}

#[derive(Deserialize)]
struct DownloadFile {
    source_address: String,
    download_sha256: String,
    byte_count: u64,
    unpack: String,
    saved_as: Option<String>,
}

pub fn run(args: &[String]) -> Result<(), String> {
    let mut to = None;
    let mut catalogue = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/voice/models.toml");
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let value = args.next().ok_or(USAGE)?;
        match flag.as_str() {
            "--to" => to = Some(PathBuf::from(value)),
            "--catalogue" => catalogue = PathBuf::from(value),
            _ => return Err(USAGE.to_string()),
        }
    }
    let to = to.ok_or(USAGE)?;
    let text = std::fs::read_to_string(&catalogue)
        .map_err(|error| format!("cannot read {}: {error}", catalogue.display()))?;
    fetch(&text, &to)
}

/// Download the models of `catalogue_text` that are not in `to` yet.
fn fetch(catalogue_text: &str, to: &Path) -> Result<(), String> {
    let catalogue: Catalogue =
        toml::from_str(catalogue_text).map_err(|error| format!("bad catalogue: {error}"))?;
    let partial = to.join(".partial");
    std::fs::create_dir_all(&partial)
        .map_err(|error| format!("cannot create {}: {error}", partial.display()))?;
    let mut failures = Vec::new();
    for model in &catalogue.catalogue_models {
        if is_in_place(model, to) {
            println!("{}: already in place", model.model_key);
            continue;
        }
        match fetch_model(model, to, &partial) {
            Ok(()) => println!("{}: ok", model.model_key),
            Err(message) => failures.push(format!("{}: {message}", model.model_key)),
        }
    }
    let _ = std::fs::remove_dir_all(&partial);
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// A model is in place when its `installed_path` and every `saved_as` file
/// exist. A model that was cut short is fetched again.
fn is_in_place(model: &Model, to: &Path) -> bool {
    to.join(&model.installed_path).exists()
        && model
            .download_files
            .iter()
            .filter_map(|file| file.saved_as.as_ref())
            .all(|saved_as| to.join(saved_as).exists())
}

/// Download, check and unpack every file of a model into a staging folder of
/// its own, then put the result in place. `installed_path` goes last, so a
/// model that was cut short is never taken for a complete one.
fn fetch_model(model: &Model, to: &Path, partial: &Path) -> Result<(), String> {
    let staging = partial.join(&model.model_key);
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
    for (index, file) in model.download_files.iter().enumerate() {
        let downloaded = partial.join(format!("{}-{index}.download", model.model_key));
        download(&file.source_address, &downloaded)?;
        let size = std::fs::metadata(&downloaded)
            .map_err(|error| error.to_string())?
            .len();
        if size != file.byte_count {
            return Err(format!(
                "{} is {size} bytes, the catalogue says {}",
                file.source_address, file.byte_count
            ));
        }
        let found = sha256_of_file(&downloaded).map_err(|error| error.to_string())?;
        if found != file.download_sha256 {
            return Err(format!(
                "{} has SHA-256 {found}, the catalogue says {}",
                file.source_address, file.download_sha256
            ));
        }
        place(file, &downloaded, &staging)?;
    }
    publish(model, &staging, to)
}

/// Move the staged files of a model into `to`, `installed_path` last.
fn publish(model: &Model, staging: &Path, to: &Path) -> Result<(), String> {
    let installed = Path::new(&model.installed_path);
    if !staging.join(installed).exists() {
        return Err(format!("{} was not produced", model.installed_path));
    }
    for saved_as in model
        .download_files
        .iter()
        .filter_map(|f| f.saved_as.as_ref())
    {
        if !staging.join(saved_as).exists() {
            return Err(format!("{saved_as} was not produced"));
        }
    }
    let mut others = Vec::new();
    files_outside(staging, Path::new(""), installed, &mut others)
        .map_err(|error| error.to_string())?;
    for relative in others {
        move_into_place(&staging.join(&relative), &to.join(&relative))?;
    }
    move_into_place(&staging.join(installed), &to.join(installed))
}

/// List the files under `staging/relative` that are not at or under `skip`.
fn files_outside(
    staging: &Path,
    relative: &Path,
    skip: &Path,
    found: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(staging.join(relative))? {
        let path = relative.join(entry?.file_name());
        if path == skip {
            continue;
        }
        if staging.join(&path).is_dir() {
            files_outside(staging, &path, skip, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}

fn move_into_place(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    if to.is_dir() {
        // Left over from a run that was cut short.
        std::fs::remove_dir_all(to).map_err(|error| error.to_string())?;
    }
    std::fs::rename(from, to).map_err(|error| format!("cannot place {}: {error}", to.display()))
}

fn download(address: &str, destination: &Path) -> Result<(), String> {
    let status = Command::new("curl")
        .args(["--fail", "--location", "--silent", "--show-error"])
        .args(["--retry", "3", "--output"])
        .arg(destination)
        .arg(address)
        .status()
        .map_err(|error| format!("cannot start curl: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("download of {address} failed ({status})"))
    }
}

fn place(file: &DownloadFile, downloaded: &Path, to: &Path) -> Result<(), String> {
    match file.unpack.as_str() {
        "tar_bz2" => {
            let status = Command::new("tar")
                .arg("-xjf")
                .arg(downloaded)
                .arg("-C")
                .arg(to)
                .status()
                .map_err(|error| format!("cannot start tar: {error}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!(
                    "unpacking {} failed ({status})",
                    file.source_address
                ))
            }
        }
        "none" => {
            let saved_as = file
                .saved_as
                .as_ref()
                .ok_or_else(|| format!("{} has no saved_as", file.source_address))?;
            let destination = to.join(saved_as);
            if let Some(parent) = destination.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            std::fs::rename(downloaded, &destination)
                .map_err(|error| format!("cannot place {}: {error}", destination.display()))
        }
        other => Err(format!("unknown unpack value {other:?}")),
    }
}

fn sha256_of_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A catalogue of one file, served from disk, with the given checksum.
    fn catalogue_for(source: &Path, sha256: &str, byte_count: u64) -> String {
        format!(
            r#"
[[catalogue_models]]
model_key = "test-model"
installed_path = "test/model.bin"

[[catalogue_models.download_files]]
source_address = "file://{}"
download_sha256 = "{sha256}"
byte_count = {byte_count}
unpack = "none"
saved_as = "test/model.bin"
"#,
            source.display()
        )
    }

    #[test]
    fn a_file_with_the_pinned_checksum_is_placed() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("source.bin");
        std::fs::write(&source, b"model bytes").unwrap();
        let sha256 = sha256_of_file(&source).unwrap();
        let to = folder.path().join("models");

        fetch(&catalogue_for(&source, &sha256, 11), &to).unwrap();

        assert_eq!(
            std::fs::read(to.join("test/model.bin")).unwrap(),
            b"model bytes"
        );
    }

    #[test]
    fn a_checksum_mismatch_fails_and_places_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("source.bin");
        std::fs::write(&source, b"model bytes").unwrap();
        let to = folder.path().join("models");

        let error = fetch(&catalogue_for(&source, &"0".repeat(64), 11), &to).unwrap_err();

        assert!(error.contains("SHA-256"), "{error}");
        assert!(!to.join("test/model.bin").exists());
    }

    #[test]
    fn a_model_whose_second_file_fails_is_not_left_half_placed() {
        let folder = tempfile::tempdir().unwrap();
        let first = folder.path().join("first.bin");
        std::fs::write(&first, b"model bytes").unwrap();
        let first_sha256 = sha256_of_file(&first).unwrap();
        let second = folder.path().join("second.json");
        std::fs::write(&second, b"{}").unwrap();
        let to = folder.path().join("models");
        let catalogue = |second_sha256: &str| {
            format!(
                r#"
[[catalogue_models]]
model_key = "two-files"
installed_path = "test/model.bin"

[[catalogue_models.download_files]]
source_address = "file://{}"
download_sha256 = "{first_sha256}"
byte_count = 11
unpack = "none"
saved_as = "test/model.bin"

[[catalogue_models.download_files]]
source_address = "file://{}"
download_sha256 = "{second_sha256}"
byte_count = 2
unpack = "none"
saved_as = "test/model.bin.json"
"#,
                first.display(),
                second.display()
            )
        };

        fetch(&catalogue(&"0".repeat(64)), &to).unwrap_err();
        assert!(!to.join("test/model.bin").exists());

        // A retry with the right checksum fetches the whole model.
        fetch(&catalogue(&sha256_of_file(&second).unwrap()), &to).unwrap();
        assert!(to.join("test/model.bin").exists());
        assert!(to.join("test/model.bin.json").exists());
    }

    #[test]
    fn a_size_mismatch_fails() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("source.bin");
        std::fs::write(&source, b"model bytes").unwrap();
        let sha256 = sha256_of_file(&source).unwrap();
        let to = folder.path().join("models");

        let error = fetch(&catalogue_for(&source, &sha256, 12), &to).unwrap_err();

        assert!(error.contains("bytes"), "{error}");
    }
}
