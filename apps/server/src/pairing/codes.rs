//! Sign-in codes: six digits per email address, kept in memory.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use heem_core::ports::clock::Clock;
use heem_protocol::signin::RefusedReason;

use crate::identity::secrets::six_digits;

/// How long a code works: 10 minutes.
const VALID_MS: i64 = 10 * 60 * 1000;

/// How many addresses may have a live code at once.
const MAX_ENTRIES: usize = 10_000;

/// How many wrong tries cancel a code.
const MAX_TRIES: u32 = 5;

struct IssuedCode {
    code: String,
    issued_at: i64,
    wrong_tries: u32,
}

/// The sign-in codes that were sent and not used yet. The addresses must
/// already be normalized (see [`crate::identity::normalize_email`]).
pub struct SignInCodes {
    clock: Arc<dyn Clock>,
    issued: Mutex<HashMap<String, IssuedCode>>,
}

impl SignInCodes {
    /// No codes yet.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            issued: Mutex::new(HashMap::new()),
        }
    }

    /// Make a new code for an address. It replaces an earlier one. Every expired
    /// entry (locked ones too) is dropped first. `None` when the map is still full
    /// after that: no code is made.
    pub fn issue(&self, email: &str) -> Option<String> {
        let code = six_digits();
        let now = self.clock.now().0;
        let mut issued = self.issued.lock().unwrap();
        issued.retain(|_, entry| now - entry.issued_at <= VALID_MS);
        if issued.len() >= MAX_ENTRIES && !issued.contains_key(email) {
            return None;
        }
        issued.insert(
            email.to_string(),
            IssuedCode {
                code: code.clone(),
                issued_at: now,
                wrong_tries: 0,
            },
        );
        Some(code)
    }

    /// Check a code. A right code is used up. A wrong one counts as a try, and the
    /// fifth wrong try cancels the code.
    pub fn check(&self, email: &str, code: &str) -> Result<(), RefusedReason> {
        let mut issued = self.issued.lock().unwrap();
        let Some(entry) = issued.get_mut(email) else {
            return Err(RefusedReason::Wrong);
        };
        if self.clock.now().0 - entry.issued_at > VALID_MS {
            issued.remove(email);
            return Err(RefusedReason::Expired);
        }
        if entry.wrong_tries >= MAX_TRIES {
            return Err(RefusedReason::TooManyTries);
        }
        if entry.code == code.trim() {
            issued.remove(email);
            return Ok(());
        }
        entry.wrong_tries += 1;
        if entry.wrong_tries >= MAX_TRIES {
            Err(RefusedReason::TooManyTries)
        } else {
            Err(RefusedReason::Wrong)
        }
    }
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;

    fn codes() -> (Arc<FakeClock>, SignInCodes) {
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        (clock.clone(), SignInCodes::new(clock))
    }

    #[test]
    fn right_code_works_once() {
        let (_, codes) = codes();
        let code = codes.issue("a@example.org").unwrap();
        assert_eq!(codes.check("a@example.org", &code), Ok(()));
        assert_eq!(
            codes.check("a@example.org", &code),
            Err(RefusedReason::Wrong)
        );
        assert_eq!(
            codes.check("b@example.org", "000000"),
            Err(RefusedReason::Wrong)
        );
    }

    #[test]
    fn code_expires_after_ten_minutes() {
        let (clock, codes) = codes();
        let code = codes.issue("a@example.org").unwrap();
        clock.advance(9 * 60 * 1000);
        assert_eq!(codes.check("a@example.org", "x"), Err(RefusedReason::Wrong));
        clock.advance(2 * 60 * 1000);
        assert_eq!(
            codes.check("a@example.org", &code),
            Err(RefusedReason::Expired)
        );
    }

    #[test]
    fn five_wrong_tries_cancel_the_code() {
        let (_, codes) = codes();
        let code = codes.issue("a@example.org").unwrap();
        for _ in 0..4 {
            assert_eq!(codes.check("a@example.org", "x"), Err(RefusedReason::Wrong));
        }
        assert_eq!(
            codes.check("a@example.org", "x"),
            Err(RefusedReason::TooManyTries)
        );
        assert_eq!(
            codes.check("a@example.org", &code),
            Err(RefusedReason::TooManyTries)
        );
        // A new code starts again.
        let fresh = codes.issue("a@example.org").unwrap();
        assert_eq!(codes.check("a@example.org", &fresh), Ok(()));
    }

    #[test]
    fn expired_and_locked_entries_are_swept_on_issue() {
        let (clock, codes) = codes();
        codes.issue("unknown@example.org").unwrap();
        codes.issue("locked@example.org").unwrap();
        for _ in 0..5 {
            let _ = codes.check("locked@example.org", "x");
        }
        assert_eq!(codes.issued.lock().unwrap().len(), 2);
        clock.advance(11 * 60 * 1000);
        codes.issue("new@example.org").unwrap();
        let issued = codes.issued.lock().unwrap();
        assert_eq!(issued.len(), 1);
        assert!(issued.contains_key("new@example.org"));
    }
}
