//! What is known about updates during this run, and which upgrade attempt may
//! change it. Only kept in memory: the app looks again when it starts.

use tauri::async_runtime::JoinHandle;

use super::releases::{GithubRelease, Offer, PackageFile};
use super::status::{AppUpdateStatus, OfferedUpdate, Upgrade};

#[derive(Default)]
pub struct State {
    pub releases: Vec<GithubRelease>,
    pub last_checked_at: Option<String>,
    pub checking: bool,
    pub check_failed: bool,
    pub supported: bool,
    pub candidates_allowed: bool,
    /// The download of the running attempt.
    pub download: Option<JoinHandle<()>>,
    upgrade: Upgrade,
    /// What the releases and the switch give now.
    offer: Option<Offer>,
    /// What the running or failed attempt is of.
    attempted: Option<Offer>,
    /// The number of the last attempt: an earlier one changes nothing.
    attempt: u64,
    /// The number of the last snapshot, so the pages can drop an older one.
    revision: u64,
}

impl State {
    fn is_running(&self) -> bool {
        !matches!(self.upgrade, Upgrade::None | Upgrade::Failed)
    }

    fn is_downloading(&self) -> bool {
        matches!(self.upgrade, Upgrade::Downloading { .. })
    }

    /// The releases or the switch changed. A failure of another offer than the
    /// new one goes away.
    pub fn set_offer(&mut self, offer: Option<Offer>) {
        let version = |offer: &Option<Offer>| offer.as_ref().map(|offer| offer.version);
        if self.upgrade == Upgrade::Failed && version(&offer) != version(&self.attempted) {
            self.upgrade = Upgrade::None;
            self.attempted = None;
        }
        self.offer = offer;
    }

    /// Start an attempt for this version: the number of it, and the package.
    pub fn begin(&mut self, version: &str) -> Result<(u64, PackageFile), &'static str> {
        if self.is_running() {
            return Err("an upgrade is running");
        }
        let offer = self
            .shown_offer()
            .filter(|offer| offer.version.to_string() == version)
            .ok_or("that version is not offered")?
            .clone();
        let package = offer.package.clone();
        self.upgrade = Upgrade::Downloading {
            received_bytes: 0,
            total_bytes: package.size_bytes,
        };
        self.attempted = Some(offer);
        self.attempt += 1;
        Ok((self.attempt, package))
    }

    /// Progress of a download, or the step from it to the install. `false` when
    /// this attempt was cancelled.
    pub fn leave_download(&mut self, attempt: u64, next: Upgrade) -> bool {
        self.is_downloading() && self.advance(attempt, next)
    }

    /// `false` when this attempt is over.
    pub fn advance(&mut self, attempt: u64, next: Upgrade) -> bool {
        if attempt != self.attempt || !self.is_running() {
            return false;
        }
        self.upgrade = next;
        if next == Upgrade::None {
            self.attempted = None;
        }
        true
    }

    /// Stop a download. An install that began goes on.
    pub fn cancel(&mut self) -> bool {
        if !self.is_downloading() {
            return false;
        }
        self.upgrade = Upgrade::None;
        self.attempted = None;
        // Dropping the download removes its folder.
        if let Some(download) = self.download.take() {
            download.abort();
        }
        true
    }

    fn shown_offer(&self) -> Option<&Offer> {
        self.attempted.as_ref().or(self.offer.as_ref())
    }

    pub fn snapshot(&mut self, installed_version: String) -> AppUpdateStatus {
        self.revision += 1;
        let offered = self
            .shown_offer()
            .filter(|_| self.supported)
            .map(|offer| OfferedUpdate {
                version: offer.version.to_string(),
                package_bytes: offer.package.size_bytes,
                releases: offer.releases.clone(),
            });
        AppUpdateStatus {
            revision: self.revision,
            supported: self.supported,
            installed_version,
            release_candidates_allowed: self.candidates_allowed,
            last_checked_at: self.last_checked_at.clone(),
            checking: self.checking,
            check_failed: self.check_failed,
            offered,
            upgrade: self.upgrade,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_update::version::Version;

    fn offer(version: &str) -> Option<Offer> {
        Some(Offer {
            version: Version::parse(version).unwrap(),
            package: PackageFile {
                file_name: "a.deb".to_owned(),
                size_bytes: 7,
                github_digest: None,
                download_url: String::new(),
                checksum_url: String::new(),
            },
            releases: Vec::new(),
        })
    }

    fn state() -> State {
        let mut state = State {
            supported: true,
            ..State::default()
        };
        state.set_offer(offer("0.0.2"));
        state
    }

    fn shown(state: &mut State) -> (Option<String>, Upgrade) {
        let status = state.snapshot("0.0.1".to_owned());
        (
            status.offered.map(|offered| offered.version),
            status.upgrade,
        )
    }

    #[test]
    fn a_cancelled_attempt_does_not_go_on_beside_the_next_one() {
        let mut state = state();
        let (first, _) = state.begin("0.0.2").unwrap();
        assert!(state.begin("0.0.2").is_err());
        assert!(state.cancel());
        let (second, _) = state.begin("0.0.2").unwrap();

        assert!(!state.leave_download(first, Upgrade::Installing));
        assert!(!state.advance(first, Upgrade::Failed));
        assert!(matches!(shown(&mut state).1, Upgrade::Downloading { .. }));

        assert!(state.leave_download(second, Upgrade::Installing));
        assert!(!state.cancel());
    }

    #[test]
    fn the_offer_of_an_attempt_stays_until_another_follows_its_failure() {
        let mut state = state();
        let (attempt, _) = state.begin("0.0.2").unwrap();
        state.set_offer(offer("0.0.3"));
        assert_eq!(shown(&mut state).0.as_deref(), Some("0.0.2"));
        assert!(state.advance(attempt, Upgrade::Failed));
        assert_eq!(shown(&mut state), (Some("0.0.2".into()), Upgrade::Failed));

        // Try again.
        let (attempt, _) = state.begin("0.0.2").unwrap();
        assert!(state.advance(attempt, Upgrade::Failed));
        // The same offer keeps the failure.
        state.set_offer(offer("0.0.2"));
        assert_eq!(shown(&mut state).1, Upgrade::Failed);
        state.set_offer(offer("0.0.3"));
        assert_eq!(shown(&mut state), (Some("0.0.3".into()), Upgrade::None));

        let (attempt, _) = state.begin("0.0.3").unwrap();
        assert!(state.advance(attempt, Upgrade::Failed));
        state.set_offer(None);
        assert_eq!(shown(&mut state), (None, Upgrade::None));
    }

    #[test]
    fn each_snapshot_has_a_higher_revision() {
        let mut state = state();
        let first = state.snapshot(String::new()).revision;
        assert!(state.snapshot(String::new()).revision > first);
    }
}
