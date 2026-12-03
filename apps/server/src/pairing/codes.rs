//! Sign-in codes: six digits per email address, kept in memory. Only codes that
//! were really mailed to an address are stored. Why a device is refused is the
//! connection's business, not the store's.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use heem_core::ports::clock::Clock;

use crate::identity::secrets::six_digits;

/// How long a code works: 10 minutes.
pub const VALID_MS: i64 = 10 * 60 * 1000;

/// How many addresses may have a live code at once.
const MAX_ENTRIES: usize = 10_000;

/// How many wrong tries lock a code.
const MAX_TRIES: u32 = 5;

/// The longest address that is stored (the limit of an email address).
const MAX_ADDRESS_LEN: usize = 254;

struct IssuedCode {
    code: String,
    /// Which issuance this is, unique over the store's life.
    number: u64,
    issued_at: i64,
    wrong_tries: u32,
}

/// The sign-in codes that were sent and not used yet. The addresses must
/// already be normalized (see [`crate::identity::normalize_email`]).
pub struct SignInCodes {
    clock: Arc<dyn Clock>,
    issued: Mutex<HashMap<String, IssuedCode>>,
    next_number: AtomicU64,
}

impl SignInCodes {
    /// No codes yet.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            issued: Mutex::new(HashMap::new()),
            next_number: AtomicU64::new(0),
        }
    }

    /// [`Self::issue_numbered`] without the issuance number, for tests.
    #[cfg(test)]
    pub fn issue(&self, email: &str) -> Option<String> {
        self.issue_numbered(email).map(|(code, _)| code)
    }

    /// Make a new code for an address. It replaces an earlier one. Every expired
    /// entry (locked ones too) is dropped first. `None` when the map is still full
    /// after that, or the address is too long: no code is made. The number names
    /// this issuance, for [`Self::forget_code`].
    pub fn issue_numbered(&self, email: &str) -> Option<(String, u64)> {
        if email.len() > MAX_ADDRESS_LEN {
            return None;
        }
        let now = self.clock.now().0;
        let mut issued = self.issued.lock().unwrap();
        issued.retain(|_, entry| now - entry.issued_at <= VALID_MS);
        if issued.len() >= MAX_ENTRIES && !issued.contains_key(email) {
            return None;
        }
        let code = six_digits();
        let number = self.next_number.fetch_add(1, Ordering::Relaxed);
        issued.insert(
            email.to_string(),
            IssuedCode {
                code: code.clone(),
                number,
                issued_at: now,
                wrong_tries: 0,
            },
        );
        Some((code, number))
    }

    /// Drop the code of an address, so an old one cannot be used.
    pub fn forget(&self, email: &str) {
        self.issued.lock().unwrap().remove(email);
    }

    /// Drop one issuance only: the code of the address is removed when it is still
    /// this issuance, so a newer code issued meanwhile stays, even with the same digits.
    pub fn forget_code(&self, email: &str, number: u64) {
        let mut issued = self.issued.lock().unwrap();
        if issued
            .get(email)
            .is_some_and(|entry| entry.number == number)
        {
            issued.remove(email);
        }
    }

    /// Check a code. `true` for a right one, which is used up. A wrong one counts
    /// as a try, and the fifth wrong try locks the entry until it expires.
    pub fn check(&self, email: &str, code: &str) -> bool {
        let now = self.clock.now().0;
        let mut issued = self.issued.lock().unwrap();
        let Some(entry) = issued.get_mut(email) else {
            return false;
        };
        if now - entry.issued_at > VALID_MS {
            issued.remove(email);
            return false;
        }
        if entry.wrong_tries >= MAX_TRIES {
            return false;
        }
        if entry.code == code.trim() {
            issued.remove(email);
            return true;
        }
        entry.wrong_tries += 1;
        false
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
        assert!(codes.check("a@example.org", &code));
        assert!(!codes.check("a@example.org", &code));
        assert!(!codes.check("b@example.org", "000000"));
    }

    #[test]
    fn code_expires_after_ten_minutes() {
        let (clock, codes) = codes();
        let code = codes.issue("a@example.org").unwrap();
        clock.advance(11 * 60 * 1000);
        assert!(!codes.check("a@example.org", &code));
    }

    #[test]
    fn five_wrong_tries_lock_the_code() {
        let (_, codes) = codes();
        let code = codes.issue("a@example.org").unwrap();
        for _ in 0..5 {
            assert!(!codes.check("a@example.org", "x"));
        }
        assert!(!codes.check("a@example.org", &code));
        // A new code starts again.
        let fresh = codes.issue("a@example.org").unwrap();
        assert!(codes.check("a@example.org", &fresh));
    }

    #[test]
    fn expired_and_locked_entries_are_swept_on_issue() {
        let (clock, codes) = codes();
        codes.issue("old@example.org").unwrap();
        codes.issue("locked@example.org").unwrap();
        for _ in 0..5 {
            codes.check("locked@example.org", "x");
        }
        assert_eq!(codes.issued.lock().unwrap().len(), 2);
        clock.advance(11 * 60 * 1000);
        codes.issue("new@example.org").unwrap();
        let issued = codes.issued.lock().unwrap();
        assert_eq!(issued.len(), 1);
        assert!(issued.contains_key("new@example.org"));
    }

    #[test]
    fn a_full_map_makes_no_new_code() {
        let (_, codes) = codes();
        for number in 0..MAX_ENTRIES {
            codes.issue(&format!("u{number}@example.org")).unwrap();
        }
        assert!(codes.issue("one-more@example.org").is_none());
        // An address that has a code can still get a new one.
        assert!(codes.issue("u0@example.org").is_some());
    }

    #[test]
    fn forget_code_keeps_a_newer_issuance() {
        let (_, codes) = codes();
        let (_, first) = codes.issue_numbered("a@example.org").unwrap();
        let (newer, second) = codes.issue_numbered("a@example.org").unwrap();
        codes.forget_code("a@example.org", first);
        assert!(codes.check("a@example.org", &newer));
        let (_, third) = codes.issue_numbered("a@example.org").unwrap();
        assert_ne!(second, third);
        codes.forget_code("a@example.org", third);
        assert!(codes.issued.lock().unwrap().is_empty());
    }

    #[test]
    fn forget_drops_the_code() {
        let (_, codes) = codes();
        let code = codes.issue("a@example.org").unwrap();
        codes.forget("a@example.org");
        assert!(!codes.check("a@example.org", &code));
    }

    #[test]
    fn address_over_254_characters_is_not_stored() {
        let (_, codes) = codes();
        let long = format!("{}@example.org", "a".repeat(250));
        assert!(codes.issue(&long).is_none());
        assert!(codes.issued.lock().unwrap().is_empty());
    }
}
