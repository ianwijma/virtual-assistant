//! When the device's copy was last up to date. It is kept in memory only, so a
//! restarted app does not know it until it signs in again.

use heem_bridge::relay::SessionId;
use heem_protocol::ids::Timestamp;

#[derive(Default)]
pub struct LastUpToDate {
    /// The connection the device is signed in on now.
    signed_in_session: Option<SessionId>,
    /// When the last signed-in connection ended.
    ended_at: Option<Timestamp>,
}

impl LastUpToDate {
    pub fn signed_in(&mut self, session: SessionId) {
        self.signed_in_session = Some(session);
    }

    /// A connection ended. Only the signed-in one sets the time: one that never
    /// signed in, or an older one, leaves it as it was.
    pub fn ended(&mut self, session: SessionId, at: Timestamp) {
        if self.signed_in_session == Some(session) {
            self.signed_in_session = None;
            self.ended_at = Some(at);
        }
    }

    /// The sign-in was forgotten.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// When the copy was last up to date: `now` while signed in.
    pub fn read(&self, now: Timestamp) -> Option<Timestamp> {
        match self.signed_in_session {
            Some(_) => Some(now),
            None => self.ended_at,
        }
    }
}
