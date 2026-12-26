//! The voices of the cloud voice companies, for the list an admin chooses from.
//!
//! A company is asked only when the vault holds its key, and only when somebody looks at
//! the list. The lists are kept in memory and forgotten on restart. A list is answered at
//! once with what is known, so a company that cannot be reached never holds up the page.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::future::BoxFuture;
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::admin::{CloudVoiceProvider, CloudVoiceState, ListedVoice};
use heem_voice::cloud::{CloudVoice, cartesia_voices, elevenlabs_voices};
use tokio::time::Instant;

use crate::vault::Vault;

/// A company whose voices run in the cloud.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CloudCompany {
    /// ElevenLabs.
    ElevenLabs,
    /// Cartesia.
    Cartesia,
}

impl CloudCompany {
    /// Every company, in the order they are listed.
    pub const ALL: [Self; 2] = [Self::ElevenLabs, Self::Cartesia];

    /// Its name in settings and messages, and before the `:` of its voices' ids.
    pub fn provider_name(self) -> &'static str {
        match self {
            Self::ElevenLabs => "elevenlabs",
            Self::Cartesia => "cartesia",
        }
    }

    /// Its name for people.
    pub fn title(self) -> &'static str {
        match self {
            Self::ElevenLabs => "ElevenLabs",
            Self::Cartesia => "Cartesia",
        }
    }

    /// The name its key has in the vault.
    pub fn key_secret_name(self) -> &'static str {
        match self {
            Self::ElevenLabs => "elevenlabs_api_key",
            Self::Cartesia => "cartesia_api_key",
        }
    }

    /// Its key, when the vault holds one.
    pub fn key(self, vault: &Vault) -> Option<String> {
        vault
            .get(self.key_secret_name())
            .map(|key| key.trim().to_string())
            .filter(|key| !key.is_empty())
    }

    /// The company and its own id of a voice such as `elevenlabs:abc`. `None` for a voice
    /// that runs on this server.
    pub fn of_voice(voice_id: &str) -> Option<(Self, &str)> {
        let (provider_name, id) = voice_id.split_once(':')?;
        let company = Self::ALL
            .into_iter()
            .find(|company| company.provider_name() == provider_name)?;
        Some((company, id))
    }
}

/// Asks a company for the voices a key gives.
pub type AskForVoices = Arc<
    dyn Fn(CloudCompany, String) -> BoxFuture<'static, Result<Vec<CloudVoice>, PortError>>
        + Send
        + Sync,
>;

/// How long a company may take to list its voices.
const ASK_TIMEOUT: Duration = Duration::from_secs(15);

/// How long a good list is used before the company is asked again.
const LIST_IS_FRESH: Duration = Duration::from_secs(60);

/// How long a failed answer is used before the company is asked again.
const FAILURE_IS_FRESH: Duration = Duration::from_secs(10);

/// What is known of one company's voices.
struct KnownVoices {
    /// The key they were asked with. Another key starts again.
    key: String,
    /// When the last answer came.
    answered_at: Instant,
    /// The company is being asked now.
    asking: bool,
    state: CloudVoiceState,
    voices: Vec<CloudVoice>,
}

/// The voices of every company with a key.
pub struct CloudVoices {
    vault: Vault,
    known: Mutex<HashMap<CloudCompany, KnownVoices>>,
    ask: AskForVoices,
}

impl CloudVoices {
    /// The voices the keys in the vault give.
    pub fn new(vault: Vault) -> Arc<Self> {
        Self::asking_with(
            vault,
            Arc::new(|company, key| {
                Box::pin(async move {
                    match company {
                        CloudCompany::ElevenLabs => elevenlabs_voices(&key).await,
                        CloudCompany::Cartesia => cartesia_voices(&key).await,
                    }
                })
            }),
        )
    }

    /// With another way to ask, for tests.
    pub fn asking_with(vault: Vault, ask: AskForVoices) -> Arc<Self> {
        Arc::new(Self {
            vault,
            known: Mutex::new(HashMap::new()),
            ask,
        })
    }

    /// What is known now. A company that was not asked with its key yet, or a while ago, is
    /// asked in the background.
    pub fn list(self: &Arc<Self>) -> (Vec<ListedVoice>, Vec<CloudVoiceProvider>) {
        let mut voices = Vec::new();
        let mut providers = Vec::new();
        for company in CloudCompany::ALL {
            let state = self.list_company(company, &mut voices);
            providers.push(CloudVoiceProvider {
                provider_name: company.provider_name().to_string(),
                key_secret_name: company.key_secret_name().to_string(),
                state,
            });
        }
        (voices, providers)
    }

