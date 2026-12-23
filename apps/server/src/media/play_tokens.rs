//! Play tokens. A device's player has no way to send a login with a stream, so
//! the address of a stream or a cover holds a random token. The token is the
//! login. It is kept in memory, so a restart forgets it, and it ends after 12
//! hours. A device gets a new one by finding again.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::identity::secrets::new_credential;

/// How long a token is valid.
const LIFETIME: Duration = Duration::from_secs(12 * 60 * 60);

/// What a token gives access to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayKind {
    /// The bytes of a track.
    Stream,
    /// A cover picture.
    Cover,
}

/// What a play token stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayTarget {
    /// The source that holds it.
    pub source_id: String,
    /// The id of the track or of the cover in that source.
    pub remote_item_id: String,
    /// Whether it is a stream or a cover.
    pub kind: PlayKind,
}

/// The tokens that are valid now.
#[derive(Default)]
pub struct PlayTokens {
    targets: Mutex<HashMap<String, (Instant, PlayTarget)>>,
}

impl PlayTokens {
    /// A new token for a target.
    pub fn issue(&self, source_id: &str, remote_item_id: &str, kind: PlayKind) -> String {
        let token = new_credential().0;
        let now = Instant::now();
        let target = PlayTarget {
            source_id: source_id.to_owned(),
            remote_item_id: remote_item_id.to_owned(),
            kind,
        };
        let mut targets = self.targets.lock().unwrap_or_else(|e| e.into_inner());
        targets.retain(|_, (issued_at, _)| now.duration_since(*issued_at) < LIFETIME);
        targets.insert(token.clone(), (now, target));
        token
    }

    /// What a token stands for, when it is still valid.
    pub fn resolve(&self, token: &str) -> Option<PlayTarget> {
        let targets = self.targets.lock().unwrap_or_else(|e| e.into_inner());
        let (issued_at, target) = targets.get(token)?;
        (issued_at.elapsed() < LIFETIME).then(|| target.clone())
    }
}
