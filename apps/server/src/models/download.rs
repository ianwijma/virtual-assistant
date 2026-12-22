//! Downloading one catalogue model: each file is fetched into a partial
//! folder, checked against its pinned SHA-256, unpacked, and only then moved
//! into the models folder. A failed download leaves nothing in place.

use std::io::Read;
use std::path::{Component, Path, PathBuf};

use heem_voice::catalogue::{CatalogueModel, DownloadFile, Unpack};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

/// The folder under the models folder where downloads are made.
pub const PARTIAL_FOLDER: &str = ".partial";

/// The files the speech to text engine loads from the folder of an archive
/// (Moonshine, the one archive of the catalogue; see `LocalSpeechToText::new`
/// in `heem-voice`). A folder without all of them cannot be used.
const ARCHIVE_ENGINE_FILES: [&str; 5] = [
    "preprocess.onnx",
    "encode.int8.onnx",
    "uncached_decode.int8.onnx",
    "cached_decode.int8.onnx",
    "tokens.txt",
];

/// The files, as paths under the models folder, that must all be there for a
/// model to count as installed: every file that is saved as it is, and for an
/// archive the files the engine loads from its folder. A model with a file
/// missing, or an empty folder, is not installed.
pub fn required_files(model: &CatalogueModel) -> Vec<String> {
    let mut files = Vec::new();
    for file in &model.download_files {
        match file.unpack {
            Unpack::None => files.extend(file.saved_as.clone()),
            Unpack::TarBz2 => files.extend(
                ARCHIVE_ENGINE_FILES
                    .iter()
                    .map(|name| format!("{}/{name}", model.installed_path)),
            ),
        }
    }
    files
}

/// Lower-case hex of a checksum.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Whether the model's files on disk are exactly the pinned downloads: each
/// has the pinned size and SHA-256. Only a file that is saved as it is can be
/// checked. What was unpacked from an archive cannot be compared with the
/// archive's checksum, so a model from an archive is never verified.
pub fn matches_pinned_downloads(models_dir: &Path, model: &CatalogueModel) -> bool {
    !model.download_files.is_empty()
        && model.download_files.iter().all(|file| {
            file.unpack == Unpack::None
                && file
                    .saved_as
                    .as_deref()
                    .and_then(|saved_as| safe_relative(saved_as).ok())
                    .is_some_and(|saved_as| file_matches(&models_dir.join(saved_as), file))
        })
}

fn file_matches(path: &Path, file: &DownloadFile) -> bool {
    let Ok(mut opened) = std::fs::File::open(path) else {
        return false;
    };
    let is_pinned_size = opened
        .metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() == file.byte_count);
    if !is_pinned_size {
        return false;
    }
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        match opened.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => hasher.update(&buffer[..read]),
            Err(_) => return false,
        }
    }
    hex(&hasher.finalize()) == file.download_sha256
}

/// Download, check, unpack and place one model. `progress` is told how many
/// bytes of the whole model have arrived. The partial folder of the model is
/// gone afterwards, whatever the outcome. The error is a reason in words for
/// the admin.
pub async fn install_model(
    client: &reqwest::Client,
    models_dir: &Path,
    model: &CatalogueModel,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<(), String> {
    let work = models_dir.join(PARTIAL_FOLDER).join(&model.model_key);
    let _ = tokio::fs::remove_dir_all(&work).await;
    let result = fetch_and_place(client, models_dir, model, &work, progress).await;
    let _ = tokio::fs::remove_dir_all(&work).await;
    result
}

async fn fetch_and_place(
    client: &reqwest::Client,
    models_dir: &Path,
    model: &CatalogueModel,
    work: &Path,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<(), String> {
    let staged = work.join("staged");
    tokio::fs::create_dir_all(&staged)
        .await
        .map_err(|error| format!("the download folder could not be made: {error}"))?;
    let mut received_before: u64 = 0;
    for (index, file) in model.download_files.iter().enumerate() {
        let downloaded = work.join(format!("download-{index}"));
        download_file(client, file, &downloaded, received_before, progress).await?;
        received_before += file.byte_count;
        let (file, staged) = (file.clone(), staged.clone());
        tokio::task::spawn_blocking(move || stage_file(&file, &downloaded, &staged))
            .await
            .map_err(|error| format!("the files could not be unpacked: {error}"))??;
    }
    let (staged, models_dir) = (staged.clone(), models_dir.to_path_buf());
    let replaced = work.join("replaced");
    let installed_path = model.installed_path.clone();
    let required = required_files(model);
    tokio::task::spawn_blocking(move || {
        place_staged(&staged, &replaced, &models_dir, &installed_path, &required)
    })
    .await
    .map_err(|error| format!("the files could not be put in place: {error}"))?
}

/// Stream one file to `destination`, hashing it on the way, and refuse it
/// when it does not match the pinned SHA-256. `received_before` is what the
/// earlier files of the model brought.
async fn download_file(
    client: &reqwest::Client,
    file: &DownloadFile,
    destination: &Path,
    received_before: u64,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<(), String> {
    let mut response = client
        .get(&file.source_address)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| format!("the download failed: {error}"))?;
    let mut output = tokio::fs::File::create(destination)
        .await
        .map_err(|error| format!("the download could not be saved: {error}"))?;
    let mut hasher = Sha256::new();
    let mut received: u64 = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("the download failed: {error}"))?
    {
        received += chunk.len() as u64;
        if received > file.byte_count {
            return Err(
                "the download is larger than the size pinned in this server, so it was thrown away"
                    .to_string(),
            );
        }
        hasher.update(&chunk);
        output
            .write_all(&chunk)
            .await
            .map_err(|error| format!("the download could not be saved: {error}"))?;
        progress(received_before + received);
    }
    output
        .flush()
        .await
        .map_err(|error| format!("the download could not be saved: {error}"))?;
    if hex(&hasher.finalize()) != file.download_sha256 {
        return Err(
            "the download does not match the checksum pinned in this server, so it was thrown away"
                .to_string(),
        );
    }
    Ok(())
}

/// Put a checked file in the staging folder: unpacked, or saved at its place.
fn stage_file(file: &DownloadFile, downloaded: &Path, staged: &Path) -> Result<(), String> {
    match file.unpack {
        Unpack::TarBz2 => unpack_tar_bz2(downloaded, staged),
        Unpack::None => {
            let saved_as = file
                .saved_as
                .as_deref()
                .ok_or("the catalogue gives no place to save a file")?;
            let target = staged.join(safe_relative(saved_as)?);
            make_parent(&target)?;
            std::fs::rename(downloaded, &target)
                .map_err(|error| format!("the file could not be saved: {error}"))
        }
    }
}

/// Extract a `.tar.bz2` into `staged`. Only files and folders are extracted,
/// and a path that leaves the folder is an error.
fn unpack_tar_bz2(archive: &Path, staged: &Path) -> Result<(), String> {
    let unpack_error =
        |error: std::io::Error| format!("the archive could not be unpacked: {error}");
    let file = std::fs::File::open(archive).map_err(unpack_error)?;
    let mut archive = tar::Archive::new(bzip2::read::BzDecoder::new(file));
    for entry in archive.entries().map_err(unpack_error)? {
        let mut entry = entry.map_err(unpack_error)?;
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir()) {
            continue;
        }
        if !entry.unpack_in(staged).map_err(unpack_error)? {
            return Err("the archive holds a path outside its folder".to_string());
        }
    }
    Ok(())
}

