//! The digest email: what a person missed, by email once an hour or once a day.
//!
//! Each person chooses it for themselves, as a setting. When nothing happened that they
//! have not seen, no email is sent. It goes from the household's mail account, the one that
//! sends the sign-in codes, to the address the person signs in with.
//!
//! A digest is noted before the mail server gets it (`digest_sends`), and the note goes once
//! it took it. So an outage or a restart loses none. Its words are not kept: each try makes
//! them again, with what the person may see and has not seen by then. When the server stops
//! between the two, or the answer of the mail server is lost, the digest goes again, under
//! the same Message-ID.

mod gather;
mod schedule;
mod store;
#[cfg(test)]
mod tests;
mod words;

use std::sync::Arc;
use std::time::Duration;

use heem_core::notifications::{LocalCalendar, WeeklySchedule};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::settings::{
    DIGEST_DAILY_MINUTE, DIGEST_FREQUENCY, DIGEST_NIGHT_ENDS_MINUTE, DIGEST_NIGHT_STARTS_MINUTE,
    SettingOwner,
};
use heem_protocol::ids::{PersonId, Timestamp};
use heem_protocol::people::Role;
use jiff::tz::TimeZone;
use serde::de::DeserializeOwned;

use crate::bootstrap::{HouseholdCalendar, QUIET_HOURS_SETTING};
use crate::db::Database;
use crate::identity::secrets::new_id;
use crate::identity::{Identity, Person};
use crate::mail::{Letter, MailAccount, send_letter};
use crate::notifications::NotificationService;
use crate::settings::SqliteSettingStore;
use crate::vault::Vault;
use gather::Stretch;
use schedule::{Frequency, Night, is_due, is_held};
use store::{DigestStore, PendingDigest};

/// How the Message-ID of a digest starts. One that arrives in a watched mailbox is known
/// by it, so that a digest never tells of a digest.
const DIGEST_ID_START: &str = "heem-digest-";

/// How often the server looks whether a digest is due.
const LOOK_EVERY: Duration = Duration::from_secs(60);
const MINUTE_MS: i64 = 60_000;
/// The longest wait between two tries, in minutes.
const LONGEST_WAIT_MINUTES: i64 = 60;

/// The daily digest comes at 08:00 until a person chooses a time.
const DEFAULT_DAILY_MINUTE: u16 = 8 * 60;
/// The night, until an admin changes it.
const DEFAULT_NIGHT: Night = Night {
    starts_minute: 22 * 60,
    ends_minute: 7 * 60,
};

/// A digest stops this long before the moment it is made. What happened just now may still
/// be on its way to the database, with a time from before: the next digest tells it.
const LATE_WRITES_MS: i64 = 30_000;

/// The moment a digest up to this time was made.
fn made_at(covered_until: Timestamp) -> Timestamp {
    Timestamp(covered_until.0 + LATE_WRITES_MS)
}

/// How long a digest is tried whose answer keeps getting lost.
const GIVEN_UP_AFTER_MS: i64 = 24 * 60 * MINUTE_MS;

/// Whether a digest counts as sent, as it may have gone out and holds up the next ones. One
/// that was refused does not: the next one tells its time too.
fn is_given_up(send: &PendingDigest, now: Timestamp) -> bool {
    !send.is_refused
        && send.failed_tries > 0
        && now.0 - made_at(send.covered_until).0 > GIVEN_UP_AFTER_MS
}

/// Makes and sends the digests.
pub struct DigestService {
    store: DigestStore,
    db: Database,
    settings: SqliteSettingStore,
    identity: Identity,
    notifications: Arc<NotificationService>,
    vault: Vault,
    clock: Arc<dyn Clock>,
    calendar: Arc<HouseholdCalendar>,
}

impl DigestService {
    /// A service over the database. Start [`Self::run`] to have the digests sent.
    pub fn new(
        db: Database,
        identity: Identity,
        notifications: Arc<NotificationService>,
        vault: Vault,
        clock: Arc<dyn Clock>,
        calendar: Arc<HouseholdCalendar>,
    ) -> Self {
        Self {
            store: DigestStore::new(db.clone()),
            settings: SqliteSettingStore::new(db.clone()),
            db,
            identity,
            notifications,
            vault,
            clock,
            calendar,
        }
    }

    /// Send what is due, every minute. Never returns.
    pub async fn run(self: Arc<Self>) {
        loop {
            tokio::time::sleep(LOOK_EVERY).await;
            if let Err(error) = self.send_due().await {
                tracing::warn!("cannot look which digests are due: {error}");
            }
        }
    }

    /// Send every digest that is due now, one person after the other.
    async fn send_due(&self) -> Result<(), PortError> {
        for person in self.identity.list_people()? {
            if let Err(error) = self.look_after(&person.id).await {
                tracing::warn!("the digest of person {} failed: {error}", person.id.0);
            }
        }
        Ok(())
    }

