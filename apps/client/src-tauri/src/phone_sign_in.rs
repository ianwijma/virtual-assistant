//! Whether a phone goes on without its screens (decision 2206): only one that
//! is signed in, and that the server still knows, has something to listen for.

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the server refused the kept sign-in. Kept in memory, forgotten on
/// restart: a restarted process hears it again at its first connection. The
/// kept sign-in itself stays, for the screens to act on.
#[derive(Default)]
pub struct RefusedSignIn(AtomicBool);

impl RefusedSignIn {
    pub const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    /// The server does not know this phone.
    pub fn refused(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// The server signed this phone in.
    pub fn signed_in(&self) {
        self.0.store(false, Ordering::SeqCst);
    }

    /// Whether the voice service and its relay go on without the screens.
    pub fn listens_without_screens(&self, sign_in_kept: bool) -> bool {
        sign_in_kept && !self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_phone_the_server_knows_goes_on_without_screens() {
        let refusal = RefusedSignIn::new();
        // Before the set-up, or after a sign-out.
        assert!(!refusal.listens_without_screens(false));
        assert!(refusal.listens_without_screens(true));
        // An admin removed it, and it was set up again.
        refusal.refused();
        assert!(!refusal.listens_without_screens(true));
        refusal.signed_in();
        assert!(refusal.listens_without_screens(true));
    }
}
