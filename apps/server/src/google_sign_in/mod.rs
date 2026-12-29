//! Signing in with Google, with the household's own app at Google.
//!
//! Google sends nobody back to a server at home, so a person types a code on Google's page
//! and the device asks here whether that is done. The attempts are kept in memory and
//! forgotten on restart: the person then starts again. They are not bound to a connection,
//! as a phone drops its own while its person is on Google's page.
//!
//! A Google account signs in the person who linked it, and else the person whose address in
//! Heem is the address of the account.

mod admin;
mod google;
mod store;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::MessageIds;
use heem_protocol::google_sign_in::{
    GoogleAccount, GoogleAccounts, GoogleCode, GoogleRefusedReason,
};
use heem_protocol::ids::{Credential, PersonId, Timestamp};

use crate::connection::Registry;
use crate::db::Database;
use crate::identity::secrets::{hash_credential, new_credential};
use crate::identity::{Identity, Person};
use crate::live_information::outside;
use crate::notifications::NotificationService;
use crate::vault::Vault;
use google::{Account, Answer, App, GOOGLE_URL};
use store::GoogleStore;

/// The vault name of the secret of the household's app.
const CLIENT_SECRET: &str = "google_sign_in.client_secret";
/// The source of the notification about a linked account.
const GOOGLE_SOURCE: &str = "google sign-in";
/// The most attempts at once: a household never has this many.
const MOST_ATTEMPTS: usize = 200;
/// How long the device may take to hear of an answer Google gave. Google gives it once.
const ANSWER_KEPT_MS: u64 = 2 * 60 * 1000;

/// A person who is on Google's page, or was.
struct Attempt {
    device_code: String,
    interval_ms: u64,
    /// On the monotonic clock, as the next one.
    next_ask_at: u64,
    valid_until: u64,
    /// The person who links the account. None: somebody signs in.
    links_to: Option<PersonId>,
    /// What Google answered.
    account: Option<Account>,
}

/// How an attempt stands.
#[derive(Debug, PartialEq)]
pub enum Checked<T> {
    /// The person is not done yet.
    Waiting,
    /// They are.
    Done(T),
    /// It did not work.
    Refused(GoogleRefusedReason),
}

/// Signs people in with Google.
pub struct GoogleSignIn {
    store: GoogleStore,
    vault: Vault,
    identity: Identity,
    notifications: Arc<NotificationService>,
    /// Where replies go.
    registry: Arc<Registry>,
    clock: Arc<dyn Clock>,
    http: reqwest::Client,
    base_url: String,
    ids: Mutex<MessageIds>,
    /// By the hash of the attempt's token.
    attempts: Mutex<HashMap<String, Arc<tokio::sync::Mutex<Attempt>>>>,
}

