//! An admin confirms at a household device with a code sent by email, so that
//! the device may remove itself. The messages and their rules are in
//! `heem_protocol::admin_confirmation`.
//!
//! Kept in memory, forgotten on restart: per household device at most one asked
//! code, the wrong tries and the block. A restart only means asking for a new
//! code. A confirmation lives in its connection's session. These codes have
//! nothing to do with the sign-in codes.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::admin_confirmation::AdminConfirmationRefusedReason;
use heem_protocol::ids::DeviceId;
use heem_protocol::people::Role;
use sha2::{Digest, Sha256};

use crate::bootstrap::AppState;
use crate::identity::secrets::six_digits;
use crate::identity::{Identity, normalize_email};
use crate::mail::{MailAccount, MailError, send_confirmation_code};

/// How long a confirmation holds, in seconds.
pub(super) const VALID_FOR_SECONDS: u32 = 5 * 60;

/// How many wrong tries block a device.
const MAX_WRONG_TRIES: usize = 5;

/// How long a code works.
const CODE_VALID_MS: u64 = 10 * 60 * 1000;

/// How long a block lasts, and how long a wrong try counts: the life of a code.
const BLOCK_MS: u64 = CODE_VALID_MS;

/// An admin confirmed on this connection: for which device, and until when.
pub(super) struct Confirmation {
    device: DeviceId,
    /// On the clock's monotonic time.
    end_ms: u64,
}

impl Confirmation {
    /// A confirmation that starts now.
    pub(super) fn new(device: DeviceId, clock: &dyn Clock) -> Self {
        let end_ms = clock.monotonic_ms() + u64::from(VALID_FOR_SECONDS) * 1000;
        Self { device, end_ms }
    }

    /// Whether it still holds for this device.
    pub(super) fn holds(&self, device: &DeviceId, clock: &dyn Clock) -> bool {
        self.device == *device && clock.monotonic_ms() < self.end_ms
    }
}

/// The code a device asked for.
struct AskedCode {
    /// Normalized.
    email: String,
    code_hash: [u8; 32],
    /// On the clock's monotonic time.
    end_ms: u64,
    /// Whether the task that mails it still runs.
    being_sent: bool,
    /// Names this issuance, so an older task never touches a newer code.
    number: u64,
}

/// What is kept of one device.
#[derive(Default)]
struct DeviceEntry {
    asked: Option<AskedCode>,
    /// When each wrong try that may still count was made.
    wrong_at_ms: Vec<u64>,
    blocked_until_ms: Option<u64>,
}

#[derive(Default)]
struct Kept {
    devices: HashMap<DeviceId, DeviceEntry>,
    last_number: u64,
}

/// The confirmation codes and wrong tries per device, across connections.
pub struct ConfirmationCodes {
    clock: Arc<dyn Clock>,
    kept: Mutex<Kept>,
}

/// A new code on its way. Dropping it ends the "being sent" mark, however the
/// task that holds it ends.
pub(super) struct Mailing {
    codes: Arc<ConfirmationCodes>,
    device: DeviceId,
    number: u64,
    email: String,
    code: String,
}

impl Mailing {
    /// The mail failed: drop this issuance, and no newer one.
    fn failed(&self) {
        let mut kept = self.codes.kept();
        if let Some(entry) = kept.devices.get_mut(&self.device)
            && entry
                .asked
                .as_ref()
                .is_some_and(|asked| asked.number == self.number)
        {
            entry.asked = None;
        }
    }
}

impl Drop for Mailing {
    fn drop(&mut self) {
        let mut kept = self.codes.kept();
        if let Some(asked) = kept
            .devices
            .get_mut(&self.device)
            .and_then(|entry| entry.asked.as_mut())
            && asked.number == self.number
        {
            asked.being_sent = false;
        }
    }
}

fn hash_code(code: &str) -> [u8; 32] {
    Sha256::digest(code.trim().as_bytes()).into()
}

