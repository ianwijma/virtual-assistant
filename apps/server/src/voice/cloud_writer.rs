//! Having requests written down by a cloud company, with the key in the vault.
//!
//! The server's own model hears everything all the same, and its text counts when the company
//! fails.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::channel::{mpsc, oneshot};
use futures::{FutureExt, StreamExt};
use heem_core::ports::{PortError, PortErrorKind, boxed};
use heem_core::settings::{PARAKEET_PROVIDER, SPEECH_TO_TEXT_PROVIDER, SettingOwner};
use heem_voice::cloud::{DeepgramWriter, ElevenLabsWriter};
use heem_voice::stream::{RequestSound, RequestWriter, WrittenRequest, longest_wait};
use tokio::task::JoinSet;
use tokio::time::Instant;

use crate::assistants::AssistantStore;
use crate::identity::Identity;
use crate::settings::SqliteSettingStore;
use crate::vault::Vault;

/// How long a company that failed is left alone, so that not every request waits for it.
const REST_AFTER_FAILURE: Duration = Duration::from_secs(60);

/// A company that writes down speech.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WritingCompany {
    /// ElevenLabs, with Scribe.
    ElevenLabs,
    /// Deepgram, with Nova.
    Deepgram,
}

impl WritingCompany {
    /// Every company, in the order they are listed.
    pub const ALL: [Self; 2] = [Self::ElevenLabs, Self::Deepgram];

    /// The company of a value of the setting. `None` for the server's own model.
    pub fn of_provider(provider_name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|company| company.provider_name() == provider_name)
    }

    /// Its name in settings and messages.
    pub fn provider_name(self) -> &'static str {
        match self {
            Self::ElevenLabs => "elevenlabs",
            Self::Deepgram => "deepgram",
        }
    }

    /// Its name for people.
    pub fn title(self) -> &'static str {
        match self {
            Self::ElevenLabs => "ElevenLabs",
            Self::Deepgram => "Deepgram",
        }
    }

    /// The name its key has in the vault. ElevenLabs has one key for this and its voices.
    pub fn key_secret_name(self) -> &'static str {
        match self {
            Self::ElevenLabs => "elevenlabs_api_key",
            Self::Deepgram => "deepgram_api_key",
        }
    }

    /// Its key, when the vault holds one.
    pub fn key(self, vault: &Vault) -> Option<String> {
        vault
            .get(self.key_secret_name())
            .map(|key| key.trim().to_string())
            .filter(|key| !key.is_empty())
    }
}

/// Makes the writer of a company with a key, and with the words it is given as a hint.
pub type MakeWriter =
    Arc<dyn Fn(WritingCompany, String, Vec<String>) -> Box<dyn RequestWriter> + Send + Sync>;

/// The writers of the real companies.
pub fn real_writers() -> MakeWriter {
    Arc::new(|company, key, word_hints| match company {
        WritingCompany::ElevenLabs => Box::new(ElevenLabsWriter::new(key, word_hints)),
        WritingCompany::Deepgram => Box::new(DeepgramWriter::new(key)),
    })
}

/// Reads the names in the house, for the word hints.
pub type ReadNames = Arc<dyn Fn() -> Vec<String> + Send + Sync>;

/// How many names are sent along at most, how long each may be, and how long all of them
/// together. Tried on 29 December 2026: ElevenLabs takes hints of 40 characters, and 1,000
/// characters of them, as 25 of 40 and as 50 of 20.
const MOST_HINTS: usize = 50;
const LONGEST_HINT: usize = 40;
const LONGEST_HINTS_TOGETHER: usize = 1_000;

/// The names as word hints: each once, and none that is no name.
fn word_hints(names: Vec<String>) -> Vec<String> {
    let mut hints: Vec<String> = Vec::new();
    let mut together = 0;
    for name in names {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let length = name.chars().count();
        if !(1..=LONGEST_HINT).contains(&length) || hints.contains(&name) {
            continue;
        }
        if hints.len() == MOST_HINTS || together + length > LONGEST_HINTS_TOGETHER {
            break;
        }
        together += length;
        hints.push(name);
    }
    hints
}

