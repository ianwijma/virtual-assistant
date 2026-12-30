//! Whether the device is signed in now, and whether home has sent everything
//! on that connection. The second says when the copy was last up to date: now
//! when it has, else the time the device store keeps.

use heem_bridge::relay::SessionId;

#[derive(Default)]
pub struct LastUpToDate {
    /// The connection the device is signed in on now.
    signed_in_session: Option<SessionId>,
    /// Home has sent everything it had at the follow of that connection, and
    /// it is stored. From then on the copy follows live.
    is_followed: bool,
}

impl LastUpToDate {
    pub fn signed_in(&mut self, session: SessionId) {
        self.signed_in_session = Some(session);
        self.is_followed = false;
    }

    pub fn followed(&mut self) {
        self.is_followed = self.signed_in_session.is_some();
    }

    /// Events of this connection are missed: the copy follows no longer.
    pub fn missed(&mut self) {
        self.is_followed = false;
    }

    /// A connection ended. True when it was the signed-in one: not for one that
    /// never signed in, or an older one.
    pub fn ended(&mut self, session: SessionId) -> bool {
        let signed_in = self.signed_in_session == Some(session);
        if signed_in {
            *self = Self::default();
        }
        signed_in
    }

    pub fn is_signed_in(&self) -> bool {
        self.signed_in_session.is_some()
    }

    pub fn is_up_to_date(&self) -> bool {
        self.is_followed
    }

    /// The sign-in was forgotten.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