/// Compare two hashes in the same time wherever they differ.
fn same_hash(left: &[u8; 32], right: &[u8; 32]) -> bool {
    let difference = left
        .iter()
        .zip(right)
        .fold(0u8, |difference, (l, r)| difference | (l ^ r));
    std::hint::black_box(difference) == 0
}

impl ConfirmationCodes {
    /// No device has asked or tried yet.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            kept: Mutex::default(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the device may not try now.
    pub(super) fn is_blocked(&self, device: &DeviceId) -> bool {
        let now = self.clock.monotonic_ms();
        self.kept()
            .devices
            .get(device)
            .and_then(|entry| entry.blocked_until_ms)
            .is_some_and(|until| now < until)
    }

    /// Keep a new code for the device, replacing its old one. `None` when the
    /// code for this address is still being sent: that one stays. The work is
    /// the same for every address.
    pub(super) fn ask(self: &Arc<Self>, device: &DeviceId, email: &str) -> Option<Mailing> {
        let email = normalize_email(email);
        let code = six_digits();
        let code_hash = hash_code(&code);
        let end_ms = self.clock.monotonic_ms() + CODE_VALID_MS;
        let mut kept = self.kept();
        let number = kept.last_number + 1;
        let entry = kept.devices.entry(device.clone()).or_default();
        if entry
            .asked
            .as_ref()
            .is_some_and(|asked| asked.being_sent && asked.email == email)
        {
            return None;
        }
        entry.asked = Some(AskedCode {
            email: email.clone(),
            code_hash,
            end_ms,
            being_sent: true,
            number,
        });
        kept.last_number = number;
        Some(Mailing {
            codes: self.clone(),
            device: device.clone(),
            number,
            email,
            code,
        })
    }

    /// Try a code. It is right when it is this device's kept code for the
    /// address, has not run out and `is_admin` holds: then it is used up and the
    /// tries are cleared. Anything else counts one wrong try.
    fn try_code(
        &self,
        device: &DeviceId,
        email: &str,
        code: &str,
        is_admin: bool,
    ) -> Result<(), AdminConfirmationRefusedReason> {
        let code_hash = hash_code(code);
        let now = self.clock.monotonic_ms();
        let mut kept = self.kept();
        let entry = kept.devices.entry(device.clone()).or_default();
        let matches = entry.asked.as_ref().is_some_and(|asked| {
            (asked.email == email) & same_hash(&asked.code_hash, &code_hash) & (now < asked.end_ms)
        });
        if matches && is_admin {
            kept.devices.remove(device);
            return Ok(());
        }
        entry
            .wrong_at_ms
            .retain(|at| now.saturating_sub(*at) <= BLOCK_MS);
        entry.wrong_at_ms.push(now);
        if entry.wrong_at_ms.len() < MAX_WRONG_TRIES {
            return Err(AdminConfirmationRefusedReason::Wrong);
        }
        // After the block the count starts again.
        entry.wrong_at_ms.clear();
        entry.blocked_until_ms = Some(now + BLOCK_MS);
        Err(AdminConfirmationRefusedReason::TooManyTries)
    }

    /// Forget everything of a device.
    pub(super) fn forget(&self, device: &DeviceId) {
        self.kept().devices.remove(device);
    }
}

/// Whether the address is that of an admin who is not removed.
fn is_admin(identity: &Identity, email: &str) -> Result<bool, PortError> {
    Ok(identity
        .person_by_email(email)?
        .is_some_and(|person| !person.removed && person.role == Role::Admin))
}

/// What may be logged of a mail error: its text can hold an address.
fn category(error: &MailError) -> &'static str {
    match error {
        MailError::Address(_) => "address",
        MailError::Message(_) => "message",
        MailError::Server(_) => "server",
    }
}