    fn list_company(
        self: &Arc<Self>,
        company: CloudCompany,
        voices: &mut Vec<ListedVoice>,
    ) -> CloudVoiceState {
        let mut known = self.known.lock().unwrap();
        let Some(key) = company.key(&self.vault) else {
            known.remove(&company);
            return CloudVoiceState::NotSetUp;
        };
        if known.get(&company).is_none_or(|known| known.key != key) {
            known.insert(
                company,
                KnownVoices {
                    key: key.clone(),
                    answered_at: Instant::now(),
                    asking: false,
                    state: CloudVoiceState::Loading,
                    voices: Vec::new(),
                },
            );
        }
        let Some(known) = known.get_mut(&company) else {
            return CloudVoiceState::Loading;
        };
        let fresh_for = match known.state {
            CloudVoiceState::Ready => LIST_IS_FRESH,
            CloudVoiceState::Loading => Duration::ZERO,
            _ => FAILURE_IS_FRESH,
        };
        if !known.asking && known.answered_at.elapsed() >= fresh_for {
            known.asking = true;
            tokio::spawn(self.clone().ask_company(company, key));
        }
        voices.extend(known.voices.iter().map(|voice| ListedVoice {
            voice_id: format!("{}:{}", company.provider_name(), voice.id),
            name: voice.name.clone(),
            provider_name: company.provider_name().to_string(),
            language: voice.language.clone(),
            installed: true,
            download_bytes: None,
            favourite: false,
        }));
        known.state
    }

    async fn ask_company(self: Arc<Self>, company: CloudCompany, key: String) {
        let answer = tokio::time::timeout(ASK_TIMEOUT, (self.ask)(company, key.clone()))
            .await
            .unwrap_or_else(|_| Err(PortError::unavailable("no answer in time")));
        let mut known = self.known.lock().unwrap();
        // The key was changed or removed in between: the answer is of no use.
        let Some(known) = known.get_mut(&company).filter(|known| known.key == key) else {
            return;
        };
        known.asking = false;
        known.answered_at = Instant::now();
        match answer {
            Ok(voices) => {
                known.state = CloudVoiceState::Ready;
                known.voices = voices;
            }
            Err(error) => {
                tracing::warn!(
                    "cannot list the voices of {}: {}",
                    company.title(),
                    error.message
                );
                if error.kind == PortErrorKind::Refused {
                    known.state = CloudVoiceState::KeyRefused;
                    known.voices = Vec::new();
                } else {
                    // The voices listed before stay: the company may be back in a moment.
                    known.state = CloudVoiceState::Unreachable;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The state of each company and the ids of the voices, once nothing loads any more.
    async fn settled(voices: &Arc<CloudVoices>) -> (Vec<CloudVoiceState>, Vec<String>) {
        loop {
            let (listed, providers) = voices.list();
            let states: Vec<_> = providers.iter().map(|provider| provider.state).collect();
            if !states.contains(&CloudVoiceState::Loading) {
                return (states, listed.into_iter().map(|one| one.voice_id).collect());
            }
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_list_follows_the_keys_and_the_companies() {
        use CloudVoiceState::{KeyRefused, NotSetUp, Ready, Unreachable};

        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::open(folder.path().join("vault.json")).unwrap();
        let reachable = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let network = reachable.clone();
        let voices = CloudVoices::asking_with(
            vault.clone(),
            Arc::new(move |_, key| {
                let answer = if !network.load(std::sync::atomic::Ordering::SeqCst) {
                    Err(PortError::unavailable("no network"))
                } else if key == "good" {
                    Ok(vec![CloudVoice {
                        id: "sarah".into(),
                        name: "Sarah".into(),
                        language: "en".into(),
                    }])
                } else {
                    Err(PortError::refused("wrong key"))
                };
                Box::pin(async move { answer })
            }),
        );
        let sarah = vec!["elevenlabs:sarah".to_string()];
        assert_eq!(settled(&voices).await, (vec![NotSetUp, NotSetUp], vec![]));

        vault.set("elevenlabs_api_key", "wrong").unwrap();
        // The first answer comes at once, and says that the voices are on their way.
        assert_eq!(voices.list().1[0].state, CloudVoiceState::Loading);
        assert_eq!(settled(&voices).await, (vec![KeyRefused, NotSetUp], vec![]));

        // A new key counts at once.
        vault.set("elevenlabs_api_key", "good").unwrap();
        assert_eq!(
            settled(&voices).await,
            (vec![Ready, NotSetUp], sarah.clone())
        );

        // The network goes: the voices stay, and the state says so after a while.
        reachable.store(false, std::sync::atomic::Ordering::SeqCst);
        tokio::time::advance(LIST_IS_FRESH).await;
        voices.list();
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(settled(&voices).await, (vec![Unreachable, NotSetUp], sarah));

        vault.remove("elevenlabs_api_key").unwrap();
        assert_eq!(settled(&voices).await, (vec![NotSetUp, NotSetUp], vec![]));
    }

    #[test]
    fn the_voice_id_names_the_company() {
        assert_eq!(
            CloudCompany::of_voice("cartesia:abc-1"),
            Some((CloudCompany::Cartesia, "abc-1"))
        );
        assert_eq!(CloudCompany::of_voice("kokoro:af_bella"), None);
        assert_eq!(CloudCompany::of_voice("en_US-ljspeech-medium"), None);
    }
}
