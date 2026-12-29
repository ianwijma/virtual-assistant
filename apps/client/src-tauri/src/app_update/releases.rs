//! The releases as GitHub lists them, and which one is offered.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::changes::tidied_changes;
use super::version::Version;

#[derive(Debug, Deserialize)]
pub struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    published_at: Option<String>,
    body: Option<String>,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    size: u64,
    /// `sha256:<hex>`, as GitHub worked it out.
    digest: Option<String>,
    browser_download_url: String,
}

/// The kind of package this app was installed from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageKind {
    Deb,
    AppImage,
}

impl PackageKind {
    fn file_name(self, version: Version) -> String {
        let ending = match self {
            Self::Deb => "deb",
            Self::AppImage => "AppImage",
        };
        format!("heem-desktop-v{version}-x86_64.{ending}")
    }
}

/// The package file of the offered release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageFile {
    pub file_name: String,
    pub size_bytes: u64,
    pub github_digest: Option<String>,
    pub download_url: String,
    /// The `.sha256` file next to it.
    pub checksum_url: String,
}

/// What changed in one release.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseChanges {
    pub version: String,
    pub published_at: String,
    pub changes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub version: Version,
    pub package: PackageFile,
    /// Newest first: every release after the installed one up to this one.
    pub releases: Vec<ReleaseChanges>,
}

/// The highest version newer than `installed` that has a package of this kind
/// and its checksum. A candidate only when `candidates_allowed`.
pub fn offer(
    releases: &[GithubRelease],
    installed: Version,
    kind: PackageKind,
    candidates_allowed: bool,
) -> Option<Offer> {
    let mut published: Vec<(Version, &GithubRelease)> = releases
        .iter()
        .filter(|release| !release.draft)
        .filter_map(|release| Some((Version::parse(&release.tag_name)?, release)))
        .collect();
    published.sort_by_key(|(version, _)| *version);
    let (version, package) = published
        .iter()
        .rev()
        .filter(|(version, release)| {
            *version > installed
                && (candidates_allowed || !(version.is_candidate() || release.prerelease))
        })
        .find_map(|(version, release)| {
            Some((*version, package_of(release, &kind.file_name(*version))?))
        })?;

    // Each change shows once, at the oldest release that has it.
    let mut shown: HashSet<String> = HashSet::new();
    let mut changed = Vec::new();
    for (release_version, release) in published.iter().filter(|(at, _)| *at <= version) {
        // Two changes with one title read as one within a release.
        let mut titles = HashSet::new();
        let changes: Vec<String> = tidied_changes(release.body.as_deref().unwrap_or_default())
            .into_iter()
            .filter(|change| shown.insert(change.bullet.clone()))
            .filter(|change| titles.insert(change.title.clone()))
            .map(|change| change.title)
            .collect();
        if *release_version > installed {
            changed.push(ReleaseChanges {
                version: release_version.to_string(),
                published_at: release.published_at.clone().unwrap_or_default(),
                changes,
            });
        }
    }
    changed.reverse();
    Some(Offer {
        version,
        package,
        releases: changed,
    })
}

fn package_of(release: &GithubRelease, file_name: &str) -> Option<PackageFile> {
    let asset = |name: &str| release.assets.iter().find(|asset| asset.name == name);
    let package = asset(file_name)?;
    let checksum = asset(&format!("{file_name}.sha256"))?;
    Some(PackageFile {
        file_name: package.name.clone(),
        size_bytes: package.size,
        github_digest: package.digest.clone(),
        download_url: package.browser_download_url.clone(),
        checksum_url: checksum.browser_download_url.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, changes: &[&str], files: bool) -> GithubRelease {
        let body = changes
            .iter()
            .map(|c| format!("- {c}\n"))
            .collect::<String>();
        let file = format!("heem-desktop-{tag}-x86_64.deb");
        let assets = [file.clone(), format!("{file}.sha256")]
            .into_iter()
            .filter(|_| files)
            .map(|name| GithubAsset {
                browser_download_url: format!("https://github.com/{name}"),
                name,
                size: 7,
                digest: None,
            })
            .collect();
        GithubRelease {
            tag_name: tag.to_owned(),
            draft: false,
            prerelease: tag.contains("-rc."),
            published_at: Some("2026-12-29T09:41:34Z".to_owned()),
            body: Some(format!("## Changes since x\n\n{body}")),
            assets,
        }
    }

    /// The offered version, and each listed release with its changes.
    type Offered = (String, Vec<(String, Vec<String>)>);

    fn offered(releases: &[GithubRelease], installed: &str, candidates: bool) -> Option<Offered> {
        let installed = Version::parse(installed).unwrap();
        let offer = offer(releases, installed, PackageKind::Deb, candidates)?;
        let changed = offer.releases.into_iter();
        Some((
            offer.version.to_string(),
            changed.map(|r| (r.version, r.changes)).collect(),
        ))
    }

    #[test]
    fn the_highest_newer_release_with_a_package_is_offered() {
        let mut draft = release("v0.0.9", &[], true);
        draft.draft = true;
        let releases = [
            draft,
            release("v0.0.3-rc.1", &[], true),
            release("v0.0.2", &[], true),
            // No package yet.
            release("v0.0.4", &[], false),
            release("v0.0.1", &[], true),
        ];
        let version = |installed, candidates| {
            offered(&releases, installed, candidates).map(|(version, _)| version)
        };
        assert_eq!(version("0.0.1", true).as_deref(), Some("0.0.3-rc.1"));
        assert_eq!(version("0.0.1", false).as_deref(), Some("0.0.2"));
        // Never older: the installed candidate stays.
        assert_eq!(version("0.0.3-rc.1", false), None);
        assert_eq!(
            offer(
                &releases,
                Version::parse("0.0.1").unwrap(),
                PackageKind::AppImage,
                true
            ),
            None
        );
    }

    #[test]
    fn changes_are_told_apart_by_their_number() {
        let releases = [
            release("v0.0.3", &["Fix (#1)", "Fix (#2)", "Fix (#3)"], true),
            release("v0.0.2", &["Fix (#1)"], true),
        ];
        let (_, changed) = offered(&releases, "0.0.1", false).unwrap();
        let fix = vec!["Fix".to_owned()];
        assert_eq!(
            changed,
            [("0.0.3".to_owned(), fix.clone()), ("0.0.2".to_owned(), fix)]
        );
    }

    #[test]
    fn each_change_shows_once_at_its_first_release() {
        let releases = [
            release("v0.0.2", &["Old", "One", "Two", "Three"], true),
            release("v0.0.2-rc.2", &["Two", "One"], true),
            release("v0.0.2-rc.1", &["One"], true),
            release("v0.0.1", &["Old"], true),
        ];
        let (version, changed) = offered(&releases, "0.0.1", false).unwrap();
        assert_eq!(version, "0.0.2");
        let expected = [
            ("0.0.2", vec!["Three"]),
            ("0.0.2-rc.2", vec!["Two"]),
            ("0.0.2-rc.1", vec!["One"]),
        ];
        assert_eq!(
            changed,
            expected.map(|(v, c)| (v.to_owned(), c.into_iter().map(str::to_owned).collect()))
        );
    }
}