/// Move the staged files into the models folder, when every file the model
/// needs (`required`) is staged.
///
/// A file or folder of the model that is in place already is not trusted: it
/// may be old or half written. So in three steps:
///
/// 1. Everything of the model that is in place moves out to `replaced`, the
///    file or folder of `installed_path` first. Once that one is gone the
///    model no longer counts as installed.
/// 2. The other staged files move in. There is no old file left beside them.
/// 3. The file or folder of `installed_path` moves in last, in one move. It is
///    a file `required` names, or a folder that holds the files it names.
///
/// A stop at any point leaves the model as it was (before the first move), or
/// not installed (between the first move and the last), or installed with only
/// new files (after the last). Never old and new files together.
pub(super) fn place_staged(
    staged: &Path,
    replaced: &Path,
    models_dir: &Path,
    installed_path: &str,
    required: &[String],
) -> Result<(), String> {
    let installed = safe_relative(installed_path)?;
    let missing =
        |file: &str| format!("the download does not hold {file}, which the catalogue says it does");
    if !staged.join(&installed).exists() {
        return Err(missing(installed_path));
    }
    for file in required {
        if !staged.join(safe_relative(file)?).is_file() {
            return Err(missing(file));
        }
    }
    let mut others = Vec::new();
    collect_files(staged, Path::new(""), &installed, &mut others)?;
    // Step 1: out of the way, `installed_path` first.
    for relative in std::iter::once(&installed).chain(&others) {
        let existing = models_dir.join(relative);
        if existing.symlink_metadata().is_err() {
            continue;
        }
        let moved_out = replaced.join(relative);
        make_parent(&moved_out)?;
        std::fs::rename(&existing, &moved_out)
            .map_err(|error| format!("an earlier copy could not be moved away: {error}"))?;
    }
    // Step 2: the other files.
    for relative in &others {
        let target = models_dir.join(relative);
        make_parent(&target)?;
        std::fs::rename(staged.join(relative), &target)
            .map_err(|error| format!("a file could not be put in place: {error}"))?;
    }
    // Step 3: `installed_path`, last.
    let target = models_dir.join(&installed);
    make_parent(&target)?;
    std::fs::rename(staged.join(&installed), &target)
        .map_err(|error| format!("the model could not be put in place: {error}"))
}

/// The files under `staged/<relative>`, as paths relative to `staged`, except
/// those at or under `skip`.
fn collect_files(
    staged: &Path,
    relative: &Path,
    skip: &Path,
    files: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let read_error = |error: std::io::Error| format!("the download could not be read: {error}");
    for entry in std::fs::read_dir(staged.join(relative)).map_err(read_error)? {
        let entry = entry.map_err(read_error)?;
        let path = relative.join(entry.file_name());
        if path.starts_with(skip) {
            continue;
        }
        if entry.file_type().map_err(read_error)?.is_dir() {
            collect_files(staged, &path, skip, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

/// A path from the catalogue, which must stay inside the folder it is under.
fn safe_relative(path: &str) -> Result<PathBuf, String> {
    let path = Path::new(path);
    if path.as_os_str().is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(format!(
            "{} is not a path inside the models folder",
            path.display()
        ));
    }
    Ok(path.to_path_buf())
}

fn make_parent(target: &Path) -> Result<(), String> {
    match target.parent() {
        Some(parent) => std::fs::create_dir_all(parent)
            .map_err(|error| format!("a folder could not be made: {error}")),
        None => Ok(()),
    }
}
