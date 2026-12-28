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
use heem_protocol::ids::Timestamp;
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
use schedule::{Frequency, Night, is_due};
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
            let Some(frequency) = self.frequency_of(&person) else {
                self.store.forget(&person.id)?;
                continue;
            };
            if let Err(error) = self.look_after(&person, frequency).await {
                tracing::warn!("the digest of person {} failed: {error}", person.id.0);
            }
        }
        Ok(())
    }

    /// Make the digest of a person when it is due, and send the one that is on its way.
    async fn look_after(&self, person: &Person, frequency: Frequency) -> Result<(), PortError> {
        let now = self.clock.now();
        // Kept from the first minute on, also while there is no mail account.
        let covered_until = self.store.covered_until(&person.id, now)?;
        let account =
            MailAccount::load(&self.vault).map_err(|error| PortError::other(error.to_string()))?;
        let Some(account) = account else {
            return Ok(());
        };
        let on_its_way = match self.store.send_of(&person.id)? {
            Some(send) => Some(send),
            None if self.is_due(person, frequency, covered_until, now) => {
                let send = PendingDigest {
                    digest_id: new_id(),
                    covered_from: covered_until,
                    covered_until: now,
                    failed_tries: 0,
                    next_try_at: now,
                };
                let is_empty = self.moments(person, &send)?.is_empty();
                self.store
                    .cover(&person.id, now, (!is_empty).then_some(&send))?;
                (!is_empty).then_some(send)
            }
            None => None,
        };
        match on_its_way {
            Some(send) if send.next_try_at <= now => {
                self.try_to_send(person, frequency, &account, &send).await
            }
            _ => Ok(()),
        }
    }

    fn is_due(
        &self,
        person: &Person,
        frequency: Frequency,
        covered_until: Timestamp,
        now: Timestamp,
    ) -> bool {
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
        is_due(
            frequency,
            covered_until,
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
            send.covered_from,
            send.covered_until,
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
                let next_try_at = Timestamp(self.clock.now().0 + wait * MINUTE_MS);
                self.store.postpone(&send.digest_id, next_try_at)?;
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
