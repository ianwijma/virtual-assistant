//! Speaking with a cloud voice, and going on with the server's own voice when it fails.
//!
//! The clause that broke off is spoken again from its start by the server's own voice, and
//! so is everything after it (decision 2212).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::channel::mpsc::unbounded;
use futures::{StreamExt, stream};
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, PortErrorKind, Stream, boxed};
use heem_protocol::audio::FRAME_MS;
use heem_voice::cloud::{
    CartesiaTextToSpeech, DEFAULT_ELEVENLABS_MODEL, ElevenLabsTextToSpeech, FailureReport,
};
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::cloud_voices::CloudCompany;
use crate::vault::Vault;

/// How long a clause waits for the next piece of its sound before the voice counts as failed.
const SOUND_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a voice that failed is left alone, so that not every answer waits for it.
const REST_AFTER_FAILURE: Duration = Duration::from_secs(60);

/// Makes the voice engine of a company with a key.
pub type MakeCloudEngine =
    Arc<dyn Fn(CloudCompany, String, FailureReport) -> Arc<dyn TextToSpeech> + Send + Sync>;

/// The engines of the real companies.
pub fn real_cloud_engines() -> MakeCloudEngine {
    Arc::new(|company, key, report| match company {
        CloudCompany::ElevenLabs => Arc::new(ElevenLabsTextToSpeech::new(key).reporting(report)),
        CloudCompany::Cartesia => Arc::new(CartesiaTextToSpeech::new(key).reporting(report)),
    })
}

/// A voice that runs on this server.
#[derive(Clone)]
pub struct OwnVoice {
    /// Its id.
    pub voice_id: String,
    /// Speaks with it.
    pub engine: Arc<dyn TextToSpeech>,
}

/// The company, its own id of the voice, and the key. The error is for the admin to read.
fn ready_to_speak<'a>(
    vault: &Vault,
    voice_id: &'a str,
) -> Result<(CloudCompany, &'a str, String), String> {
    let (company, id) = CloudCompany::of_voice(voice_id)
        .ok_or_else(|| format!("{voice_id} is not a cloud voice"))?;
    // The id goes into the address that is asked.
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_');
    if id.is_empty() || !id.chars().all(is_plain) {
        return Err(format!("{voice_id} is not a voice of {}", company.title()));
    }
    let key = company
        .key(vault)
        .ok_or_else(|| format!("{} has no key", company.title()))?;
    Ok((company, id, key))
}

/// Speaks with the cloud voice the turn asks for, and with the server's own voice when that
/// fails. The key is read for each answer, so a new or removed key counts at once.
pub struct CloudSpeech {
    vault: Vault,
    make_engine: MakeCloudEngine,
    /// Goes on when the cloud fails. `None` when no voice is installed.
    own_voice: Option<OwnVoice>,
    /// The voices that failed a short while ago, each with its key at that time.
    failed: Arc<Mutex<HashMap<VoiceAndModel, (Instant, String)>>>,
}

/// The id of a voice, and the model it speaks with where one can be chosen: another
/// assistant with that voice may use a model that works.
type VoiceAndModel = (String, String);

fn voice_and_model(voice: &Voice) -> VoiceAndModel {
    let model_name = voice
        .elevenlabs
        .as_ref()
        .map_or(DEFAULT_ELEVENLABS_MODEL, |settings| &settings.model_name);
    (voice.id.clone(), model_name.to_string())
}

impl CloudSpeech {
    /// Cloud voices with the keys in the vault, and the voice that goes on without them.
    pub fn new(vault: Vault, make_engine: MakeCloudEngine, own_voice: Option<OwnVoice>) -> Self {
        Self {
            vault,
            make_engine,
            own_voice,
            failed: Arc::default(),
        }
    }

    fn rests(&self, voice: &Voice, key: &str) -> bool {
        self.failed
            .lock()
            .unwrap()
            .get(&voice_and_model(voice))
            .is_some_and(|(at, with_key)| with_key == key && at.elapsed() < REST_AFTER_FAILURE)
    }
}

