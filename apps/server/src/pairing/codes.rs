//! Sign-in codes: six digits per email address, kept in the `sign_in_codes`
//! table until used or past their time, so a restart loses none. Only codes
//! that were really mailed to an address are stored. Why a device is refused
//! is the connection's business, not the store's.

use std::sync::Arc;

use heem_core::ports::clock::Clock;
use rusqlite::params;

use crate::db::Database;
use crate::identity::secrets::six_digits;

/// How long a code works: 10 minutes.
pub const VALID_MS: i64 = 10 * 60 * 1000;

/// How many addresses may have a live code at once.
const MAX_ENTRIES: usize = 10_000;

/// How many wrong tries lock a code.
const MAX_TRIES: u32 = 5;

/// The longest address that is stored (the limit of an email address).
const MAX_ADDRESS_LEN: usize = 254;

/// The source of a code that was sent by mail.
pub const EMAILED: &str = "emailed";

/// The source of a code an admin made for an address, without a mail.
pub const ADMIN_ISSUED: &str = "admin_issued";

/// The source of a code a signed-in device made for its own person.
pub const FROM_DEVICE: &str = "from_device";

/// The sign-in codes that were sent and not used yet. The addresses must
/// already be normalized (see [`crate::identity::normalize_email`]).
pub struct SignInCodes {
    db: Database,
    clock: Arc<dyn Clock>,
}

impl SignInCodes {
    /// Codes on top of the database.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    /// [`Self::issue_numbered`] without the issuance number, for tests.
    #[cfg(test)]
    pub fn issue(&self, email: &str) -> Option<String> {
        self.issue_numbered(email, EMAILED).map(|(code, _)| code)
    }

