//! Whether the device is signed in now, which says when the copy was last up
//! to date: now while signed in, else the time the device store keeps.

use heem_bridge::relay::SessionId;

#[derive(Default)]
pub struct LastUpToDate {
    /// The connection the device is signed in on now.
    signed_in_session: Option<SessionId>,
}

impl LastUpToDate {
    pub fn signed_in(&mut self, session: SessionId) {
        self.signed_in_session = Some(session);
    }

    /// A connection ended. True when it was the signed-in one, so its end is the
    /// time to keep: not for one that never signed in, or an older one.
    pub fn ended(&mut self, session: SessionId) -> bool {
        let signed_in = self.signed_in_session == Some(session);
        if signed_in {
            self.signed_in_session = None;
        }
        signed_in
    }

    pub fn is_signed_in(&self) -> bool {
        self.signed_in_session.is_some()
    }

    /// The sign-in was forgotten.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