/// The same sound, and the number of its frames once it has ended. A company that takes no
/// sound at all does not hold that back.
fn with_its_end(sound: RequestSound) -> (RequestSound, oneshot::Receiver<usize>) {
    let (ended, end) = oneshot::channel();
    match sound {
        RequestSound::Whole(frames) => {
            let _ = ended.send(frames.len());
            (RequestSound::Whole(frames), end)
        }
        RequestSound::Live(mut frames) => {
            let (onward, for_company) = mpsc::unbounded();
            tokio::spawn(async move {
                let mut frame_count = 0;
                while let Some(frame) = frames.next().await {
                    frame_count += 1;
                    // One that failed takes no more; the end still counts.
                    let _ = onward.unbounded_send(frame);
                }
                let _ = ended.send(frame_count);
            });
            (RequestSound::Live(boxed(for_company)), end)
        }
    }
}

/// Reads which company the household chose. `None` when the server's own model does it.
pub type ReadCompany = Arc<dyn Fn() -> Option<WritingCompany> + Send + Sync>;

/// The household's choice for speech to text. `None` when there is none, or it cannot be read:
/// nothing leaves the house while it is not known.
fn chosen_provider(settings: &SqliteSettingStore) -> Option<String> {
    let chosen = settings.value(&SettingOwner::Household, SPEECH_TO_TEXT_PROVIDER);
    match chosen {
        Ok(value) => Some(value?.as_str()?.to_string()),
        Err(error) => {
            tracing::warn!(%error, "cannot read who writes down the requests");
            None
        }
    }
}

/// Reads the company from the household's settings.
pub fn chosen_company(settings: &SqliteSettingStore) -> Option<WritingCompany> {
    WritingCompany::of_provider(&chosen_provider(settings)?)
}

/// Whether the household chose Parakeet, on this server.
pub fn is_parakeet_chosen(settings: &SqliteSettingStore) -> bool {
    chosen_provider(settings).as_deref() == Some(PARAKEET_PROVIDER)
}

/// Gives Parakeet, while it is chosen and loaded.
pub type ReadParakeet = Arc<dyn Fn() -> Option<Arc<dyn RequestWriter>> + Send + Sync>;

/// Writes down requests with what the household chose, read for each request: Parakeet, or a
/// company. While Parakeet is chosen and not loaded, neither does, and the text of the small
/// model counts.
pub struct ChosenWriter {
    /// Parakeet on this server.
    pub parakeet: ReadParakeet,
    /// The companies.
    pub cloud: CloudWriter,
}

impl RequestWriter for ChosenWriter {
    fn write_down(&self, language: String, sound: RequestSound) -> WrittenRequest {
        match (self.parakeet)() {
            Some(parakeet) => parakeet.write_down(language, sound),
            None => self.cloud.write_down(language, sound),
        }
    }
}

/// The names of the people and the assistants in the house.
pub fn names_in_the_house(identity: &Identity, assistants: &AssistantStore) -> Vec<String> {
    let people = identity.list_people().unwrap_or_default();
    let people = people
        .into_iter()
        .filter_map(|person| identity.person_name(&person.id).ok().flatten());
    let assistants = assistants.list().unwrap_or_default();
    people
        .chain(assistants.into_iter().map(|assistant| assistant.name))
        .collect()
}

/// Writes down requests with the chosen company. The choice, the key and the names are read
/// for each request, so a change counts at once: after a switch to the server's own model no
/// more sound leaves the house.
pub struct CloudWriter {
    company: ReadCompany,
    vault: Vault,
    names: ReadNames,
    make: MakeWriter,
    /// When it failed last, and with which key. `None` in a test, which always tries.
    failed: Option<Arc<Mutex<LastFailure>>>,
}

/// When a company failed last, and with which key.
type LastFailure = Option<(Instant, String)>;

impl CloudWriter {
    /// For the voice loop: it leaves a company that failed alone for a while.
    pub fn new(company: ReadCompany, vault: Vault, names: ReadNames, make: MakeWriter) -> Self {
        Self {
            company,
            vault,
            names,
            make,
            failed: Some(Arc::default()),
        }
    }

    /// For the test on the Speech page.
    pub fn always_trying(mut self) -> Self {
        self.failed = None;
        self
    }