#[async_trait::async_trait]
impl TextToSpeech for CloudSpeech {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let (company, id, key) = match ready_to_speak(&self.vault, &voice.id) {
            Ok((_, _, key)) if self.rests(&voice, &key) => {
                return speak_with_own(self.own_voice.as_ref(), &voice.language, clauses).await;
            }
            Ok(ready) => ready,
            Err(reason) => {
                tracing::warn!("the server's own voice speaks: {reason}");
                return speak_with_own(self.own_voice.as_ref(), &voice.language, clauses).await;
            }
        };
        let engine = (self.make_engine)(
            company,
            key.clone(),
            Arc::new(move |error| {
                tracing::warn!("a voice of {} failed: {}", company.title(), error.message);
            }),
        );
        let cloud_voice = Voice {
            id: id.to_string(),
            ..voice.clone()
        };
        let (chunks_tx, chunks_rx) = mpsc::unbounded_channel();
        let own_voice = self.own_voice.clone();
        let failed = self.failed.clone();
        tokio::spawn(async move {
            let Some(rest) = speak_in_cloud(engine, cloud_voice, clauses, &chunks_tx).await else {
                return;
            };
            tracing::warn!("{} failed: the server's own voice goes on", company.title());
            failed
                .lock()
                .unwrap()
                .insert(voice_and_model(&voice), (Instant::now(), key));
            go_on(own_voice, &voice.language, rest, &chunks_tx).await;
        });
        Ok(boxed(stream::unfold(chunks_rx, |mut chunks| async {
            chunks.recv().await.map(|chunk| (chunk, chunks))
        })))
    }
}

/// What a failed cloud voice leaves to be spoken.
struct Rest {
    /// The clauses it did not finish, and those still to come.
    clauses: Stream<'static, Clause>,
    /// How much sound the first of them already got.
    first_spoken_ms: u32,
}

/// Speak in the cloud. `None` when all is spoken or nobody listens any more; otherwise what
/// is left after a failure.
async fn speak_in_cloud(
    engine: Arc<dyn TextToSpeech>,
    voice: Voice,
    mut clauses: Stream<'static, Clause>,
    chunks: &mpsc::UnboundedSender<SpeechChunk>,
) -> Option<Rest> {
    let (to_cloud, for_cloud) = unbounded();
    let started = tokio::select! {
        () = chunks.closed() => return None,
        started = tokio::time::timeout(SOUND_TIMEOUT, engine.speak(voice, boxed(for_cloud))) => started,
    };
    let mut spoken = match started {
        Ok(Ok(spoken)) => spoken,
        failed => {
            if let Ok(Err(error)) = failed {
                tracing::warn!("a cloud voice cannot start: {}", error.message);
            }
            return Some(Rest {
                clauses,
                first_spoken_ms: 0,
            });
        }
    };
    let mut to_cloud = Some(to_cloud);
    // The clauses given to the cloud whose sound is not complete.
    let mut unfinished: VecDeque<Clause> = VecDeque::new();
    let mut first_spoken_ms = 0;
    let mut give_up_at = Instant::now();
    loop {
        if to_cloud.is_none() && unfinished.is_empty() {
            return None;
        }
        tokio::select! {
            () = chunks.closed() => return None,
            clause = clauses.next(), if to_cloud.is_some() => match (clause, &to_cloud) {
                (Some(clause), Some(sender)) => {
                    if unfinished.is_empty() {
                        give_up_at = Instant::now() + SOUND_TIMEOUT;
                    }
                    unfinished.push_back(clause.clone());
                    // A closed stream shows as its end, below.
                    let _ = sender.unbounded_send(clause);
                }
                _ => to_cloud = None,
            },
            chunk = spoken.next() => {
                let Some(chunk) = chunk else { break };
                give_up_at = Instant::now() + SOUND_TIMEOUT;
                if chunk.last {
                    unfinished.retain(|clause| clause.id != chunk.clause);
                    first_spoken_ms = 0;
                } else {
                    first_spoken_ms += chunk.frames.len() as u32 * FRAME_MS;
                }
                if chunks.send(chunk).is_err() {
                    return None;
                }
            }
            () = tokio::time::sleep_until(give_up_at), if !unfinished.is_empty() => {
                tracing::warn!("a cloud voice gives no more sound");
                break;
            }
        }
    }
    let still_to_come = if to_cloud.is_some() {
        clauses
    } else {
        boxed(stream::empty())
    };
    Some(Rest {
        clauses: boxed(stream::iter(unfinished).chain(still_to_come)),
        first_spoken_ms,
    })
}

