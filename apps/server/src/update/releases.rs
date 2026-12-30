//! The list of releases: a GitHub releases page as JSON. Every release on it
//! counts, release candidates included.

use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::version::Version;
use serde::Deserialize;

/// How long the list may take.
const FEED_TIME_LIMIT: Duration = Duration::from_secs(30);
/// How long a download may take.
const DOWNLOAD_TIME_LIMIT: Duration = Duration::from_secs(15 * 60);

/// One release that has a program for this machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// The address of the `.tar.gz` of the server program.
    pub archive_url: String,
    /// The address of the archive's `.minisig` signature.
    pub signature_url: String,
}

#[derive(Deserialize)]
struct ReleaseEntry {
    tag_name: String,
    #[serde(default)]
    assets: Vec<AssetEntry>,
}

#[derive(Deserialize)]
struct AssetEntry {
    name: String,
    browser_download_url: String,
}

/// The name of the program's archive for this machine, as the release
/// workflow makes it.
pub fn archive_name(version: &Version) -> String {
    format!(
        "heem-server-v{version}-{}-linux.tar.gz",
        std::env::consts::ARCH
    )
}

/// Reads the releases from one address.
pub struct ReleaseFeed {
    client: reqwest::Client,
    releases_url: String,
}

impl ReleaseFeed {
    pub fn new(client: reqwest::Client, releases_url: String) -> Self {
        Self {
            client,
            releases_url,
        }
    }

    /// Every release that has this machine's archive and its signature.
    pub async fn releases(&self) -> Result<Vec<Release>, PortError> {
        let entries: Vec<ReleaseEntry> = self
            .client
            .get(&self.releases_url)
            .timeout(FEED_TIME_LIMIT)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| PortError::other(format!("cannot read the releases: {e}")))?
            .json()
            .await
            .map_err(|e| PortError::other(format!("cannot read the releases: {e}")))?;
        Ok(entries.into_iter().filter_map(pick_release).collect())
    }

    /// The newest release.
    pub async fn newest(&self) -> Result<Option<Release>, PortError> {
        Ok(self
            .releases()
            .await?
            .into_iter()
            .max_by_key(|release| release.version))
    }

    /// The release of one version.
    pub async fn release_of(&self, version: &str) -> Result<Option<Release>, PortError> {
        let Some(version) = Version::parse(version) else {
            return Ok(None);
        };
        Ok(self
            .releases()
            .await?
            .into_iter()
            .find(|release| release.version == version))
    }

    /// Download a file.
    pub async fn download(&self, url: &str) -> Result<Vec<u8>, PortError> {
        let bytes = self
            .client
            .get(url)
            .timeout(DOWNLOAD_TIME_LIMIT)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| PortError::other(format!("cannot download {url}: {e}")))?
            .bytes()
            .await
            .map_err(|e| PortError::other(format!("cannot download {url}: {e}")))?;
        Ok(bytes.to_vec())
    }
}

fn pick_release(entry: ReleaseEntry) -> Option<Release> {
    let version = Version::parse(&entry.tag_name)?;
    let archive_name = archive_name(&version);
    let signature_name = format!("{archive_name}.minisig");
    let find = |name: &str| {
        entry
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.browser_download_url.clone())
    };
    Some(Release {
        version,
        archive_url: find(&archive_name)?,
        signature_url: find(&signature_name)?,
    })
}