    fn rests(&self, key: &str) -> bool {
        self.failed.as_ref().is_some_and(|failed| {
            let failed = failed.lock().unwrap();
            failed
                .as_ref()
                .is_some_and(|(at, with_key)| with_key == key && at.elapsed() < REST_AFTER_FAILURE)
        })
    }
}

impl RequestWriter for CloudWriter {
    fn write_down(&self, language: String, sound: RequestSound) -> WrittenRequest {
        let refuse =
            |message: String| futures::future::ready(Err(PortError::unavailable(message))).boxed();
        let Some(company) = (self.company)() else {
            return refuse("no company is chosen".to_string());
        };
        let title = company.title();
        let Some(key) = company.key(&self.vault) else {
            tracing::warn!("{title} has no key: the server's own model writes down the request");
            return refuse(format!("{title} has no key."));
        };
        if self.rests(&key) {
            return refuse(format!("{title} failed a moment ago."));
        }
        // Only ElevenLabs is given the names.
        let hints = match company {
            WritingCompany::ElevenLabs => word_hints((self.names)()),
            WritingCompany::Deepgram => Vec::new(),
        };
        let (sound, end) = with_its_end(sound);
        let text = (self.make)(company, key.clone(), hints).write_down(language, sound);
        let failed = self.failed.clone();
        // It runs by itself, so the time counts from the end of the sound, also when the text
        // is not waited for yet: a held key can go on for long after a turn.
        let mut work = JoinSet::new();
        work.spawn(async move {
            let too_long = async {
                let frame_count = end.await.unwrap_or_default();
                tokio::time::sleep(longest_wait(frame_count)).await;
            };
            let text = tokio::select! {
                text = text => text,
                () = too_long => Err(PortError::unavailable("no answer in time")),
            };
            text.map_err(|error| {
                tracing::warn!("{title} did not write down a request: {}", error.message);
                let message = match error.kind {
                    PortErrorKind::Refused => format!("{title} refuses the key."),
                    PortErrorKind::Unavailable => format!("{title} cannot be used now."),
                    // It answered, and there was nothing to write down.
                    _ => return error,
                };
                if let Some(failed) = failed {
                    *failed.lock().unwrap() = Some((Instant::now(), key));
                }
                PortError {
                    kind: error.kind,
                    message,
                }
            })
        });
        // Dropping the request drops the set, which stops the work.
        async move {
            match work.join_next().await {
                Some(Ok(text)) => text,
                _ => Err(PortError::other("the writing stopped")),
            }
        }
        .boxed()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use heem_protocol::audio::AudioFrame;

    use super::*;

    /// Refuses the key "wrong", and otherwise writes down the hints it was given.
    struct Company(String, Vec<String>);

    impl RequestWriter for Company {
        fn write_down(&self, _language: String, _sound: RequestSound) -> WrittenRequest {
            let text = match self.0.as_str() {
                "wrong" => Err(PortError::refused("status 401")),
                _ => Ok(self.1.join(",")),
            };
            futures::future::ready(text).boxed()
        }
    }

    fn writer(company: WritingCompany, vault: &Vault, asked: Arc<AtomicUsize>) -> CloudWriter {
        let names = ["Ana", " Heem ", "Ana", "", &"x".repeat(41)].map(str::to_string);
        CloudWriter::new(
            Arc::new(move || Some(company)),
            vault.clone(),
            Arc::new(move || names.to_vec()),
            Arc::new(move |_, key, hints| {
                asked.fetch_add(1, Ordering::SeqCst);
                Box::new(Company(key, hints))
            }),
        )
    }

    async fn write(writer: &CloudWriter) -> Result<String, String> {
        writer
            .write_down("en".into(), RequestSound::Whole(Vec::new()))
            .await
            .map_err(|error| error.message)
    }

    #[tokio::test(start_paused = true)]
    async fn a_company_that_fails_rests_until_a_minute_later_or_another_key() {
        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::open(folder.path().join("vault.json")).unwrap();
        let asked = Arc::new(AtomicUsize::new(0));
        let company = writer(WritingCompany::ElevenLabs, &vault, asked.clone());
        assert_eq!(write(&company).await, Err("ElevenLabs has no key.".into()));

        vault.set("elevenlabs_api_key", "wrong").unwrap();
        let refused = Err("ElevenLabs refuses the key.".to_string());
        assert_eq!(write(&company).await, refused);
        write(&company).await.unwrap_err();
        assert_eq!(asked.load(Ordering::SeqCst), 1, "it was left alone");
        tokio::time::advance(REST_AFTER_FAILURE).await;
        assert_eq!(write(&company).await, refused);

        // The names go along, each once.
        vault.set("elevenlabs_api_key", "good").unwrap();
        assert_eq!(write(&company).await, Ok("Ana,Heem".into()));

        // The test on the Speech page always tries.
        vault.set("elevenlabs_api_key", "wrong").unwrap();
        let test = writer(WritingCompany::ElevenLabs, &vault, asked).always_trying();
        assert_eq!(write(&test).await, refused);
        assert_eq!(write(&test).await, refused);
    }

    /// Takes the connection, and neither the sound nor the time to answer. Holds the first
    /// value for as long as the connection is open.
    #[derive(Default)]
    struct NeverAnswers(Arc<()>);

    impl RequestWriter for NeverAnswers {
        fn write_down(&self, _language: String, sound: RequestSound) -> WrittenRequest {
            let connection = self.0.clone();
            async move {
                let _open = (sound, connection);
                std::future::pending().await
            }
            .boxed()
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_company_that_never_answers_live_sound_rests_too() {
        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::open(folder.path().join("vault.json")).unwrap();
        vault.set("deepgram_api_key", "good").unwrap();
        let company = CloudWriter::new(
            Arc::new(|| Some(WritingCompany::Deepgram)),
            vault,
            Arc::new(Vec::new),
            Arc::new(|_, _, _| Box::new(NeverAnswers::default())),
        );
        let (frames, sound) = mpsc::unbounded();
        let text = company.write_down("en".into(), RequestSound::Live(boxed(sound)));
        frames.unbounded_send(AudioFrame::silence()).unwrap();
        // The person speaks for a while: the time counts from the end.
        tokio::time::sleep(Duration::from_secs(10)).await;
        drop(frames);
        let ended_at = Instant::now();
        let error = text.await.unwrap_err();
        assert_eq!(error.message, "Deepgram cannot be used now.");
        assert_eq!(ended_at.elapsed(), longest_wait(1));
        assert!(company.rests("good"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_company_is_left_also_when_nobody_waits_for_the_text() {
        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::open(folder.path().join("vault.json")).unwrap();
        vault.set("deepgram_api_key", "good").unwrap();
        let open = Arc::new(());
        let connection = open.clone();
        let company = CloudWriter::new(
            Arc::new(|| Some(WritingCompany::Deepgram)),
            vault,
            Arc::new(Vec::new),
            Arc::new(move |_, _, _| Box::new(NeverAnswers(connection.clone()))),
        );
        let connections = || Arc::strong_count(&open);
        let before = connections();

        // A request that is dropped takes its connection along.
        let dropped = company.write_down("en".into(), RequestSound::Whole(Vec::new()));
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(connections(), before + 1);
        drop(dropped);
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(connections(), before);

        // The first turn of a held key: its text is asked for only at the release.
        let (frames, sound) = mpsc::unbounded();
        let text = company.write_down("en".into(), RequestSound::Live(boxed(sound)));
        frames.unbounded_send(AudioFrame::silence()).unwrap();
        drop(frames);
        tokio::time::sleep(longest_wait(1) + Duration::from_millis(1)).await;
        assert_eq!(connections(), before);
        assert!(company.rests("good"));
        text.await.unwrap_err();
    }

    #[test]
    fn the_names_together_are_not_too_long() {
        let names = (10..60).map(|n| format!("{n}{}", "x".repeat(38))).collect();
        assert_eq!(word_hints(names).len(), 25);
    }

    #[tokio::test]
    async fn deepgram_is_not_given_the_names() {
        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::open(folder.path().join("vault.json")).unwrap();
        vault.set("deepgram_api_key", "good").unwrap();
        let company = writer(WritingCompany::Deepgram, &vault, Arc::default());
        assert_eq!(write(&company).await, Ok(String::new()));
    }
}