/// Speak what is left with the server's own voice.
async fn go_on(
    own_voice: Option<OwnVoice>,
    language: &str,
    rest: Rest,
    chunks: &mpsc::UnboundedSender<SpeechChunk>,
) {
    let mut spoken = match speak_with_own(own_voice.as_ref(), language, rest.clauses).await {
        Ok(spoken) => spoken,
        Err(error) => {
            tracing::warn!("the rest is not spoken: {}", error.message);
            return;
        }
    };
    // The word times of a clause count from the start of its sound, and the clause that
    // broke off has some already.
    let mut before_ms = rest.first_spoken_ms;
    let mut restarts = before_ms > 0;
    loop {
        let chunk = tokio::select! {
            () = chunks.closed() => return,
            chunk = spoken.next() => chunk,
        };
        let Some(mut chunk) = chunk else { return };
        chunk.restarts = std::mem::take(&mut restarts);
        if chunk.last {
            let before_ms = std::mem::take(&mut before_ms);
            for word in chunk
                .timings
                .iter_mut()
                .flat_map(|timings| &mut timings.words)
            {
                word.start_ms += before_ms;
            }
        }
        if chunks.send(chunk).is_err() {
            return;
        }
    }
}

async fn speak_with_own(
    own_voice: Option<&OwnVoice>,
    language: &str,
    clauses: Stream<'static, Clause>,
) -> Result<Stream<'static, SpeechChunk>, PortError> {
    let own_voice =
        own_voice.ok_or_else(|| PortError::unavailable("no voice is installed on this server"))?;
    let voice = Voice {
        id: own_voice.voice_id.clone(),
        language: language.to_string(),
        elevenlabs: None,
    };
    own_voice.engine.speak(voice, clauses).await
}

/// A cloud voice for the voice test of the admin panel. It never falls back: when it cannot
/// speak, `speak` gives the reason in words for the admin.
pub struct CloudVoiceTest {
    vault: Vault,
    make_engine: MakeCloudEngine,
}

impl CloudVoiceTest {
    /// With the keys in the vault.
    pub fn new(vault: Vault, make_engine: MakeCloudEngine) -> Self {
        Self { vault, make_engine }
    }
}