/// Mail the code when its address is an admin's. All of it happens in a task of
/// its own, so the caller's answer and its timing tell nothing about the
/// address. For any other address the kept code never reaches anyone.
pub(super) fn mail_code(state: &AppState, mailing: Mailing) {
    let state = state.clone();
    tokio::spawn(async move {
        match is_admin(&state.identity, &mailing.email) {
            Ok(true) => {}
            Ok(false) => return,
            Err(_) => {
                tracing::warn!(
                    "a confirmation code could not be mailed: the address could not be looked up"
                );
                mailing.failed();
                return;
            }
        }
        let Some(account) = MailAccount::load(&state.vault).ok().flatten() else {
            tracing::warn!("a confirmation code could not be mailed: no mail account");
            mailing.failed();
            return;
        };
        if let Err(error) = send_confirmation_code(&account, &mailing.email, &mailing.code).await {
            tracing::warn!(
                category = category(&error),
                "a confirmation code could not be mailed"
            );
            mailing.failed();
        }
    });
}

/// Check the code a device gives. Call it with the write lock held, so that the
/// person's role is that of this moment and no two tries pass the block at once.
///
/// The role is looked up for every address, so the timing does not tell who is
/// an admin.
pub(super) fn check_code(
    state: &AppState,
    device: &DeviceId,
    email: &str,
    code: &str,
) -> Result<Result<(), AdminConfirmationRefusedReason>, PortError> {
    let codes = &state.confirmation_codes;
    if codes.is_blocked(device) {
        return Ok(Err(AdminConfirmationRefusedReason::TooManyTries));
    }
    let email = normalize_email(email);
    let is_admin = is_admin(&state.identity, &email)?;
    Ok(codes.try_code(device, &email, code, is_admin))
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;

    fn tablet() -> DeviceId {
        DeviceId("tablet".to_string())
    }

    #[test]
    fn a_confirmation_ends_after_five_minutes() {
        let clock = FakeClock::new(Timestamp(1_000));
        let confirmation = Confirmation::new(tablet(), &clock);
        clock.advance(5 * 60 * 1000 - 1);
        assert!(confirmation.holds(&tablet(), &clock));
        clock.advance(1);
        assert!(!confirmation.holds(&tablet(), &clock));
    }

    const ADMIN: &str = "admin@example.org";

    fn codes() -> (Arc<FakeClock>, Arc<ConfirmationCodes>) {
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        (clock.clone(), Arc::new(ConfirmationCodes::new(clock)))
    }

    #[test]
    fn a_block_ends_after_ten_minutes() {
        let (clock, codes) = codes();
        let wrong = || codes.try_code(&tablet(), ADMIN, "x", true);
        for _ in 0..4 {
            assert_eq!(wrong(), Err(AdminConfirmationRefusedReason::Wrong));
        }
        assert_eq!(wrong(), Err(AdminConfirmationRefusedReason::TooManyTries));
        clock.advance(10 * 60 * 1000 - 1);
        assert!(codes.is_blocked(&tablet()));
        clock.advance(1);
        assert!(!codes.is_blocked(&tablet()));
        // The count starts again.
        assert_eq!(wrong(), Err(AdminConfirmationRefusedReason::Wrong));
    }

    #[test]
    fn a_code_runs_out_after_ten_minutes() {
        let (clock, codes) = codes();
        for (wait_ms, right) in [(10 * 60 * 1000 - 1, true), (10 * 60 * 1000, false)] {
            let mailing = codes.ask(&tablet(), ADMIN).unwrap();
            clock.advance(wait_ms);
            let tried = codes.try_code(&tablet(), ADMIN, &mailing.code, true);
            assert_eq!(tried.is_ok(), right);
        }
    }

    #[test]
    fn a_second_request_makes_no_new_code_while_the_first_is_being_sent() {
        let (_, codes) = codes();
        let first = codes.ask(&tablet(), ADMIN).unwrap();
        assert!(codes.ask(&tablet(), " Admin@Example.org ").is_none());
        let code = first.code.clone();
        drop(first);
        assert!(codes.try_code(&tablet(), ADMIN, &code, true).is_ok());

        // Once sent, a new code replaces it, and a late failure of an older
        // mail leaves the newer code.
        let older = codes.ask(&tablet(), ADMIN).unwrap();
        let newer = codes.ask(&tablet(), "other@example.org").unwrap();
        older.failed();
        let tried = codes.try_code(&tablet(), "other@example.org", &newer.code, true);
        assert!(tried.is_ok());
    }
}
