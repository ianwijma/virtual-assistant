//! Downloading a vendor's release, checking it against the pinned SHA-256 and
//! putting the tool's program in place.

use std::io::Read;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use heem_protocol::vendor_tools::VendorToolName;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::releases::{Packaging, Release, pinned_release, program_name};

/// Where a release comes from. The real one downloads over HTTPS; a test gives
/// its own bytes.
#[async_trait]
pub trait ReleaseSource: Send + Sync {
    /// The release to install for this machine, or `None` when it is not a
    /// supported platform.
    fn release(&self, tool: VendorToolName) -> Option<Release>;

    /// Write the file at `address` to `destination`. `progress` is told how far
    /// the download is, 0 to 100.
    async fn download(
        &self,
        address: &str,
        destination: &Path,
        progress: &(dyn Fn(u8) + Send + Sync),
    ) -> Result<(), String>;
}

/// The vendors' own release servers, over HTTPS.
pub struct HttpReleaseSource {
    client: reqwest::Client,
}

impl HttpReleaseSource {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }
}

impl Default for HttpReleaseSource {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ReleaseSource for HttpReleaseSource {
    fn release(&self, tool: VendorToolName) -> Option<Release> {
        pinned_release(tool, std::env::consts::OS, std::env::consts::ARCH)
    }

    async fn download(
        &self,
        address: &str,
        destination: &Path,
        progress: &(dyn Fn(u8) + Send + Sync),
    ) -> Result<(), String> {
        let mut response = self
            .client
            .get(address)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| format!("the download failed: {error}"))?;
        let total = response.content_length().filter(|total| *total > 0);
        let mut file = tokio::fs::File::create(destination)
            .await
            .map_err(|error| format!("the download could not be saved: {error}"))?;
        let mut received: u64 = 0;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("the download failed: {error}"))?
        {
            file.write_all(&chunk)
                .await
                .map_err(|error| format!("the download could not be saved: {error}"))?;
            received += chunk.len() as u64;
            if let Some(total) = total {
                progress((received.saturating_mul(100) / total).min(100) as u8);
            }
        }
        file.flush()
            .await
            .map_err(|error| format!("the download could not be saved: {error}"))
    }
}

/// A tool put in place.
#[derive(Debug, PartialEq, Eq)]
pub struct PlacedTool {
    pub binary_path: PathBuf,
    pub download_sha256: String,
}

/// Download `release`, check it and put the program at
/// `<tool_folder>/<version>/<program>`. The release is kept in a staging folder
/// until it has passed, so a failed install leaves nothing behind.
pub async fn install_release(
    source: &dyn ReleaseSource,
    tool: VendorToolName,
    release: &Release,
    tool_folder: &Path,
    progress: &(dyn Fn(u8) + Send + Sync),
) -> Result<PlacedTool, String> {
    let staging = tool_folder.join("staging");
    let _ = tokio::fs::remove_dir_all(&staging).await;
    tokio::fs::create_dir_all(&staging)
        .await
        .map_err(|error| format!("the tools folder could not be made: {error}"))?;
    let result = stage_and_place(source, tool, release, tool_folder, &staging, progress).await;
    if result.is_err() {
        let _ = tokio::fs::remove_dir_all(&staging).await;
    }
    result
}

async fn stage_and_place(
    source: &dyn ReleaseSource,
    tool: VendorToolName,
    release: &Release,
    tool_folder: &Path,
    staging: &Path,
    progress: &(dyn Fn(u8) + Send + Sync),
) -> Result<PlacedTool, String> {
    let downloaded = staging.join("download");
    source
        .download(&release.download_address, &downloaded, progress)
        .await?;
    let download_sha256 = {
        let downloaded = downloaded.clone();
        tokio::task::spawn_blocking(move || sha256_of_file(&downloaded))
            .await
            .map_err(|error| format!("the checksum could not be made: {error}"))?
            .map_err(|error| format!("the checksum could not be made: {error}"))?
    };
    if download_sha256 != release.sha256 {
        return Err(
            "the download does not match the checksum pinned in this server, so it was thrown away"
                .to_string(),
        );
    }
    let program = staging.join(program_name(tool));
    match release.packaging {
        Packaging::Program => tokio::fs::rename(&downloaded, &program)
            .await
            .map_err(|error| format!("the program could not be put in place: {error}"))?,
        Packaging::GzippedTar => {
            let (archive, destination) = (downloaded.clone(), program.clone());
            tokio::task::spawn_blocking(move || unpack_single_file(&archive, &destination))
                .await
                .map_err(|error| format!("the release could not be unpacked: {error}"))??;
            let _ = tokio::fs::remove_file(&downloaded).await;
        }
    }
    make_executable(&program)?;
    let version_folder = tool_folder.join(&release.version);
    let _ = tokio::fs::remove_dir_all(&version_folder).await;
    tokio::fs::rename(staging, &version_folder)
        .await
        .map_err(|error| format!("the program could not be put in place: {error}"))?;
    Ok(PlacedTool {
        binary_path: version_folder.join(program_name(tool)),
        download_sha256,
    })
}

/// The SHA-256 of a file, in lower-case hex.
pub fn sha256_of_file(path: &Path) -> std::io::Result<String> {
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

/// Write the one regular file of a `.tar.gz` to `destination`. Its name inside
/// the archive is not used, so a path in the archive cannot reach elsewhere.
fn unpack_single_file(archive: &Path, destination: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive)
        .map_err(|error| format!("the release could not be opened: {error}"))?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let entries = archive
        .entries()
        .map_err(|error| format!("the release could not be unpacked: {error}"))?;
    for entry in entries {
        let mut entry =
            entry.map_err(|error| format!("the release could not be unpacked: {error}"))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let mut output = std::fs::File::create(destination)
            .map_err(|error| format!("the program could not be written: {error}"))?;
        std::io::copy(&mut entry, &mut output)
            .map_err(|error| format!("the release could not be unpacked: {error}"))?;
        return Ok(());
    }
    Err("the release holds no program".to_string())
}

fn make_executable(program: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755))
            .map_err(|error| format!("the program could not be made runnable: {error}"))?;
    }
    #[cfg(not(unix))]
    let _ = program;
    Ok(())
}
