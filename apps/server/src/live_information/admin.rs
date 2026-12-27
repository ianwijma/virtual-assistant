//! The admin's messages about live information. Admins only. No reply carries the key.

use heem_core::ports::live_information::{SafeSearch, WebSearch};
use heem_core::ports::permission::Actor;
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::admin::{AdminRefused, AdminRefusedReason};
use heem_protocol::live_information::{
    LiveInformationKind, LiveInformationSettings, LiveInformationSettingsRead,
    LiveInformationSettingsWrite, LiveInformationTest, LiveInformationTested, TownsFind,
    TownsFound, WeatherService,
};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId};

use super::store::StoredSettings;
use super::{LiveInformationService, OPENWEATHER_KEY, searxng, towns};
use crate::admin::permit::admin_only;
use crate::media::is_plain_http_address;

/// The longest contact, in characters.
const LONGEST_CONTACT: usize = 200;

/// What the test searches for: harmless, and found everywhere.
const TEST_QUERY: &str = "wikipedia";

/// A typed text without the spaces around it. Empty counts as nothing.
fn typed(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// Whether MET Norway can use this: it goes in a header, and names a way to reach someone.
fn is_contact(text: &str) -> bool {
    text.chars().count() <= LONGEST_CONTACT
        && text.chars().all(|one| one == ' ' || one.is_ascii_graphic())
        && (text.contains('@') || text.contains('.'))
}

impl LiveInformationService {
    /// Handle a message of the admin panel. `false` means it is not one of these.
    pub async fn handle(&self, actor: &Actor, envelope: &Envelope) -> Result<bool, PortError> {
        if !envelope.kind.starts_with("live_information.") {
            return Ok(false);
        }
        let re = envelope.id;
        if !admin_only(actor) {
            self.reply(
                actor,
                re,
                &PermissionDenied {
                    reason: "only an admin may set up live information".to_owned(),
                },
            );
            return Ok(true);
        }
        match envelope.kind.as_str() {
            LiveInformationSettingsRead::TYPE => {
                self.answer(actor, re, self.settings());
            }
            LiveInformationSettingsWrite::TYPE => {
                if let Some(message) = decode(envelope) {
                    self.answer(actor, re, self.write(message).await);
                }
            }
            LiveInformationTest::TYPE => {
                if let Some(message) = decode::<LiveInformationTest>(envelope) {
                    self.reply(actor, re, &self.test(message.tested_kind).await);
                }
            }
            TownsFind::TYPE => {
                if let Some(message) = decode::<TownsFind>(envelope) {
                    let found = towns::by_name_start(&message.name_start).await;
                    self.answer(
                        actor,
                        re,
                        found.map(|towns| TownsFound {
                            towns: towns.into_iter().map(|town| town.summary).collect(),
                        }),
                    );
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The settings as the admin panel shows them.
    fn settings(&self) -> Result<LiveInformationSettings, PortError> {
        let stored = self.store.read()?;
        Ok(LiveInformationSettings {
            searxng_base_url: stored.searxng_base_url,
            searches_per_day_limit: stored.searches_per_day_limit,
            searches_today_count: self.store.searches_on(&self.today())?,
            weather_service: stored.weather_service,
            has_openweather_key: self.vault.get(OPENWEATHER_KEY).is_some(),
            met_norway_contact: stored.met_norway_contact,
            household_town: stored.household_town.map(|town| town.summary),
        })
    }

    /// Check the settings, and store all of them or none.
    async fn write(
        &self,
        message: LiveInformationSettingsWrite,
    ) -> Result<LiveInformationSettings, PortError> {
        let _storing = self.storing.lock().await;
        let searxng_base_url =
            typed(message.searxng_base_url).map(|url| url.trim_end_matches('/').to_owned());
        if searxng_base_url
            .as_deref()
            .is_some_and(|url| !is_plain_http_address(url))
        {
            return Err(PortError::refused(
                "the search server needs an http or https address without a login, query or \
                 fragment",
            ));
        }
        if message.searches_per_day_limit == Some(0) {
            return Err(PortError::refused("a limit is at least 1 search a day"));
        }
        let met_norway_contact = typed(message.met_norway_contact);
        if met_norway_contact
            .as_deref()
            .is_some_and(|contact| !is_contact(contact))
        {
            return Err(PortError::refused(
                "MET Norway needs a name and an email address or website, in plain letters",
            ));
        }
        let new_key = message.openweather_key.map(|key| key.trim().to_owned());
        let has_key = match &new_key {
            Some(key) => !key.is_empty(),
            None => self.vault.get(OPENWEATHER_KEY).is_some(),
        };
        match message.weather_service {
            Some(WeatherService::OpenWeather) if !has_key => {
                return Err(PortError::refused("OpenWeather needs a key"));
            }
            Some(WeatherService::MetNorway) if met_norway_contact.is_none() => {
                return Err(PortError::refused("MET Norway needs a name and a contact"));
            }
            _ => {}
        }
        let stored_town = self.store.read()?.household_town;
        let household_town = match message.household_town_id {
            None => None,
            // The stored town stays, also when a newer list no longer has it.
            Some(id) if stored_town.as_ref().map(|town| town.summary.town_id) == Some(id) => {
                stored_town
            }
            Some(id) => Some(
                towns::by_id(id)
                    .await?
                    .ok_or_else(|| PortError::refused("this town is not in the list"))?,
            ),
        };

        // The key first: settings that name a service always have what it needs.
        let kept = |error: crate::vault::VaultError| PortError::other(error.to_string());
        if let Some(key) = new_key.as_deref().filter(|key| !key.is_empty()) {
            self.vault.set(OPENWEATHER_KEY, key).map_err(kept)?;
        }
        self.store.write(&StoredSettings {
            searxng_base_url,
            searches_per_day_limit: message.searches_per_day_limit,
            weather_service: message.weather_service,
            met_norway_contact,
            household_town,
        })?;
        if new_key.as_deref() == Some("") {
            self.vault.remove(OPENWEATHER_KEY).map_err(kept)?;
        }
        // A key or a contact that was refused may be right now.
        self.memory.lock().unwrap().left_alone_until.clear();
        self.settings()
    }

    /// Try what is stored with one small request. It does not count for the limit.
    async fn test(&self, tested_kind: LiveInformationKind) -> LiveInformationTested {
        let outcome = match tested_kind {
            LiveInformationKind::WebSearch => self.test_search().await,
            LiveInformationKind::Weather => self.test_weather().await,
        };
        LiveInformationTested {
            tested_kind,
            works: outcome.is_ok(),
            detail: outcome.unwrap_or_else(|error| error.message),
        }
    }

    async fn test_search(&self) -> Result<String, PortError> {
        let base_url = self
            .store
            .read()?
            .searxng_base_url
            .ok_or_else(|| PortError::refused("there is no search server yet"))?;
        let search = WebSearch {
            query: TEST_QUERY.to_owned(),
            recency: None,
            language: None,
            safe_search: SafeSearch::Strict,
        };
        let results = searxng::search(&self.http, &base_url, &search).await?;
        if results.is_empty() {
            return Err(PortError::unavailable(
                "the search server answers, but it found nothing",
            ));
        }
        Ok("the search server answers".to_owned())
    }

    async fn test_weather(&self) -> Result<String, PortError> {
        let settings = self.store.read()?;
        let town = settings
            .household_town
            .as_ref()
            .ok_or_else(|| PortError::refused("choose your town first"))?;
        let report = self.weather_of(&settings, town).await?;
        Ok(format!(
            "it is {} °C in {} now",
            report.now.temperature_c, town.summary.town_name
        ))
    }

    /// Send the answer, or why there is none.
    fn answer<M: Message>(&self, actor: &Actor, re: MessageId, outcome: Result<M, PortError>) {
        match outcome {
            Ok(message) => self.reply(actor, re, &message),
            Err(error) => self.reply(
                actor,
                re,
                &AdminRefused {
                    reason: match error.kind {
                        PortErrorKind::Refused => AdminRefusedReason::InvalidValue,
                        PortErrorKind::NotFound => AdminRefusedReason::NotFound,
                        PortErrorKind::Unavailable | PortErrorKind::Other => {
                            AdminRefusedReason::ServiceFailed
                        }
                    },
                    detail: Some(error.message),
                },
            ),
        }
    }

    /// Send a reply to the device that asked.
    fn reply<M: Message>(&self, actor: &Actor, re: MessageId, message: &M) {
        let id = self.ids.lock().unwrap().next();
        if let Ok(envelope) = Envelope::reply(id, re, message) {
            self.registry.send_to_device(&actor.device, envelope);
        }
    }
}

/// Read the body of a message. A body that does not fit is logged and dropped.
fn decode<M: Message>(envelope: &Envelope) -> Option<M> {
    match envelope.decode::<M>()? {
        Ok(message) => Some(message),
        Err(error) => {
            tracing::warn!("bad {}: {error}", envelope.kind);
            None
        }
    }
}