    /// Make a new code for an address. It replaces a pending one of any source. Every expired entry (locked ones too) is dropped first. `None`
    /// when the table is still full after that, or the address is too long: no
    /// code is made. The number names this issuance, for [`Self::forget_code`].
    pub fn issue_numbered(&self, email: &str, source: &str) -> Option<(String, u64)> {
        if email.len() > MAX_ADDRESS_LEN {
            return None;
        }
        let now = self.clock.now().0;
        let result = self.db.with(|c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM sign_in_codes WHERE valid_until < ?1", [now])?;
            let addresses: i64 = tx.query_row(
                "SELECT count(DISTINCT email) FROM sign_in_codes",
                [],
                |row| row.get(0),
            )?;
            let has_row: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM sign_in_codes WHERE email = ?1)",
                [email],
                |row| row.get(0),
            )?;
            if addresses as usize >= MAX_ENTRIES && !has_row {
                return Ok(None);
            }
            tx.execute("DELETE FROM sign_in_codes WHERE email = ?1", [email])?;
            let code = six_digits();
            tx.execute(
                "INSERT INTO sign_in_codes
                     (email, sign_in_code, sign_in_code_source, wrong_tries, issued_at, valid_until)
                 VALUES (?1, ?2, ?3, 0, ?4, ?5)",
                params![email, code, source, now, now + VALID_MS],
            )?;
            let number = tx.last_insert_rowid() as u64;
            tx.commit()?;
            Ok(Some((code, number)))
        });
        match result {
            Ok(issued) => issued,
            Err(error) => {
                tracing::warn!(%error, "could not store a sign-in code");
                None
            }
        }
    }

    /// Drop the code of an address, so an old one cannot be used.
    pub fn forget(&self, email: &str) {
        let result = self.db.with(|c| {
            c.execute(
                "DELETE FROM sign_in_codes WHERE email = ?1 AND sign_in_code_source = ?2",
                params![email, EMAILED],
            )
        });
        if let Err(error) = result {
            tracing::warn!(%error, "could not drop a sign-in code");
        }
    }

    /// Drop one issuance only: the code of the address is removed when it is still
    /// this issuance, so a newer code issued meanwhile stays, even with the same digits.
    pub fn forget_code(&self, email: &str, number: u64) {
        let result = self.db.with(|c| {
            c.execute(
                "DELETE FROM sign_in_codes WHERE email = ?1 AND sign_in_code_id = ?2",
                params![email, number as i64],
            )
        });
        if let Err(error) = result {
            tracing::warn!(%error, "could not drop a sign-in code");
        }
    }

    /// Check a code. `true` for a right one, which is used up. A wrong one counts
    /// as a try, and the fifth wrong try locks the entry until it expires.
    pub fn check(&self, email: &str, code: &str) -> bool {
        let now = self.clock.now().0;
        let code = code.trim();
        let result = self.db.with(|c| {
            let tx = c.transaction()?;
            tx.execute(
                "DELETE FROM sign_in_codes WHERE email = ?1 AND valid_until < ?2",
                params![email, now],
            )?;
            let matching: Option<i64> = {
                let mut statement = tx.prepare(
                    "SELECT sign_in_code_id, sign_in_code FROM sign_in_codes
                     WHERE email = ?1 AND wrong_tries < ?2",
                )?;
                let rows = statement
                    .query_map(params![email, MAX_TRIES], |row| {
                        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows.into_iter()
                    .find(|(_, stored)| stored == code)
                    .map(|(id, _)| id)
            };
            let right = if let Some(id) = matching {
                tx.execute("DELETE FROM sign_in_codes WHERE sign_in_code_id = ?1", [id])?;
                true
            } else {
                tx.execute(
                    "UPDATE sign_in_codes SET wrong_tries = wrong_tries + 1
                     WHERE email = ?1 AND wrong_tries < ?2",
                    params![email, MAX_TRIES],
                )?;
                false
            };
            tx.commit()?;
            Ok(right)
        });
        match result {
            Ok(right) => right,
            Err(error) => {
                tracing::warn!(%error, "could not check a sign-in code");
                false
            }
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
        (
            clock.clone(),
            SignInCodes::new(Database::open_in_memory().unwrap(), clock),
        )
    }

    /// How many rows the table holds, for the address or for all.
    fn rows(codes: &SignInCodes, email: Option<&str>) -> i64 {
        codes
            .db
            .with(|c| match email {
                Some(email) => c.query_row(
                    "SELECT count(*) FROM sign_in_codes WHERE email = ?1",
                    [email],
                    |row| row.get(0),
                ),
                None => c.query_row("SELECT count(*) FROM sign_in_codes", [], |row| row.get(0)),
            })
            .unwrap()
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
        assert_eq!(rows(&codes, None), 2);
        clock.advance(11 * 60 * 1000);
        codes.issue("new@example.org").unwrap();
        assert_eq!(rows(&codes, None), 1);
        assert_eq!(rows(&codes, Some("new@example.org")), 1);
    }

    #[test]
    fn a_full_map_makes_no_new_code() {
        let (_, codes) = codes();
        codes
            .db
            .with(|c| {
                let tx = c.transaction()?;
                for number in 0..MAX_ENTRIES {
                    tx.execute(
                        "INSERT INTO sign_in_codes
                             (email, sign_in_code, sign_in_code_source, issued_at, valid_until)
                         VALUES (?1, '123456', ?2, 1000, ?3)",
                        params![format!("u{number}@example.org"), EMAILED, 1_000 + VALID_MS],
                    )?;
                }
                tx.commit()
            })
            .unwrap();
        assert!(codes.issue("one-more@example.org").is_none());
        // An address that has a code can still get a new one.
        assert!(codes.issue("u0@example.org").is_some());
    }

    #[test]
    fn forget_code_keeps_a_newer_issuance() {
        let (_, codes) = codes();
        let (_, first) = codes.issue_numbered("a@example.org", EMAILED).unwrap();
        let (newer, second) = codes.issue_numbered("a@example.org", EMAILED).unwrap();
        codes.forget_code("a@example.org", first);
        assert!(codes.check("a@example.org", &newer));
        let (_, third) = codes.issue_numbered("a@example.org", EMAILED).unwrap();
        assert_ne!(second, third);
        codes.forget_code("a@example.org", third);
        assert_eq!(rows(&codes, None), 0);
    }

    #[test]
    fn a_new_code_replaces_a_pending_one_of_another_source() {
        let (_, codes) = codes();
        let (old, _) = codes.issue_numbered("a@example.org", EMAILED).unwrap();
        let (new, _) = codes.issue_numbered("a@example.org", ADMIN_ISSUED).unwrap();
        assert_eq!(rows(&codes, None), 1);
        if old != new {
            assert!(!codes.check("a@example.org", &old));
        }
        assert!(codes.check("a@example.org", &new));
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
        assert_eq!(rows(&codes, None), 0);
    }

    #[test]
    fn a_code_survives_reopening_the_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("heem.db");
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let (a_code, b_code) = {
            let codes = SignInCodes::new(Database::open(&path).unwrap(), clock.clone());
            (
                codes.issue("a@example.org").unwrap(),
                codes.issue("b@example.org").unwrap(),
            )
        };
        let codes = SignInCodes::new(Database::open(&path).unwrap(), clock.clone());
        assert!(codes.check("a@example.org", &a_code));
        assert!(!codes.check("a@example.org", &a_code));
        clock.advance(11 * 60 * 1000);
        assert!(!codes.check("b@example.org", &b_code));
    }
}