    /// Make the digest of a person when it is due, and send the one that is on its way.
    async fn look_after(&self, person: &PersonId) -> Result<(), PortError> {
        // Read now, as sending the digests before this one may have taken minutes: they may
        // be removed, or have another role, address or choice. Nothing is waited for from
        // here until the digest is handed to the mail server.
        let person = self
            .identity
            .person_by_id(person)?
            .filter(|person| !person.removed);
        let Some(person) = &person else {
            return Ok(());
        };
        let Some(frequency) = self.frequency_of(person) else {
            return self.store.forget(&person.id);
        };
        let now = self.clock.now();
        // Kept from the first minute on, also while there is no mail account.
        let covered_until = self.store.covered_until(&person.id, now)?;
        let account =
            MailAccount::load(&self.vault).map_err(|error| PortError::other(error.to_string()))?;
        let Some(account) = account else {
            return Ok(());
        };
        if self.is_held(person, frequency, now) {
            return Ok(());
        }
        let mut on_its_way = self.store.send_of(&person.id)?;
        if let Some(send) = on_its_way.take_if(|send| is_given_up(send, now)) {
            tracing::warn!("a digest counts as sent: no answer came for a day");
            self.store.finish(&send.digest_id)?;
        }
        let last_made = made_at(covered_until);
        let next_is_due = is_due(frequency, last_made, now, self.calendar.as_ref());
        // One that was refused certainly did not go out, so the next one tells its time too.
        // One whose answer got lost may have: it goes again as it was, under its own name.
        let send = match on_its_way {
            Some(send) if !(send.is_refused && next_is_due) => send,
            refused if next_is_due => {
                let send = PendingDigest {
                    digest_id: new_id(),
                    covered_from: refused
                        .as_ref()
                        .map_or(covered_until, |refused| refused.covered_from),
                    covered_until: Timestamp(now.0 - LATE_WRITES_MS),
                    // The wait between tries goes on growing.
                    failed_tries: refused.map_or(0, |refused| refused.failed_tries),
                    is_refused: false,
                    next_try_at: Some(now),
                };
                let is_empty = self.moments(person, &send)?.is_empty();
                self.store
                    .cover(&person.id, send.covered_until, (!is_empty).then_some(&send))?;
                if is_empty {
                    return Ok(());
                }
                send
            }
            _ => return Ok(()),
        };
        if send.next_try_at.is_some_and(|at| at <= now) {
            self.try_to_send(person, frequency, &account, &send).await
        } else {
            Ok(())
        }
    }

    /// Whether the digest of a person waits for the end of the night or of their own quiet
    /// hours.
    fn is_held(&self, person: &Person, frequency: Frequency, now: Timestamp) -> bool {
        let owner = SettingOwner::Person(person.id.clone());
        let quiet_hours: WeeklySchedule = self
            .setting(&owner, QUIET_HOURS_SETTING)
            .unwrap_or_default();
        let household = SettingOwner::Household;
        let night = Night {
            starts_minute: self
                .setting(&household, DIGEST_NIGHT_STARTS_MINUTE)
                .unwrap_or(DEFAULT_NIGHT.starts_minute),
            ends_minute: self
                .setting(&household, DIGEST_NIGHT_ENDS_MINUTE)
                .unwrap_or(DEFAULT_NIGHT.ends_minute),
        };
        is_held(
            frequency,
            now,
            night,
            quiet_hours.contains(self.calendar.local_time(now)),
            self.calendar.as_ref(),
        )
    }

    fn moments(
        &self,
        person: &Person,
        send: &PendingDigest,
    ) -> Result<Vec<words::Moment>, PortError> {
        gather::gather(
            &self.db,
            &self.notifications,
            &Stretch {
                person: &person.id,
                is_admin: person.role == Role::Admin,
                from: send.covered_from,
                until: send.covered_until,
            },
        )
    }

    async fn try_to_send(
        &self,
        person: &Person,
        frequency: Frequency,
        account: &MailAccount,
        send: &PendingDigest,
    ) -> Result<(), PortError> {
        // Made now, also for a later try: a share may have ended, and what the person saw
        // meanwhile is no news.
        let moments = self.moments(person, send)?;
        if moments.is_empty() {
            return self.store.finish(&send.digest_id);
        }
        let rhythm = match frequency {
            Frequency::Hourly => "every hour",
            Frequency::Daily { .. } => "every day",
        };
        let zone = TimeZone::get(&self.calendar.zone_name()).unwrap_or(TimeZone::UTC);
        let digest = words::write(
            &moments,
            made_at(send.covered_from),
            made_at(send.covered_until),
            rhythm,
            &zone,
        );
        let letter = Letter {
            message_name: format!("{DIGEST_ID_START}{}", send.digest_id),
            subject: digest.subject,
            plain_text: digest.plain_text,
            html: digest.html,
        };
        match send_letter(account, &person.email, &letter).await {
            Ok(()) => self.store.finish(&send.digest_id),
            Err(error) => {
                let wait = 2_i64
                    .saturating_pow(send.failed_tries)
                    .min(LONGEST_WAIT_MINUTES);
                let next_try_at = (!error.is_permanent())
                    .then(|| Timestamp(self.clock.now().0 + wait * MINUTE_MS));
                self.store
                    .postpone(&send.digest_id, error.did_not_go_out(), next_try_at)?;
                Err(PortError::unavailable(error.to_string()))
            }
        }
    }

    /// How often this person gets a digest. None: never.
    fn frequency_of(&self, person: &Person) -> Option<Frequency> {
        let owner = SettingOwner::Person(person.id.clone());
        match self.setting::<String>(&owner, DIGEST_FREQUENCY)?.as_str() {
            "hourly" => Some(Frequency::Hourly),
            "daily" => Some(Frequency::Daily {
                at_minute: self
                    .setting(&owner, DIGEST_DAILY_MINUTE)
                    .unwrap_or(DEFAULT_DAILY_MINUTE),
            }),
            _ => None,
        }
    }

    fn setting<T: DeserializeOwned>(&self, owner: &SettingOwner, setting_key: &str) -> Option<T> {
        let value = self
            .settings
            .value(owner, setting_key)
            .unwrap_or_else(|error| {
                tracing::warn!("cannot read the setting {setting_key}: {error}");
                None
            })?;
        serde_json::from_value(value).ok()
    }
}