impl GoogleSignIn {
    /// A service over the database.
    pub fn new(
        database: Database,
        vault: Vault,
        identity: Identity,
        notifications: Arc<NotificationService>,
        registry: Arc<Registry>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            store: GoogleStore::new(database),
            vault,
            identity,
            notifications,
            registry,
            clock,
            http: outside::client(),
            base_url: GOOGLE_URL.to_owned(),
            ids: Mutex::new(MessageIds::new()),
            attempts: Mutex::default(),
        }
    }

    fn app(&self) -> Result<Option<App>, PortError> {
        let client_id = self.store.client_id()?;
        Ok(client_id
            .zip(self.vault.get(CLIENT_SECRET))
            .map(|(client_id, client_secret)| App {
                client_id,
                client_secret,
            }))
    }

    /// Whether an admin set Google up.
    pub fn is_set_up(&self) -> bool {
        self.app()
            .unwrap_or_else(|error| {
                tracing::warn!("cannot read how Google is set up: {error}");
                None
            })
            .is_some()
    }

    /// Start a sign-in. The caller has checked how often this place asks.
    pub async fn start_sign_in(&self) -> Result<GoogleCode, GoogleRefusedReason> {
        self.start(None).await
    }

    async fn start(&self, links_to: Option<PersonId>) -> Result<GoogleCode, GoogleRefusedReason> {
        let app = self
            .app()
            .map_err(|error| unavailable(&error))?
            .ok_or(GoogleRefusedReason::NotSetUp)?;
        let code = google::device_code(&self.http, &self.base_url, &app.client_id)
            .await
            .map_err(|error| unavailable(&error))?;
        let now = self.clock.monotonic_ms();
        let token = new_credential();
        let mut attempts = self.attempts.lock().unwrap();
        // One that is being asked about now is in use.
        attempts.retain(|_, attempt| {
            attempt
                .try_lock()
                .map_or(true, |attempt| attempt.valid_until > now)
        });
        if attempts.len() >= MOST_ATTEMPTS {
            return Err(GoogleRefusedReason::TooManyTries);
        }
        attempts.insert(
            hash_credential(&token),
            Arc::new(tokio::sync::Mutex::new(Attempt {
                device_code: code.device_code,
                interval_ms: code.interval_ms,
                next_ask_at: now + code.interval_ms,
                valid_until: now + code.valid_for_ms,
                links_to,
                account: None,
            })),
        );
        Ok(GoogleCode {
            attempt_token: token.0,
            user_code: code.user_code,
            verification_url: code.verification_url,
            valid_until: Timestamp(self.clock.now().0 + code.valid_for_ms as i64),
        })
    }

    /// The person a sign-in is for, once they are done on Google's page.
    pub async fn check_sign_in(&self, attempt_token: &str) -> Checked<Person> {
        let account = match self.check(attempt_token, None).await {
            Checked::Done(account) => account,
            Checked::Waiting => return Checked::Waiting,
            Checked::Refused(reason) => return Checked::Refused(reason),
        };
        match self.person_for(&account) {
            Ok(Some(person)) => Checked::Done(person),
            Ok(None) => Checked::Refused(GoogleRefusedReason::UnknownAccount),
            Err(error) => Checked::Refused(unavailable(&error)),
        }
    }

    /// Whom an account signs in: who linked it, else who has its address.
    fn person_for(&self, account: &Account) -> Result<Option<Person>, PortError> {
        let person = match self.store.person_of(&account.google_account_id)? {
            Some(person) => self.identity.person_by_id(&person)?,
            None if account.is_address_certain => self.identity.person_by_email(&account.email)?,
            None => None,
        };
        Ok(person.filter(|person| !person.removed))
    }

    /// Ask Google how an attempt stands, no more often than it wants. `links_to` must be
    /// the one it was started for: a sign-in never links, and the other way round.
    async fn check(&self, attempt_token: &str, links_to: Option<&PersonId>) -> Checked<Account> {
        let expired = Checked::Refused(GoogleRefusedReason::Expired);
        let hash = hash_credential(&Credential(attempt_token.to_owned()));
        let attempt = self.attempts.lock().unwrap().get(&hash).cloned();
        let Some(attempt) = attempt else {
            return expired;
        };
        // Held while Google is asked, so that a second question waits for the answer.
        let mut attempt = attempt.lock().await;
        let now = self.clock.monotonic_ms();
        if attempt.links_to.as_ref() != links_to || attempt.valid_until <= now {
            return expired;
        }
        if let Some(account) = &attempt.account {
            return Checked::Done(account.clone());
        }
        if now < attempt.next_ask_at {
            return Checked::Waiting;
        }
        let app = match self.app() {
            Ok(Some(app)) => app,
            Ok(None) => return Checked::Refused(GoogleRefusedReason::NotSetUp),
            Err(error) => return Checked::Refused(unavailable(&error)),
        };
        let answer = google::ask(
            &self.http,
            &self.base_url,
            &app,
            &attempt.device_code,
            self.clock.now(),
        )
        .await;
        let now = self.clock.monotonic_ms();
        attempt.next_ask_at = now + attempt.interval_ms;
        let refused = match answer {
            Ok(Answer::Waiting) => return Checked::Waiting,
            Ok(Answer::SlowDown) => {
                attempt.interval_ms += 5000;
                attempt.next_ask_at = now + attempt.interval_ms;
                return Checked::Waiting;
            }
            Ok(Answer::Done(account)) => {
                attempt.valid_until = now + ANSWER_KEPT_MS;
                attempt.account = Some(account.clone());
                return Checked::Done(account);
            }
            Ok(Answer::Denied) => GoogleRefusedReason::Denied,
            Ok(Answer::Expired) => GoogleRefusedReason::Expired,
            // Google may be back at the next question.
            Err(error) if error.kind != heem_core::ports::PortErrorKind::Refused => {
                tracing::warn!("Google did not answer about a sign-in: {error}");
                return Checked::Waiting;
            }
            Err(error) => unavailable(&error),
        };
        attempt.valid_until = 0;
        Checked::Refused(refused)
    }

    /// Link the account to the person, once they are done on Google's page.
    async fn check_link(&self, person: &PersonId, attempt_token: &str) -> Checked<GoogleAccounts> {
        let account = match self.check(attempt_token, Some(person)).await {
            Checked::Done(account) => account,
            Checked::Waiting => return Checked::Waiting,
            Checked::Refused(reason) => return Checked::Refused(reason),
        };
        match self.link(person, account) {
            Ok(true) => match self.accounts(person) {
                Ok(accounts) => Checked::Done(accounts),
                Err(error) => Checked::Refused(unavailable(&error)),
            },
            Ok(false) => Checked::Refused(GoogleRefusedReason::AccountTaken),
            Err(error) => Checked::Refused(unavailable(&error)),
        }
    }

    /// False when the account is somebody else's.
    fn link(&self, person: &PersonId, account: Account) -> Result<bool, PortError> {
        // One with the address of somebody else signs them in already.
        let has_address = self.identity.person_by_email(&account.email)?;
        if has_address.is_some_and(|other| other.id != *person && !other.removed) {
            return Ok(false);
        }
        let linked = GoogleAccount {
            google_account_id: account.google_account_id,
            account_email: account.email,
            linked_at: self.clock.now(),
        };
        if !self.store.link(person, &linked)? {
            // Linked before: fine when it is their own.
            return Ok(self.store.person_of(&linked.google_account_id)?.as_ref() == Some(person));
        }
        // Whoever has their unlocked device could do this, so they are told.
        self.notifications.post_to_person_from(
            person.clone(),
            GOOGLE_SOURCE,
            "A Google account can now sign you in",
            &format!(
                "{} was linked. Not you? Remove it on your own page in the admin panel.",
                linked.account_email
            ),
        );
        Ok(true)
    }

    fn accounts(&self, person: &PersonId) -> Result<GoogleAccounts, PortError> {
        Ok(GoogleAccounts {
            is_set_up: self.is_set_up(),
            accounts: self.store.accounts_of(person)?,
        })
    }
}

/// Google cannot be used. Why is only for the log: it says nothing to who signs in.
fn unavailable(error: &PortError) -> GoogleRefusedReason {
    tracing::warn!("a sign-in with Google did not work: {error}");
    GoogleRefusedReason::Unavailable
}
