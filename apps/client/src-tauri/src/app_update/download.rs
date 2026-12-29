//! Downloading a package into a private folder, and checking that it is the one
//! GitHub and the release name.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use reqwest::Client;
use sha2::{Digest, Sha256};

use super::github;
use super::releases::PackageFile;

const MOST_PACKAGE_BYTES: u64 = 1024 * 1024 * 1024;
const MOST_CHECKSUM_FILE_BYTES: usize = 4 * 1024;

/// A folder of one download, removed with all in it when this goes.
pub struct DownloadFolder(PathBuf);

impl DownloadFolder {
    /// A new folder under `parent`, both only this person's.
    pub fn create(parent: &Path) -> std::io::Result<Self> {
        let mut builder = DirBuilder::new();
        builder.mode(0o700);
        builder.recursive(true).create(parent)?;
        let folder = parent.join(uuid::Uuid::new_v4().to_string());
        builder.recursive(false).create(&folder)?;
        Ok(Self(folder))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for DownloadFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A package that passed every check.
pub struct CheckedPackage {
    pub path: PathBuf,
    /// Lower-case hex.
    pub sha256: String,
}

/// Download the package into `folder`, telling `on_received` how many bytes are
/// there. A package that does not match is deleted.
pub async fn download(
    client: &Client,
    package: &PackageFile,
    folder: &Path,
    mut on_received: impl FnMut(u64),
) -> Result<CheckedPackage, String> {
    if package.size_bytes > MOST_PACKAGE_BYTES {
        return Err("the package is too large".to_owned());
    }
    let checksum_file =
        github::get_bytes(client, &package.checksum_url, MOST_CHECKSUM_FILE_BYTES).await?;
    let checksum_file = String::from_utf8_lossy(&checksum_file);
    let path = folder.join(&package.file_name);
    let mut file = create(&path).map_err(|error| error.to_string())?;
    let mut response = github::get(client, &package.download_url).await?;
    let mut hasher = Sha256::new();
    let mut received = 0;
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        received += chunk.len() as u64;
        if received > package.size_bytes {
            return Err("the package is larger than the release says".to_owned());
        }
        hasher.update(&chunk);
        file.write_all(&chunk).map_err(|error| error.to_string())?;
        on_received(received);
    }
    file.sync_all().map_err(|error| error.to_string())?;
    let sha256 = hex(hasher);
    keep_if_genuine(&path, package, received, &sha256, &checksum_file)?;
    Ok(CheckedPackage { path, sha256 })
}

/// The checksum, in lower-case hex.
pub fn hex(hasher: Sha256) -> String {
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn create(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

/// The size must match, and the checksum both GitHub's digest and the `.sha256`
/// file. Otherwise the file is deleted.
fn keep_if_genuine(
    path: &Path,
    package: &PackageFile,
    size_bytes: u64,
    sha256: &str,
    checksum_file: &str,
) -> Result<(), String> {
    let digest = package
        .github_digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"));
    // As `sha256sum` writes it: the checksum, two spaces, the file's name.
    let mut words = checksum_file.split_whitespace();
    let listed = words.next();
    let listed_name = words.next().map(|name| name.trim_start_matches('*'));
    let problem = if size_bytes != package.size_bytes {
        "the size does not match"
    } else if !digest.is_some_and(|digest| digest.eq_ignore_ascii_case(sha256)) {
        "the checksum does not match GitHub's digest"
    } else if listed_name != Some(package.file_name.as_str())
        || !listed.is_some_and(|listed| listed.eq_ignore_ascii_case(sha256))
    {
        "the checksum does not match the .sha256 file"
    } else {
        return Ok(());
    };
    if let Err(error) = std::fs::remove_file(path) {
        eprintln!("heem: could not delete a package that does not match: {error}");
    }
    Err(problem.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_that_does_not_match_is_deleted() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.deb");
        let good = "ab".repeat(32);
        let bad = "cd".repeat(32);
        let package = |digest: Option<&str>| PackageFile {
            file_name: "a.deb".to_owned(),
            size_bytes: 3,
            github_digest: digest.map(|hex| format!("sha256:{hex}")),
            download_url: String::new(),
            checksum_url: String::new(),
        };
        let listed = |hex: &str| format!("{hex}  a.deb\n");
        let check = |digest, size, file: String| {
            std::fs::write(&path, "abc").unwrap();
            let result = keep_if_genuine(&path, &package(digest), size, &good, &file);
            assert_eq!(result.is_ok(), path.exists(), "{result:?}");
            result.is_ok()
        };
        assert!(check(Some(&good), 3, listed(&good)));
        assert!(!check(Some(&bad), 3, listed(&good)));
        assert!(!check(Some(&good), 3, listed(&bad)));
        assert!(!check(None, 3, listed(&good)));
        assert!(!check(Some(&good), 2, listed(&good)));
        assert!(!check(Some(&good), 3, format!("{good}  other.deb\n")));
    }

    #[test]
    fn the_folder_is_private_and_goes_with_its_files() {
        use std::os::unix::fs::PermissionsExt;

        let parent = tempfile::tempdir().unwrap();
        let folder = DownloadFolder::create(&parent.path().join("updates")).unwrap();
        let path = folder.path().to_path_buf();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
        std::fs::write(path.join("a.deb"), "x").unwrap();
        drop(folder);
        assert!(!path.exists());
    }
}
