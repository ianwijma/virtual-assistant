//! Usage limits: how much of the outside services is used, as they tell it themselves,
//! and the notifications to the admins when a limit is near or reached.
//!
//! The services are asked in the background, every half hour and when an admin looks at
//! answers that are older than some minutes. No question goes to a model or a voice, so
//! asking costs nothing. What they told is kept in memory and forgotten on restart: it is
//! asked again soon after the start. What the admins were told is in a table, so a
//! restart tells nobody twice.

mod admin;
mod companies;
mod notices;
mod store;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::StreamExt;
use futures::stream::FuturesUnordered;
use heem_core::ports::clock::Clock;
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::MessageIds;
use heem_protocol::ids::Timestamp;
use heem_protocol::usage_limits::{ServiceUsage, UsageLimit, UsageLimitsState, UsageService};
use heem_protocol::vendor_tools::VendorToolName;
use jiff::tz::TimeZone;

use crate::connection::Registry;
use crate::conversation::providers::OPENROUTER_VAULT_SECRET_NAME;
use crate::db::Database;
use crate::live_information::outside;
use crate::vault::Vault;
use crate::vendor_tools::VendorTools;
use companies::Addresses;
use notices::Step;
use store::UsageLimitStore;

/// The source of the notifications, as a routing rule names it.
pub const USAGE_LIMITS_SOURCE: &str = "usage limits";

/// The vault name of Cartesia's admin key, which only reads the balance here.
const CARTESIA_ADMIN_KEY: &str = "cartesia_admin_key";

/// How often every service is asked.
const ASK_EVERY: Duration = Duration::from_secs(30 * 60);
/// How long after the start the services are asked first.
const FIRST_ASK_AFTER: Duration = Duration::from_secs(60);
/// How old the answers may be when an admin looks, in milliseconds.
const FRESH_MS: i64 = 5 * 60 * 1000;

/// Every service, in the order of the page.
const SERVICES: [UsageService; 6] = [
    UsageService::ClaudeCode,
    UsageService::Codex,
    UsageService::OpenRouter,
    UsageService::ElevenLabs,
    UsageService::Cartesia,
    UsageService::Deepgram,
];

/// The name of a service for people.
fn title_of(service: UsageService) -> &'static str {
    match service {
        UsageService::ClaudeCode => "Claude Code",
        UsageService::Codex => "Codex",
        UsageService::OpenRouter => "OpenRouter",
        UsageService::ElevenLabs => "ElevenLabs",
        UsageService::Cartesia => "Cartesia",
        UsageService::Deepgram => "Deepgram",
    }
}

/// What a service told last.
#[derive(Clone, Debug, Default)]
struct Told {
    limits: Vec<UsageLimit>,
    told_at: Option<Timestamp>,
    problem: Option<String>,
}

#[derive(Default)]
struct Known {
    /// Only the services that are set up.
    services: HashMap<UsageService, Told>,
    /// When all of them were asked last.
    asked_at: Option<Timestamp>,
    is_asking: bool,
}

/// Notes that the admins were told, in the transaction that stores what they are told.
pub type MarkTold = Box<dyn FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<()>>;

/// Tells every admin, or none when it fails: the title, the text and the note of it.
type TellAdmins = Box<dyn Fn(&str, &str, MarkTold) -> Result<(), PortError> + Send + Sync>;

/// The usage limits of the outside services.
pub struct UsageLimitsService {
    store: UsageLimitStore,
    vault: Vault,
    vendor_tools: Arc<VendorTools>,
    /// Where replies to the admin go.
    registry: Arc<Registry>,
    clock: Arc<dyn Clock>,
    /// The household's time zone, as an IANA name: a notification names a time there.
    household_zone: Box<dyn Fn() -> String + Send + Sync>,
    tell_admins: TellAdmins,
    http: reqwest::Client,
    addresses: Addresses,
    ids: Mutex<MessageIds>,
    known: Mutex<Known>,
}

