//! An admin confirms at a household device with a code sent by email, so that
//! the device may remove itself and save its own accent. The messages and their
//! rules are in `heem_protocol::admin_confirmation`.
//!
//! Kept in memory, forgotten on restart: per household device at most one asked
//! code, the time of the last mailing, the wrong tries and the block. A restart
//! only means asking for a new code. A confirmation lives in its connection's
//! session. These codes have nothing to do with the sign-in codes.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::admin_confirmation::AdminConfirmationRefusedReason;
use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::people::Role;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::task::JoinSet;

use crate::bootstrap::AppState;
use crate::identity::secrets::six_digits;
use crate::identity::{Identity, Person};
use crate::mail::{MailAccount, MailError, send_confirmation_code};

/// How long a confirmation holds, in seconds.
pub(super) const VALID_FOR_SECONDS: u32 = 5 * 60;

/// How many wrong tries block a device.
const MAX_WRONG_TRIES: usize = 5;

/// How long a code works.
const CODE_VALID_MS: u64 = 10 * 60 * 1000;

/// How long a block lasts, and how long a wrong try counts: the life of a code.
const BLOCK_MS: u64 = CODE_VALID_MS;

/// A device gets at most one mailing in this time while its code works. A mail
/// that takes longer has failed.
const MAILING_GAP_MS: u64 = 60 * 1000;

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
    /// The admins it was mailed to.
    admins: Vec<PersonId>,
    code_hash: [u8; 32],
    /// On the clock's monotonic time.
    end_ms: u64,
}

impl AskedCode {
    /// Whether everyone it was mailed to is among the admins of this moment.
    fn all_among(&self, admins: &[Person]) -> bool {
        self.admins
            .iter()
            .all(|id| admins.iter().any(|admin| admin.id == *id))
    }
}

/// The last mailing of a device.
struct LastMailing {
    /// On the clock's monotonic time.
    at_ms: u64,
    /// Names this issuance, so an older task never touches a newer code.
    number: u64,
}

impl LastMailing {
    /// Whether it still holds off the next one.
    fn is_recent(&self, now: u64) -> bool {
        now.saturating_sub(self.at_ms) < MAILING_GAP_MS
    }
}

/// What is kept of one device.
#[derive(Default)]
struct DeviceEntry {
    asked: Option<AskedCode>,
    last_mailing: Option<LastMailing>,
    /// When each wrong try that may still count was made.
    wrong_at_ms: Vec<u64>,
    blocked_until_ms: Option<u64>,
}

