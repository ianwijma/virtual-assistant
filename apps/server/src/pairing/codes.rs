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

/// The longest address that is stored (the limit of an email address).
const MAX_ADDRESS_LEN: usize = 254;

struct IssuedCode {
    code: String,
    issued_at: i64,
    wrong_tries: u32,
}

type Pool = HashMap<String, IssuedCode>;

/// The two pools: codes for known addresses, and never-mailed codes for unknown
/// ones. Separate, so unknown addresses can never take a slot from a known one.
#[derive(Default)]
struct Pools {
    real: Pool,
    placeholders: Pool,
}

/// The sign-in codes that were sent and not used yet. The addresses must
/// already be normalized (see [`crate::identity::normalize_email`]).
pub struct SignInCodes {
    clock: Arc<dyn Clock>,
    issued: Mutex<Pools>,
}

impl SignInCodes {
    /// No codes yet.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            issued: Mutex::new(Pools::default()),
        }
    }

    /// Make a new code for an address. It replaces an earlier one. Every expired
    /// entry (locked ones too) is dropped first. `None` when the pool is still full
    /// after that, or the address is too long: no code is made.
    pub fn issue(&self, email: &str) -> Option<String> {
        let now = self.clock.now().0;
        let mut pools = self.issued.lock().unwrap();
        pools.placeholders.remove(email);
        insert(&mut pools.real, email, now)
    }

    /// Make a placeholder code for an unknown address, in the separate pool. It
    /// is never mailed. When the pool is full or the address too long, nothing is
    /// stored; `check` answers the same either way.
    pub fn issue_unknown(&self, email: &str) {
        let now = self.clock.now().0;
        let mut pools = self.issued.lock().unwrap();
        insert(&mut pools.placeholders, email, now);
    }

    /// Check a code. A right code is used up. A wrong one counts as a try, and the
    /// fifth wrong try cancels the code.
    pub fn check(&self, email: &str, code: &str) -> Result<(), RefusedReason> {
        let now = self.clock.now().0;
        let mut pools = self.issued.lock().unwrap();
        let placeholder = !pools.real.contains_key(email);
        let pool = if placeholder {
            &mut pools.placeholders
        } else {
            &mut pools.real
        };
        let Some(entry) = pool.get_mut(email) else {
            return Err(RefusedReason::Wrong);
        };
        if now - entry.issued_at > VALID_MS {
            pool.remove(email);
            return Err(RefusedReason::Expired);
        }
        if entry.wrong_tries >= MAX_TRIES {
            return Err(RefusedReason::TooManyTries);
        }
        // A placeholder was never mailed: even its digits never give success.
        if !placeholder && entry.code == code.trim() {
            pool.remove(email);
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

/// Sweep the expired entries of a pool, then store a new code for an address.
fn insert(pool: &mut Pool, email: &str, now: i64) -> Option<String> {
    if email.len() > MAX_ADDRESS_LEN {
        return None;
    }
    pool.retain(|_, entry| now - entry.issued_at <= VALID_MS);
    if pool.len() >= MAX_ENTRIES && !pool.contains_key(email) {
        return None;
    }
    let code = six_digits();
    pool.insert(
        email.to_string(),
        IssuedCode {
            code: code.clone(),
            issued_at: now,
            wrong_tries: 0,
        },
    );
    Some(code)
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
        codes.issue("old@example.org").unwrap();
        codes.issue("locked@example.org").unwrap();
        for _ in 0..5 {
            let _ = codes.check("locked@example.org", "x");
        }
        assert_eq!(codes.issued.lock().unwrap().real.len(), 2);
        clock.advance(11 * 60 * 1000);
        codes.issue("new@example.org").unwrap();
        let pools = codes.issued.lock().unwrap();
        assert_eq!(pools.real.len(), 1);
        assert!(pools.real.contains_key("new@example.org"));
    }

    #[test]
    fn full_placeholder_pool_does_not_block_a_known_address() {
        let (_, codes) = codes();
        for number in 0..MAX_ENTRIES {
            codes.issue_unknown(&format!("u{number}@example.org"));
        }
        codes.issue_unknown("one-more@example.org");
        assert_eq!(codes.issued.lock().unwrap().placeholders.len(), MAX_ENTRIES);
        let code = codes.issue("known@example.org").unwrap();
        assert_eq!(codes.check("known@example.org", &code), Ok(()));
        // An address that was not stored answers like any unknown one.
        assert_eq!(
            codes.check("one-more@example.org", "000000"),
            Err(RefusedReason::Wrong)
        );
    }

    #[test]
    fn placeholder_code_is_never_accepted() {
        let (_, codes) = codes();
        codes.issue_unknown("u@example.org");
        let digits = codes.issued.lock().unwrap().placeholders["u@example.org"]
            .code
            .clone();
        assert_eq!(
            codes.check("u@example.org", &digits),
            Err(RefusedReason::Wrong)
        );
        // The refused right digits counted as tries.
        for _ in 0..3 {
            assert_eq!(
                codes.check("u@example.org", &digits),
                Err(RefusedReason::Wrong)
            );
        }
        assert_eq!(
            codes.check("u@example.org", &digits),
            Err(RefusedReason::TooManyTries)
        );
    }

    #[test]
    fn issuing_a_real_code_removes_the_placeholder() {
        let (_, codes) = codes();
        codes.issue_unknown("u@example.org");
        let code = codes.issue("u@example.org").unwrap();
        assert!(codes.issued.lock().unwrap().placeholders.is_empty());
        assert_eq!(codes.check("u@example.org", &code), Ok(()));
    }

    #[test]
    fn address_over_254_characters_is_not_stored() {
        let (_, codes) = codes();
        let long = format!("{}@example.org", "a".repeat(250));
        assert!(codes.issue(&long).is_none());
        codes.issue_unknown(&long);
        let pools = codes.issued.lock().unwrap();
        assert!(pools.real.is_empty() && pools.placeholders.is_empty());
    }
}