impl UsageLimitsService {
    /// A service over the database. Start [`Self::run`] to have the services asked.
    pub fn new(
        database: Database,
        vault: Vault,
        vendor_tools: Arc<VendorTools>,
        registry: Arc<Registry>,
        clock: Arc<dyn Clock>,
        household_zone: impl Fn() -> String + Send + Sync + 'static,
        tell_admins: impl Fn(&str, &str, MarkTold) -> Result<(), PortError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            store: UsageLimitStore::new(database),
            vault,
            vendor_tools,
            registry,
            clock,
            household_zone: Box::new(household_zone),
            tell_admins: Box::new(tell_admins),
            http: outside::client(),
            addresses: Addresses::default(),
            ids: Mutex::new(MessageIds::new()),
            known: Mutex::default(),
        }
    }

    /// Ask the services from time to time. Never returns.
    pub async fn run(self: Arc<Self>) {
        tokio::time::sleep(FIRST_ASK_AFTER).await;
        loop {
            self.ask_all().await;
            tokio::time::sleep(ASK_EVERY).await;
        }
    }

    /// Ask in the background, unless that is being done.
    fn ask_soon(self: &Arc<Self>) {
        let service = Arc::clone(self);
        tokio::spawn(async move { service.ask_all().await });
    }

    /// Ask every service that is set up, side by side, and tell the admins what is new.
    async fn ask_all(&self) {
        {
            let mut known = self.known.lock().unwrap();
            if known.is_asking {
                return;
            }
            known.is_asking = true;
        }
        // Also when this is stopped halfway.
        let _asking = NotAskingWhenDropped(&self.known);
        let mut asked: FuturesUnordered<_> = SERVICES
            .into_iter()
            .map(|service| async move { (service, self.ask(service).await) })
            .collect();
        // Each as it comes in: a slow one holds no other back.
        while let Some((service, answer)) = asked.next().await {
            let told_now = matches!(answer, Some(Ok(_)));
            self.keep(service, answer);
            if told_now && let Err(error) = self.tell_what_is_new(service) {
                tracing::warn!("cannot check the limits of {}: {error}", title_of(service));
            }
        }
        self.known.lock().unwrap().asked_at = Some(self.clock.now());
    }

    /// What a service tells. None: it is not set up.
    async fn ask(&self, service: UsageService) -> Option<Result<Vec<UsageLimit>, PortError>> {
        let key = |name: &str| {
            self.vault
                .get(name)
                .map(|key| key.trim().to_owned())
                .filter(|key| !key.is_empty())
        };
        let (http, at) = (&self.http, &self.addresses);
        match service {
            UsageService::ClaudeCode => {
                self.vendor_tools
                    .plan_usage(VendorToolName::ClaudeCode)
                    .await
            }
            UsageService::Codex => self.vendor_tools.plan_usage(VendorToolName::Codex).await,
            UsageService::OpenRouter => {
                let key = key(OPENROUTER_VAULT_SECRET_NAME)?;
                let now = self.clock.now();
                Some(companies::openrouter(http, &at.openrouter, &key, now).await)
            }
            UsageService::ElevenLabs => {
                let key = key("elevenlabs_api_key")?;
                Some(companies::elevenlabs(http, &at.elevenlabs, &key).await)
            }
            UsageService::Cartesia => match key(CARTESIA_ADMIN_KEY) {
                Some(admin_key) => Some(companies::cartesia(http, &at.cartesia, &admin_key).await),
                None => {
                    key("cartesia_api_key")?;
                    Some(Err(PortError::refused(
                        "Cartesia tells what is left only with an admin key.",
                    )))
                }
            },
            UsageService::Deepgram => {
                let key = key("deepgram_api_key")?;
                Some(companies::deepgram(http, &at.deepgram, &key).await)
            }
        }
    }

    /// Keep an answer. After a failure that may pass, the limits told before stay, with
    /// their time. A service that does not tell any more has none.
    fn keep(&self, service: UsageService, answer: Option<Result<Vec<UsageLimit>, PortError>>) {
        let mut known = self.known.lock().unwrap();
        let Some(answer) = answer else {
            known.services.remove(&service);
            return;
        };
        let told = known.services.entry(service).or_default();
        match answer {
            Ok(limits) => {
                *told = Told {
                    limits,
                    told_at: Some(self.clock.now()),
                    problem: None,
                };
            }
            Err(error) if error.kind == PortErrorKind::Refused => {
                *told = Told {
                    problem: Some(error.message),
                    ..Told::default()
                };
            }
            Err(error) => {
                tracing::info!(
                    "{} did not tell its limits: {}",
                    title_of(service),
                    error.message
                );
                told.problem = Some(format!(
                    "{} could not be asked just now.",
                    title_of(service)
                ));
            }
        }
    }

    /// Tell the admins which limits of a service came near or were reached.
    fn tell_what_is_new(&self, service: UsageService) -> Result<(), PortError> {
        let limits = match self.known.lock().unwrap().services.get(&service) {
            Some(told) => told.limits.clone(),
            None => return Ok(()),
        };
        let settings = self.store.settings()?;
        let warn_below = settings.warn_below(service);
        for limit in &limits {
            let noticed = self.store.notice(service, &limit.limit_key)?;
            match notices::step_for(limit, settings.warn_at_percent, warn_below, noticed) {
                Step::Keep => {}
                Step::Forget => self.store.forget_notice(service, &limit.limit_key)?,
                Step::Tell(notice) => {
                    let zone = TimeZone::get(&(self.household_zone)()).unwrap_or(TimeZone::UTC);
                    let (title, text) = notices::words(
                        title_of(service),
                        limit,
                        notice.level,
                        self.clock.now(),
                        &zone,
                    );
                    // Told and noted together, or neither: the next ask tries again.
                    let limit_key = limit.limit_key.clone();
                    let mark_told: MarkTold = Box::new(move |transaction| {
                        store::note_told(transaction, service, &limit_key, notice)
                    });
                    (self.tell_admins)(&title, &text, mark_told)?;
                }
            }
        }
        Ok(())
    }

    /// Whether the answers are too old for an admin who looks now.
    fn is_stale(&self) -> bool {
        let asked_at = self.known.lock().unwrap().asked_at;
        asked_at.is_none_or(|at| (self.clock.now().0 - at.0).abs() > FRESH_MS)
    }

    /// What the page shows. A limit that started again since it was told is left out:
    /// how much of the new one is used is not known.
    fn state(&self) -> Result<UsageLimitsState, PortError> {
        let settings = self.store.settings()?;
        let now = self.clock.now();
        let known = self.known.lock().unwrap();
        let services = SERVICES
            .into_iter()
            .filter_map(|service| {
                let told = known.services.get(&service)?;
                Some(ServiceUsage {
                    service_name: service,
                    limits: told
                        .limits
                        .iter()
                        .filter(|limit| limit.starts_again_at.is_none_or(|at| at > now))
                        .cloned()
                        .collect(),
                    told_at: told.told_at,
                    problem: told.problem.clone(),
                })
            })
            .collect();
        Ok(UsageLimitsState {
            services,
            is_asking: known.is_asking,
            warn_at_percent: settings.warn_at_percent,
            balance_warnings: settings.balance_warnings,
            has_cartesia_admin_key: self.vault.get(CARTESIA_ADMIN_KEY).is_some(),
        })
    }
}

/// Notes that nobody is asked any more.
struct NotAskingWhenDropped<'a>(&'a Mutex<Known>);

impl Drop for NotAskingWhenDropped<'_> {
    fn drop(&mut self) {
        self.0.lock().unwrap().is_asking = false;
    }
}
