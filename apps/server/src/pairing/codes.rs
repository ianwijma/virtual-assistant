//! Sign-in codes: six digits per email address, kept in memory.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use heem_core::ports::clock::Clock;
use heem_protocol::signin::RefusedReason;

use crate::identity::secrets::six_digits;

/// How long a code works: 10 minutes.
const VALID_MS: i64 = 10 * 60 * 1000;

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

    /// Make a new code for an address. It replaces an earlier one.
    pub fn issue(&self, email: &str) -> String {
        let code = six_digits();
        self.issued.lock().unwrap().insert(
            email.to_string(),
            IssuedCode {
                code: code.clone(),
                issued_at: self.clock.now().0,
                wrong_tries: 0,
            },
        );
        code
    }

    /// Check a code. A right code is used up. A wrong one counts as a try, and the
    /// fifth wrong try cancels the code.
    pub fn check(&self, email: &str, code: &str) -> Result<(), RefusedReason> {
        let mut issued = self.issued.lock().unwrap();
        let Some(entry) = issued.get_mut(email) else {
            return Err(RefusedReason::Wrong);
        };
        if entry.wrong_tries >= MAX_TRIES {
            return Err(RefusedReason::TooManyTries);
        }
        if self.clock.now().0 - entry.issued_at > VALID_MS {
            issued.remove(email);
            return Err(RefusedReason::Expired);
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
        let code = codes.issue("a@example.org");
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
        let code = codes.issue("a@example.org");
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
        let code = codes.issue("a@example.org");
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
        let fresh = codes.issue("a@example.org");
        assert_eq!(codes.check("a@example.org", &fresh), Ok(()));
    }
}