#[async_trait::async_trait]
impl TextToSpeech for CloudVoiceTest {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let (company, id, key) =
            ready_to_speak(&self.vault, &voice.id).map_err(PortError::unavailable)?;
        let reason: Arc<Mutex<Option<PortError>>> = Arc::default();
        let told = reason.clone();
        let engine = (self.make_engine)(
            company,
            key,
            Arc::new(move |error| *told.lock().unwrap() = Some(error)),
        );
        let clauses: Vec<Clause> = clauses.collect().await;
        let clause_count = clauses.len();
        let id = id.to_string();
        let voice = Voice { id, ..voice };
        let speaking = async {
            let mut spoken = engine
                .speak(voice, boxed(stream::iter(clauses)))
                .await
                .inspect_err(|error| *reason.lock().unwrap() = Some(error.clone()))?;
            let mut chunks: Vec<SpeechChunk> = Vec::new();
            while let Some(chunk) = spoken.next().await {
                chunks.push(chunk);
            }
            Ok::<_, PortError>(chunks)
        };
        let title = company.title();
        let Ok(spoken) = tokio::time::timeout(SOUND_TIMEOUT * 3, speaking).await else {
            return Err(PortError::unavailable(format!("{title} does not answer.")));
        };
        match spoken {
            Ok(chunks) if chunks.iter().filter(|chunk| chunk.last).count() == clause_count => {
                Ok(boxed(stream::iter(chunks)))
            }
            _ => {
                let kind = reason.lock().unwrap().take().map(|error| {
                    tracing::warn!("the voice test failed: {}", error.message);
                    error.kind
                });
                Err(match kind {
                    Some(PortErrorKind::Refused) => PortError::refused(format!(
                        "{title} refuses. The key is wrong, or its characters are used up."
                    )),
                    _ => {
                        PortError::unavailable(format!("{title} could not speak with this voice."))
                    }
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeTextToSpeech;
    use heem_core::ports::text_to_speech::ElevenLabsSettings;
    use heem_protocol::audio::AudioFrame;

    use super::*;

    /// How a scripted company answers.
    #[derive(Clone, Copy)]
    enum Company {
        /// Speaks one clause, gives half of the second and breaks off.
        BreaksOff,
        /// Takes the clauses and never gives sound.
        Hangs,
        /// Refuses at once.
        Refuses,
    }

    /// Sound of the cloud is loud; the fake voice on the server is silent.
    fn loud(clause: u32, last: bool) -> SpeechChunk {
        SpeechChunk {
            clause,
            frames: vec![AudioFrame {
                samples: vec![9000; heem_protocol::audio::SPEECH_FRAME_SAMPLES],
            }],
            last,
            restarts: false,
            timings: None,
        }
    }

    #[async_trait::async_trait]
    impl TextToSpeech for Company {
        async fn speak(
            &self,
            voice: Voice,
            clauses: Stream<'static, Clause>,
        ) -> Result<Stream<'static, SpeechChunk>, PortError> {
            assert_eq!(voice.id, "sarah");
            match self {
                Self::BreaksOff => Ok(boxed(clauses.take(2).map(|clause| {
                    let whole = clause.id == 0;
                    loud(clause.id, whole)
                }))),
                Self::Hangs => Ok(boxed(stream::pending())),
                Self::Refuses => Err(PortError::refused("status 401")),
            }
        }
    }

    fn vault_with_key(folder: &tempfile::TempDir) -> Vault {
        let vault = Vault::open(folder.path().join("vault.json")).unwrap();
        vault.set("elevenlabs_api_key", "key").unwrap();
        vault
    }

    fn sarah() -> Voice {
        Voice {
            id: "elevenlabs:sarah".into(),
            language: "en".into(),
            ..Voice::default()
        }
    }

    fn three_clauses() -> Stream<'static, Clause> {
        boxed(
            stream::iter(["One.", "Two two.", "Three."])
                .enumerate()
                .map(|(id, text)| Clause {
                    id: id as u32,
                    text: text.into(),
                    ..Clause::default()
                }),
        )
    }

    /// Each chunk as its clause, whether the cloud spoke it, and whether it is the last.
    async fn spoken(engine: &dyn TextToSpeech) -> Vec<(u32, bool, bool)> {
        let chunks = engine.speak(sarah(), three_clauses()).await.unwrap();
        chunks
            .map(|chunk| {
                let is_loud = chunk.frames[0].samples[0] != 0;
                (chunk.clause, is_loud, chunk.last)
            })
            .collect()
            .await
    }

    fn cloud_speech(vault: Vault, company: Company) -> CloudSpeech {
        CloudSpeech::new(
            vault,
            Arc::new(move |_, _, _| Arc::new(company)),
            Some(OwnVoice {
                voice_id: "own".into(),
                engine: Arc::new(FakeTextToSpeech::new()),
            }),
        )
    }

    #[tokio::test(start_paused = true)]
    async fn the_own_voice_goes_on_where_the_cloud_breaks_off() {
        let folder = tempfile::tempdir().unwrap();
        let vault = vault_with_key(&folder);
        let engine = cloud_speech(vault.clone(), Company::BreaksOff);
        let all_own = vec![(0, false, true), (1, false, true), (2, false, true)];

        // The second clause broke off, so it is spoken again and only then complete.
        let expected = vec![
            (0, true, true),
            (1, true, false),
            (1, false, true),
            (2, false, true),
        ];
        assert_eq!(spoken(&engine).await, expected);
        // The voice that failed rests, and is tried again later or with another key.
        assert_eq!(spoken(&engine).await, all_own);
        // Only with that model: another assistant may use one that works.
        let mut with_other_model = sarah();
        with_other_model.elevenlabs = Some(ElevenLabsSettings {
            model_name: "eleven_v4".into(),
            stability_percent: None,
            similarity_percent: None,
        });
        assert!(engine.rests(&sarah(), "key"));
        assert!(!engine.rests(&with_other_model, "key"));
        tokio::time::advance(REST_AFTER_FAILURE).await;
        assert_eq!(spoken(&engine).await, expected);
        vault.set("elevenlabs_api_key", "other").unwrap();
        assert_eq!(spoken(&engine).await, expected);

        for company in [Company::Hangs, Company::Refuses] {
            let engine = cloud_speech(vault.clone(), company);
            assert_eq!(spoken(&engine).await, all_own);
        }
        vault.remove("elevenlabs_api_key").unwrap();
        let engine = cloud_speech(vault, Company::BreaksOff);
        assert_eq!(spoken(&engine).await, all_own);
    }

    #[tokio::test(start_paused = true)]
    async fn the_word_times_count_the_sound_before_the_break() {
        let folder = tempfile::tempdir().unwrap();
        let engine = cloud_speech(vault_with_key(&folder), Company::BreaksOff);
        let chunks = engine.speak(sarah(), three_clauses()).await.unwrap();
        let starts: Vec<Vec<u32>> = chunks
            .filter_map(|chunk| async move { chunk.timings })
            .map(|timings| timings.words.iter().map(|word| word.start_ms).collect())
            .collect()
            .await;
        // "Two two." got one frame of 20 ms in the cloud.
        assert_eq!(starts, [vec![20, 40], vec![0]]);
    }

    /// Keeps its clauses and makes no sound.
    struct KeepsClauses;

    #[async_trait::async_trait]
    impl TextToSpeech for KeepsClauses {
        async fn speak(
            &self,
            _voice: Voice,
            clauses: Stream<'static, Clause>,
        ) -> Result<Stream<'static, SpeechChunk>, PortError> {
            Ok(boxed(clauses.filter_map(|_| async { None })))
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_interruption_stops_the_cloud_and_the_change_to_the_own_voice() {
        // The cloud call hangs, or it was refused and the own voice is making its sound.
        for company in [Company::Hangs, Company::Refuses] {
            let folder = tempfile::tempdir().unwrap();
            let engine = CloudSpeech::new(
                vault_with_key(&folder),
                Arc::new(move |_, _, _| Arc::new(company)),
                Some(OwnVoice {
                    voice_id: "own".into(),
                    engine: Arc::new(KeepsClauses),
                }),
            );
            let (clauses_tx, clauses) = unbounded();
            let mut chunks = engine.speak(sarah(), boxed(clauses)).await.unwrap();
            let clause = Clause {
                id: 0,
                text: "One.".into(),
                ..Clause::default()
            };
            clauses_tx.unbounded_send(clause).unwrap();
            let wait = Duration::from_millis(100);
            assert!(tokio::time::timeout(wait, chunks.next()).await.is_err());
            assert!(!clauses_tx.is_closed());

            // The person talks over the answer: the voice loop drops the sound.
            drop(chunks);
            tokio::time::sleep(wait).await;
            assert!(clauses_tx.is_closed(), "nothing takes clauses any more");
            // An interruption is no failure of the cloud voice.
            let rests = matches!(company, Company::Refuses);
            assert_eq!(engine.rests(&sarah(), "key"), rests);
        }
    }

    /// Lists the real voices and speaks one short sentence with the first of each company.
    #[tokio::test]
    #[ignore = "calls ElevenLabs and Cartesia with ELEVENLABS_API_KEY and CARTESIA_API_KEY"]
    async fn live_a_listed_voice_of_each_company_speaks() {
        use heem_protocol::admin::CloudVoiceState;

        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::open(folder.path().join("vault.json")).unwrap();
        for company in CloudCompany::ALL {
            let name = company.key_secret_name();
            if let Ok(key) = std::env::var(name.to_uppercase()) {
                vault.set(name, &key).unwrap();
            }
        }
        let list = super::super::CloudVoices::new(vault.clone());
        let (voices, companies) = loop {
            let (voices, companies) = list.list();
            if companies
                .iter()
                .all(|one| one.state != CloudVoiceState::Loading)
            {
                break (voices, companies);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        // Without a voice of its own, only the cloud can make the sound.
        let speech = CloudSpeech::new(vault, real_cloud_engines(), None);
        for company in companies {
            let mut own = voices
                .iter()
                .filter(|voice| voice.provider_name == company.provider_name);
            let voice = own.next().expect("a voice").clone();
            println!(
                "{}: {:?}, {} voices, speaks with {}",
                company.provider_name,
                company.state,
                own.count() + 1,
                voice.name
            );
            let clauses = boxed(stream::iter([Clause {
                id: 0,
                text: "Hello there.".into(),
                ..Clause::default()
            }]));
            let voice = Voice {
                id: voice.voice_id,
                language: "en".into(),
                ..Voice::default()
            };
            let chunks: Vec<SpeechChunk> = speech
                .speak(voice, clauses)
                .await
                .expect("speech")
                .collect()
                .await;
            let frames: usize = chunks.iter().map(|chunk| chunk.frames.len()).sum();
            println!("  {} ms of sound", frames as u32 * FRAME_MS);
            assert!(frames > 0 && chunks.last().is_some_and(|chunk| chunk.last));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_voice_test_gives_the_reason_and_never_another_voice() {
        let folder = tempfile::tempdir().unwrap();
        let vault = vault_with_key(&folder);
        for (company, expected) in [
            (Company::Refuses, "ElevenLabs refuses."),
            (Company::Hangs, "ElevenLabs does not answer."),
            (Company::BreaksOff, "ElevenLabs could not speak"),
        ] {
            let test =
                CloudVoiceTest::new(vault.clone(), Arc::new(move |_, _, _| Arc::new(company)));
            let error = test.speak(sarah(), three_clauses()).await.err().unwrap();
            assert!(error.message.starts_with(expected), "{}", error.message);
        }
    }
}