impl DeviceEntry {
    /// Whether anything of it still matters.
    fn holds_something(&self, now: u64) -> bool {
        self.asked.as_ref().is_some_and(|asked| now < asked.end_ms)
            || self
                .last_mailing
                .as_ref()
                .is_some_and(|mailing| mailing.is_recent(now))
            || self
                .wrong_at_ms
                .iter()
                .any(|at| now.saturating_sub(*at) <= BLOCK_MS)
            || self.blocked_until_ms.is_some_and(|until| now < until)
    }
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

/// A new code to be mailed.
struct Mailing {
    codes: Arc<ConfirmationCodes>,
    device: DeviceId,
    number: u64,
    addresses: Vec<String>,
    code: String,
}

impl Mailing {
    /// No mail went out: drop this issuance, and no newer one. The device may
    /// ask again at once.
    fn failed(&self) {
        let mut kept = self.codes.kept();
        if let Some(entry) = kept.devices.get_mut(&self.device)
            && entry
                .last_mailing
                .as_ref()
                .is_some_and(|mailing| mailing.number == self.number)
        {
            entry.asked = None;
            entry.last_mailing = None;
        }
    }
}

fn hash_code(code: &str) -> [u8; 32] {
    Sha256::digest(code.trim().as_bytes()).into()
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

    /// Keep a new code for the device and these admins, replacing its old one.
    /// `None` when the device had a mailing a moment ago and its code still
    /// works: then nothing changes. A code that was used, or that died with the
    /// role of one of its admins, does not hold off a new one.
    /// Adding a code also drops the devices that hold nothing any more.
    fn ask(self: &Arc<Self>, device: &DeviceId, admins: Vec<Person>) -> Option<Mailing> {
        let code = six_digits();
        let now = self.clock.monotonic_ms();
        let mut kept = self.kept();
        let number = kept.last_number + 1;
        let entry = kept.devices.entry(device.clone()).or_default();
        let code_works = entry
            .asked
            .as_ref()
            .is_some_and(|asked| now < asked.end_ms && asked.all_among(&admins));
        if code_works
            && entry
                .last_mailing
                .as_ref()
                .is_some_and(|mailing| mailing.is_recent(now))
        {
            return None;
        }
        let (ids, addresses) = admins
            .into_iter()
            .map(|admin| (admin.id, admin.email))
            .unzip();
        entry.asked = Some(AskedCode {
            admins: ids,
            code_hash: hash_code(&code),
            end_ms: now + CODE_VALID_MS,
        });
        entry.last_mailing = Some(LastMailing { at_ms: now, number });
        kept.last_number = number;
        kept.devices.retain(|_, entry| entry.holds_something(now));
        Some(Mailing {
            codes: self.clone(),
            device: device.clone(),
            number,
            addresses,
            code,
        })
    }

    /// Try a code. It is right when it is this device's kept code, has not run
    /// out and `still_admins` holds for those it was mailed to: then it is used
    /// up and the tries are cleared. Anything else counts one wrong try.
    /// `still_admins` is asked only for a code that matched.
    fn try_code(
        &self,
        device: &DeviceId,
        code: &str,
        still_admins: impl FnOnce(&AskedCode) -> Result<bool, PortError>,
    ) -> Result<Result<(), AdminConfirmationRefusedReason>, PortError> {
        let code_hash = hash_code(code);
        let now = self.clock.monotonic_ms();
        let mut kept = self.kept();
        let entry = kept.devices.entry(device.clone()).or_default();
        let right = match &entry.asked {
            Some(asked) if bool::from(asked.code_hash.ct_eq(&code_hash)) && now < asked.end_ms => {
                still_admins(asked)?
            }
            _ => false,
        };
        if right {
            entry.asked = None;
            entry.wrong_at_ms.clear();
            entry.blocked_until_ms = None;
            return Ok(Ok(()));
        }
        entry
            .wrong_at_ms
            .retain(|at| now.saturating_sub(*at) <= BLOCK_MS);
        entry.wrong_at_ms.push(now);
        if entry.wrong_at_ms.len() < MAX_WRONG_TRIES {
            return Ok(Err(AdminConfirmationRefusedReason::Wrong));
        }
        // After the block the count starts again.
        entry.wrong_at_ms.clear();
        entry.blocked_until_ms = Some(now + BLOCK_MS);
        Ok(Err(AdminConfirmationRefusedReason::TooManyTries))
    }

    /// Forget everything of a device.
    pub(super) fn forget(&self, device: &DeviceId) {
        self.kept().devices.remove(device);
    }
}

/// The people who are an admin and not removed.
fn admins(identity: &Identity) -> Result<Vec<Person>, PortError> {
    let mut people = identity.list_people()?;
    people.retain(|person| person.role == Role::Admin);
    Ok(people)
}

/// What may be logged of a mail error: its text can hold an address.
fn category(error: &MailError) -> &'static str {
    match error {
        MailError::Address(_) => "address",
        MailError::Message(_) => "message",
        MailError::Server(_) | MailError::Refused { .. } => "server",
    }
}

/// Mail the code to every address at once, so that one does not hold up or stop
/// another. Gives whether any mail went out.
async fn send_to_each(account: MailAccount, addresses: Vec<String>, code: &str) -> bool {
    let mut sends = JoinSet::new();
    for address in addresses {
        let (account, code) = (account.clone(), code.to_string());
        sends.spawn(async move {
            let send = send_confirmation_code(&account, &address, &code);
            tokio::time::timeout(Duration::from_millis(MAILING_GAP_MS), send).await
        });
    }
    let mut any_sent = false;
    while let Some(sent) = sends.join_next().await {
        let category = match sent {
            Ok(Ok(Ok(()))) => {
                any_sent = true;
                continue;
            }
            Ok(Ok(Err(error))) => category(&error),
            Ok(Err(_)) => "timeout",
            Err(_) => "task",
        };
        tracing::warn!(category, "a confirmation code could not be mailed");
    }
    any_sent
}

/// Make a code for the device and mail it to every admin, in a task of its own.
/// Does nothing when the code of a moment ago still works. Call it with the
/// write lock held, so that the admins are those of this moment.
pub(super) fn request_code(state: &AppState, device: &DeviceId) -> Result<(), PortError> {
    let admins = admins(&state.identity)?;
    if admins.is_empty() {
        tracing::warn!("a confirmation code could not be mailed: no admin");
        return Ok(());
    }
    let Some(mailing) = state.confirmation_codes.ask(device, admins) else {
        return Ok(());
    };
    let vault = state.vault.clone();
    tokio::spawn(async move {
        let Some(account) = MailAccount::load(&vault).ok().flatten() else {
            tracing::warn!("a confirmation code could not be mailed: no mail account");
            mailing.failed();
            return;
        };
        if !send_to_each(account, mailing.addresses.clone(), &mailing.code).await {
            mailing.failed();
        }
    });
    Ok(())
}

/// Check the code a device gives. Call it with the write lock held, so that the
/// roles are those of this moment and no two tries pass the block at once.
pub(super) fn check_code(
    state: &AppState,
    device: &DeviceId,
    code: &str,
) -> Result<Result<(), AdminConfirmationRefusedReason>, PortError> {
    let codes = &state.confirmation_codes;
    if codes.is_blocked(device) {
        return Ok(Err(AdminConfirmationRefusedReason::TooManyTries));
    }
    codes.try_code(device, code, |asked| {
        Ok(asked.all_among(&admins(&state.identity)?))
    })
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

    fn codes() -> (Arc<FakeClock>, Arc<ConfirmationCodes>) {
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        (clock.clone(), Arc::new(ConfirmationCodes::new(clock)))
    }

    /// Ask for a code at the tablet, with one admin.
    fn ask(codes: &Arc<ConfirmationCodes>) -> Option<Mailing> {
        let admin = Person {
            id: PersonId("admin".to_string()),
            email: "admin@example.org".to_string(),
            role: Role::Admin,
            removed: false,
        };
        codes.ask(&tablet(), vec![admin])
    }

    /// Try a code at the tablet, while its admin still is one.
    fn try_code(
        codes: &ConfirmationCodes,
        code: &str,
    ) -> Result<(), AdminConfirmationRefusedReason> {
        codes.try_code(&tablet(), code, |_| Ok(true)).unwrap()
    }

    #[test]
    fn a_block_ends_after_ten_minutes() {
        let (clock, codes) = codes();
        let wrong = || try_code(&codes, "x");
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
            let mailing = ask(&codes).unwrap();
            clock.advance(wait_ms);
            assert_eq!(try_code(&codes, &mailing.code).is_ok(), right);
        }
    }

    #[test]
    fn a_new_code_is_made_only_after_a_minute_or_once_the_old_one_is_used() {
        let (clock, codes) = codes();
        let first = ask(&codes).unwrap();
        assert!(try_code(&codes, &first.code).is_ok());
        // A used code ends the minute.
        ask(&codes).unwrap();
        clock.advance(60 * 1000 - 1);
        assert!(ask(&codes).is_none());
        clock.advance(1);
        let second = ask(&codes).unwrap();

        clock.advance(60 * 1000);
        let third = ask(&codes).unwrap();
        // Two random codes can be equal.
        if second.code != third.code {
            assert!(try_code(&codes, &second.code).is_err());
        }
        assert!(try_code(&codes, &third.code).is_ok());
    }

    #[test]
    fn a_mailing_that_failed_allows_a_new_request_at_once() {
        let (_, codes) = codes();
        let first = ask(&codes).unwrap();
        first.failed();
        assert!(try_code(&codes, &first.code).is_err());
        let older = ask(&codes).unwrap();

        // A late failure of a forgotten mailing leaves the newer code.
        codes.forget(&tablet());
        let newer = ask(&codes).unwrap();
        older.failed();
        assert!(ask(&codes).is_none());
        assert!(try_code(&codes, &newer.code).is_ok());
    }
}
