//! The desktop's voice against the real server, over the real relay core,
//! with no sound hardware: the room is a pair of fakes. A microphone that
//! plays a queued utterance and the speaker's echo, and a speaker that plays
//! in real time.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt;
use heem_bridge::native_network::PinnedNetwork;
use heem_bridge::relay::{RelayCore, SessionEvent, SessionId, connection_url};
use heem_core::fakes::{FakeSpeakerMatcher, FakeTextToSpeech, ScriptedAiProvider};
use heem_core::ports::ai::{AiEvent, StopReason};
use heem_core::ports::sound::{PlaybackPosition, SoundIn, SoundOut};
use heem_core::ports::speaker_match::SpeakerMatcher;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Envelope;
use heem_protocol::audio::{
    AudioFrame, FRAME_SAMPLES, SAMPLE_RATE, SPEECH_FRAME_SAMPLES, SPEECH_SAMPLE_RATE,
};
use heem_protocol::devices::{ApproveDevice, DeviceDone, WaitingDevices};
use heem_protocol::ids::{AssistantId, DeviceId};
use heem_protocol::push_to_talk::{PushToTalk, PushToTalkChange};
use heem_protocol::session::{Capabilities, Welcome};
use heem_protocol::setup::SetupSaved;
use heem_protocol::signin::{Granted, WaitingForApproval};
use heem_protocol::voice::{DeviceState, Played, VoiceState};
use heem_server::assistants::{AssistantFigure, AssistantWakePhrase, NewAssistant};
use heem_server::bootstrap::VoiceEngines;
use heem_server::{RunningServer, ServerConfig, start};
use heem_voice::audio::{f32_to_i16, i16_to_f32, read_wav, resample, to_speech_frames};
use heem_voice::speaker::LocalSpeakerMatcher;
use heem_voice::stream::LoudnessGate;
use heem_voice::stt::LocalSpeechToText;
use heem_voice::tts::{KokoroVoice, LocalTextToSpeech};
use heem_voice::vad::SpeechDetector;
use serde_json::{Value, json};
use tokio::time::MissedTickBehavior;

use crate::storage::DeviceStore;

use super::{DesktopVoice, EchoCancelling, ListeningSwitch, VoiceInbox, VoiceLink, desktop_voice};
use crate::discovery::joined::{SmtpSink, Ui};

/// Frames of speech the fake speech maker gives for each word.
const FRAMES_PER_WORD: usize = 8;

/// A tiny noise maker that gives the same noise on every run.
fn speech_like_noise(seed: u32, samples: usize, amplitude: f32) -> Vec<i16> {
    let mut state = seed;
    (0..samples)
        .map(|n| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (state >> 16) as f32 / 32_768.0 - 1.0;
            // Loud for 0.3 s, quieter for 0.2 s, like syllables.
            let phase = (n as f32 / 16_000.0) * 2.0 * std::f32::consts::PI * 2.0;
            let envelope = 0.55 + 0.45 * phase.sin();
            (noise * envelope * amplitude) as i16
        })
        .collect()
}

/// A recogniser that hears loudness: speech starts after three loud frames,
/// and the turn ends after four quiet frames that follow loud ones. So only
/// real sound in the microphone makes a turn. What the text of a turn is
/// depends on how loud it was (see [`words_for_peak`]), so a turn is
/// transcribed by what was said, not by when it came.
struct LoudnessStt {
    /// The text of every turn that ended, in order, over all streams.
    heard: Arc<Mutex<Vec<String>>>,
    /// What a turn of request loudness says.
    request_words: &'static str,
}

/// The loudness of what the person says: a request and a stop.
pub(crate) const REQUEST_AMPLITUDE: f32 = 6000.0;
const STOP_AMPLITUDE: f32 = 12000.0;

/// The text of a turn by its loudest sample. The bands are far apart so the
/// echo canceller's change of loudness does not move a turn into another
/// band. Anything quieter than a request is the echo of the speaker.
fn words_for_peak(peak: i32, request_words: &'static str) -> &'static str {
    if peak > 9000 {
        "stop"
    } else if peak > 4000 {
        request_words
    } else {
        "echo"
    }
}

/// Where one recogniser stream has got to.
struct Hearing {
    audio: Stream<'static, AudioFrame>,
    peak: i32,
    loud_frames: usize,
    quiet_frames: usize,
    queued: VecDeque<SttEvent>,
    heard: Arc<Mutex<Vec<String>>>,
    request_words: &'static str,
    /// The audio has ended: the turn then ended with it.
    audio_ended: bool,
}

impl Hearing {
    /// A turn of speech ends: its words are noted and given.
    fn end_turn(&mut self) {
        let text = words_for_peak(self.peak, self.request_words);
        self.heard.lock().unwrap().push(text.to_string());
        self.queued.push_back(SttEvent::EndOfTurn {
            text: text.to_string(),
        });
        self.peak = 0;
        self.loud_frames = 0;
        self.quiet_frames = 0;
    }
}

#[async_trait::async_trait]
impl SpeechToText for LoudnessStt {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let hearing = Hearing {
            audio,
            peak: 0,
            loud_frames: 0,
            quiet_frames: 0,
            queued: VecDeque::new(),
            heard: self.heard.clone(),
            request_words: self.request_words,
            audio_ended: false,
        };
        Ok(boxed(futures::stream::unfold(
            hearing,
            |mut hearing| async move {
                loop {
                    if let Some(event) = hearing.queued.pop_front() {
                        return Some((event, hearing));
                    }
                    if hearing.audio_ended {
                        return None;
                    }
                    let Some(frame) = hearing.audio.next().await else {
                        // As the real recognisers do: the end of the audio
                        // ends the turn that is on.
                        hearing.audio_ended = true;
                        if hearing.loud_frames >= 3 {
                            hearing.end_turn();
                        }
                        continue;
                    };
                    let loud = frame.samples.iter().any(|s| s.unsigned_abs() > 500);
                    if loud {
                        hearing.loud_frames += 1;
                        hearing.quiet_frames = 0;
                        let loudest = frame.samples.iter().map(|s| i32::from(*s).abs()).max();
                        hearing.peak = hearing.peak.max(loudest.unwrap_or(0));
                        if hearing.loud_frames == 3 {
                            hearing.queued.push_back(SttEvent::SpeechStarted);
                        }
                    } else if hearing.loud_frames >= 3 {
                        hearing.quiet_frames += 1;
                        if hearing.quiet_frames == 4 {
                            hearing.end_turn();
                        }
                    }
                }
            },
        )))
    }
}

/// A speech maker whose frames are speech-like noise, with the word times
/// of the fake one stretched to match.
/// It can hold back every clause after the first for a while.
struct NoisySpeech {
    speech: FakeTextToSpeech,
    hold_after_first: Option<Duration>,
}

#[async_trait::async_trait]
impl TextToSpeech for NoisySpeech {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let chunks = self.speech.speak(voice, clauses).await?;
        let hold = self.hold_after_first;
        Ok(boxed(chunks.then(move |mut chunk| async move {
            if let Some(hold) = hold
                && chunk.clause >= 1
            {
                tokio::time::sleep(hold).await;
            }
            let words = chunk.frames.len();
            let samples = words * FRAMES_PER_WORD * FRAME_SAMPLES;
            let noise = speech_like_noise(chunk.clause + 1, samples, 3000.0);
            let speech = resample(&i16_to_f32(&noise), SAMPLE_RATE, SPEECH_SAMPLE_RATE);
            chunk.frames = to_speech_frames(&f32_to_i16(&speech));
            if let Some(timings) = &mut chunk.timings {
                for word in &mut timings.words {
                    word.start_ms *= FRAMES_PER_WORD as u32;
                }
            }
            chunk
        })))
    }
}

#[derive(Default)]
pub(crate) struct RoomState {
    /// Queued to the speaker, not yet played.
    to_play: VecDeque<i16>,
    /// Samples played since the speaker was last stopped.
    played_since_stop: u64,
    /// Samples played over the whole run.
    played_total: u64,
    /// Of those, the samples that are not near silence.
    pub(crate) loud_played: u64,
    /// The last frames the speaker played, newest at the back.
    recent: VecDeque<Vec<i16>>,
    /// What the person will say, the samples not yet heard by the microphone.
    person: VecDeque<i16>,
    /// How often the speaker was stopped.
    stops: usize,
    /// What the speaker had played since its last stop, at each stop.
    played_at_stop: Vec<u64>,
    /// How often the microphone was opened.
    pub(crate) opens: usize,
    /// Microphone streams that are open now. The speaker runs on the
    /// microphone's tick while one is; with none, it has a tick of its own.
    pub(crate) mics_open: usize,
    /// Whether the speaker's own tick runs.
    speaker_ticking: bool,
}

/// Counts a microphone stream as open until it is dropped.
struct OpenMicrophone(Arc<Mutex<RoomState>>);

impl Drop for OpenMicrophone {
    fn drop(&mut self) {
        self.0.lock().unwrap().mics_open -= 1;
    }
}

/// The room: a speaker that plays in real time, and a microphone that hears
/// the person and the speaker's echo. Both run on the 20 ms tick of the
/// microphone.
#[derive(Clone, Default)]
pub(crate) struct Room {
    state: Arc<Mutex<RoomState>>,
}

impl Room {
    pub(crate) fn state(&self) -> std::sync::MutexGuard<'_, RoomState> {
        self.state.lock().unwrap()
    }

    /// The person speaks: this much loud speech, then silence.
    pub(crate) fn person_says(&self, seed: u32, frames: usize, amplitude: f32) {
        self.state()
            .person
            .extend(speech_like_noise(seed, frames * FRAME_SAMPLES, amplitude));
    }

    pub(crate) fn played_total(&self) -> u64 {
        self.state().played_total
    }

    /// The person plays this recording into the microphone, then is silent.
    pub(crate) fn person_plays(&self, samples: &[i16]) {
        self.state().person.extend(samples.iter().copied());
    }

    /// The person stops: what the microphone has not heard yet is dropped (a
    /// closed microphone does not take it up).
    pub(crate) fn person_goes_quiet(&self) {
        self.state().person.clear();
    }

    /// The person's sound that the microphone has not heard yet.
    pub(crate) fn person_pending(&self) -> usize {
        self.state().person.len()
    }

    /// How often the speaker was stopped.
    pub(crate) fn stops(&self) -> usize {
        self.state().stops
    }
}

/// One 20 ms of the speaker: it plays what is queued. Gives the echo of what
/// it played 40 ms ago, as the microphone hears it.
fn speaker_tick(state: &mut RoomState) -> Vec<i16> {
    let take = state.to_play.len().min(SPEECH_FRAME_SAMPLES);
    let mut played: Vec<i16> = state.to_play.drain(..take).collect();
    state.played_since_stop += take as u64;
    state.played_total += take as u64;
    state.loud_played += played.iter().filter(|s| s.unsigned_abs() > 100).count() as u64;
    played.resize(SPEECH_FRAME_SAMPLES, 0);
    state.recent.push_back(played);
    while state.recent.len() > 4 {
        state.recent.pop_front();
    }
    if state.recent.len() < 4 {
        return vec![0; FRAME_SAMPLES];
    }
    // The second frame is the echo. It is brought to the microphone's rate with the
    // frames around it, so that it goes on smoothly from tick to tick.
    let around: Vec<i16> = state.recent.iter().take(3).flatten().copied().collect();
    let heard = resample(&i16_to_f32(&around), SPEECH_SAMPLE_RATE, SAMPLE_RATE);
    f32_to_i16(&heard[FRAME_SAMPLES..2 * FRAME_SAMPLES])
}

/// One 20 ms of the room: the speaker plays, the microphone hears the person
/// and the echo of what the speaker played 40 ms ago.
fn room_tick(room: &Mutex<RoomState>) -> AudioFrame {
    let mut state = room.lock().unwrap();
    let echo = speaker_tick(&mut state);
    let heard = state.person.len().min(FRAME_SAMPLES);
    let mut person: Vec<i16> = state.person.drain(..heard).collect();
    person.resize(FRAME_SAMPLES, 0);
    let samples = person
        .iter()
        .zip(&echo)
        .map(|(&person, &echo)| (i32::from(person) + i32::from(echo) / 2) as i16)
        .collect();
    AudioFrame { samples }
}

#[async_trait::async_trait]
impl SoundIn for Room {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        {
            let mut state = self.state();
            state.opens += 1;
            state.mics_open += 1;
        }
        let open = OpenMicrophone(self.state.clone());
        let mut interval = tokio::time::interval(Duration::from_millis(20));
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Ok(boxed(futures::stream::unfold(
            (interval, self.state.clone(), open),
            |(mut interval, state, open)| async move {
                interval.tick().await;
                let frame = room_tick(&state);
                Some((frame, (interval, state, open)))
            },
        )))
    }
}

#[async_trait::async_trait]
impl SoundOut for Room {
    async fn play(&self, frames: Vec<AudioFrame>) -> Result<(), PortError> {
        let mut state = self.state();
        for frame in frames {
            state.to_play.extend(frame.samples);
        }
        // A speaker plays on with the microphone closed: it has a tick of its
        // own while nothing else runs it.
        if !state.speaker_ticking {
            state.speaker_ticking = true;
            let room = self.state.clone();
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_millis(20));
                interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
                loop {
                    interval.tick().await;
                    let mut state = room.lock().unwrap();
                    if state.to_play.is_empty() {
                        state.speaker_ticking = false;
                        return;
                    }
                    if state.mics_open == 0 {
                        speaker_tick(&mut state);
                    }
                }
            });
        }
        Ok(())
    }

    async fn stop(&self) -> PlaybackPosition {
        let mut state = self.state();
        state.to_play.clear();
        let played = state.played_since_stop;
        state.played_at_stop.push(played);
        state.played_since_stop = 0;
        state.stops += 1;
        PlaybackPosition {
            samples_played: played,
            output_delay_ms: 0,
        }
    }

    fn position(&self) -> PlaybackPosition {
        PlaybackPosition {
            samples_played: self.state().played_since_stop,
            output_delay_ms: 0,
        }
    }
}

/// What the voice reported, and how often the speaker had been stopped when
/// it did.
struct Report {
    played: Played,
    stops_before: usize,
}

/// The relay as the voice's link, which notes what the voice reported.
pub(crate) struct RecordingLink {
    pub(crate) relay: Arc<RelayCore>,
    room: Room,
    played: Mutex<Vec<Report>>,
    /// Binary messages sent to the server.
    pub(crate) binaries: AtomicUsize,
    /// The push-to-talk changes sent to the server, in order.
    push_to_talk: Mutex<Vec<PushToTalkChange>>,
}

impl RecordingLink {
    /// The push-to-talk changes sent to the server so far.
    pub(crate) fn push_to_talk_changes(&self) -> Vec<PushToTalkChange> {
        self.push_to_talk.lock().unwrap().clone()
    }

    /// The reports that said the speech was stopped.
    pub(crate) fn stop_reports(&self) -> Vec<(Played, usize)> {
        self.played
            .lock()
            .unwrap()
            .iter()
            .filter(|report| report.played.playback_stopped)
            .map(|report| (report.played.clone(), report.stops_before))
            .collect()
    }
}

#[async_trait::async_trait]
impl VoiceLink for RecordingLink {
    async fn send_binary(&self, session: SessionId, bytes: Vec<u8>) -> bool {
        self.binaries.fetch_add(1, Ordering::SeqCst);
        self.relay.send_binary(session, bytes).await
    }

    async fn send_played(&self, session: SessionId, played: Played) -> bool {
        self.played.lock().unwrap().push(Report {
            played: played.clone(),
            stops_before: self.room.stops(),
        });
        self.relay.send_message_in(session, &played).await
    }

    async fn send_push_to_talk(&self, session: SessionId, change: PushToTalkChange) -> bool {
        self.push_to_talk.lock().unwrap().push(change);
        self.relay
            .send_message_in(session, &PushToTalk { change })
            .await
    }

    async fn end_conversation(&self, session: SessionId) -> bool {
        self.relay.end_conversation(session).await
    }
}

/// What a desk's server runs on: the wake phrase, the scripted answers (the
/// AI provider is always scripted), the speech engines, and where the text of
/// every heard turn is noted.
pub(crate) struct Script {
    wake_phrase: String,
    /// The shipped figure the assistant has (for example `bee`), if any.
    figure: Option<String>,
    answers: Vec<Vec<AiEvent>>,
    engines: VoiceEngines,
    heard: Arc<Mutex<Vec<String>>>,
}

/// What the server told the desktop that a test wants to see again, as the
/// text of its envelope came in: the kind, the body, and when.
#[derive(Clone, Debug)]
pub(crate) struct ServerEvent {
    /// Milliseconds since the desk started.
    pub(crate) at_ms: u64,
    /// The message name, for example `character.tag`.
    pub(crate) kind: String,
    /// The message's own fields, as the server sent them.
    pub(crate) body: Value,
}

/// The messages the desk notes besides the voice states.
const NOTED_KINDS: [&str; 4] = [
    "voice.state",
    "character.tag",
    "speaker.recognised",
    "speaker.guest",
];

/// How a desk's desktop registers with the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Registration {
    /// A personal device of the person who signs in: every turn is theirs.
    Personal,
    /// A household device in a room, approved by a person's own desktop: who
    /// spoke is told by the voice.
    Household,
}

/// A person's own desktop: a real core of the app, signed in as the person.
pub(crate) struct PersonDesktop {
    pub(crate) ui: Ui,
    pub(crate) store: Arc<DeviceStore>,
    pub(crate) granted: Granted,
    _dir: tempfile::TempDir,
}

impl PersonDesktop {
    /// The first desktop of the household: sets the mail account up and signs
    /// in. The first person is the admin.
    pub(crate) async fn first(server: &RunningServer, sink: &SmtpSink) -> Self {
        Self::sign_in(server, sink, true).await
    }

    /// Another desktop of the same person, with its own folder: signs in with
    /// a code mailed to the same address.
    pub(crate) async fn another(server: &RunningServer, sink: &SmtpSink) -> Self {
        Self::sign_in(server, sink, false).await
    }

    async fn sign_in(server: &RunningServer, sink: &SmtpSink, first: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (core, store) = crate::relay_core_with(dir.path(), crate::VoiceTaps::default())
            .expect("the app's core starts");
        let mut ui = Ui::over(Arc::new(core));
        ui.connect(
            &format!("127.0.0.1:{}", server.https_addr.port()),
            Some(&server.server_key_fingerprint),
        )
        .await;
        let granted = if first {
            register_desktop(&mut ui, sink).await
        } else {
            sign_in_desktop(&mut ui, sink).await
        };
        store
            .keep_signed_in_device(&granted.device, now_ms())
            .unwrap();
        Self {
            ui,
            store,
            granted,
            _dir: dir,
        }
    }
}

/// The time now, in milliseconds since 1970.
pub(crate) fn now_ms() -> i64 {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

/// A server with a signed-in desktop whose voice runs on a fake room.
pub(crate) struct Desk {
    pub(crate) server: RunningServer,
    pub(crate) room: Room,
    pub(crate) link: Arc<RecordingLink>,
    pub(crate) switch: ListeningSwitch,
    /// The desktop's device id on the server.
    pub(crate) device: DeviceId,
    /// The assistant the scripted server runs.
    pub(crate) assistant: AssistantId,
    /// The person's own desktop that approved a household desk.
    pub(crate) person_desktop: Option<PersonDesktop>,
    /// The messages of `NOTED_KINDS` the server sent, in order.
    events: Arc<Mutex<Vec<ServerEvent>>>,
    /// What the server said about the device's state, in order.
    states: Arc<Mutex<Vec<DeviceState>>>,
    /// Frames of speech the server sent.
    speech_frames: Arc<AtomicUsize>,
    /// The text of every turn the recogniser heard, in order.
    heard: Arc<Mutex<Vec<String>>>,
    _data: tempfile::TempDir,
    /// The app core's data folder, when the desktop runs through the app.
    client_data: Option<tempfile::TempDir>,
    _sink: SmtpSink,
    _ui: Ui,
}

/// A server on ports of its own with a household assistant on this wake
/// phrase, the scripted answers and the speech engines.
async fn start_server(
    wake_phrase: &str,
    figure: Option<&str>,
    answers: Vec<Vec<AiEvent>>,
    engines: VoiceEngines,
) -> (RunningServer, tempfile::TempDir, SmtpSink, AssistantId) {
    let data = tempfile::tempdir().unwrap();
    let mut config = ServerConfig::new(data.path());
    config.https_port = 0;
    config.http_port = 0;
    config.announce_on_mdns = false;
    let server = start(config).await.expect("the server starts");
    let sink = SmtpSink::start().await;

    let assistant = server
        .state
        .assistants
        .create(NewAssistant {
            wake_phrases: vec![AssistantWakePhrase {
                phrase: wake_phrase.to_string(),
                other_spellings: Vec::new(),
            }],
            figure: figure.map(|figure_id| AssistantFigure {
                figure_id: figure_id.to_string(),
                choices: std::collections::BTreeMap::new(),
            }),
            ..NewAssistant::default_household("Jeff", "scripted", "test-model")
        })
        .unwrap();
    let provider = Arc::new(ScriptedAiProvider::new(answers));
    server
        .state
        .conversations
        .providers()
        .insert("scripted", provider);
    server.state.voice.set_engines(engines);
    (server, data, sink, assistant.id)
}

/// Set the mail account up, sign in and register the desktop, as the pages do.
async fn register_desktop(ui: &mut Ui, sink: &SmtpSink) -> Granted {
    let _: SetupSaved = ui
        .ask(
            "setup.mail_account",
            json!({
                "host": "127.0.0.1",
                "port": sink.port,
                "security": "none",
                "username": "",
                "password": "",
                "from_address": "heem@example.org",
            }),
        )
        .await;
    sign_in_desktop(ui, sink).await
}

/// Sign in with a mailed code and register as a personal desktop.
async fn sign_in_desktop(ui: &mut Ui, sink: &SmtpSink) -> Granted {
    ui.sign_in(sink).await;
    ui.ask(
        "signin.register",
        json!({
            "kind": "personal",
            "form": "desktop",
            "name": "Study desk",
            "capabilities": {
                "screen": true,
                "text_input": true,
                "microphone": true,
                "speaker": true,
            },
        }),
    )
    .await
}

/// The person who signed in has a recorded voice: without one the wake word of their own
/// desktop is refused. The fake matcher takes every voice as theirs.
fn record_voice(server: &RunningServer, granted: &Granted) {
    let person = granted.person.clone().expect("a personal desktop");
    server
        .state
        .database
        .with(|connection| {
            connection.execute(
                "INSERT INTO voiceprints (person_id, voiceprint_bytes) VALUES (?1, x'01')",
                [&person.0],
            )
        })
        .unwrap();
}

/// Register as a household device and have `admin`, a signed-in admin's
/// desktop, approve it. Gives what the device is granted.
async fn register_household_desktop(ui: &mut Ui, admin: &mut Ui) -> Granted {
    let _: WaitingForApproval = ui
        .ask(
            "signin.register",
            json!({
                "kind": "household",
                "form": "desktop",
                "name": "Kitchen desk",
                "room": "Kitchen",
                "capabilities": {
                    "screen": true,
                    "text_input": true,
                    "microphone": true,
                    "speaker": true,
                },
            }),
        )
        .await;
    let waiting: WaitingDevices = admin.ask("devices.list_waiting", json!({})).await;
    let approve = ApproveDevice {
        device: waiting.devices[0].device.clone(),
    };
    let _: DeviceDone = admin
        .ask("devices.approve", serde_json::to_value(approve).unwrap())
        .await;
    ui.expect::<Granted>().await.0
}

impl Desk {
    async fn start(echo: EchoCancelling) -> Self {
        Self::start_holding(echo, None).await
    }

    /// `hold_after_first`: how long the speech maker holds back each clause
    /// after the first.
    async fn start_holding(echo: EchoCancelling, hold_after_first: Option<Duration>) -> Self {
        Self::start_with(echo, hold_after_first, true).await
    }

    /// `listening`: whether listening is switched on at the start.
    async fn start_with(
        echo: EchoCancelling,
        hold_after_first: Option<Duration>,
        listening: bool,
    ) -> Self {
        Self::start_scripted(echo, listening, Self::standard_script(hold_after_first)).await
    }

    /// The scripted server of most tests: "Hey Jeff", a long answer and a
    /// short one, a recogniser that hears by loudness.
    pub(crate) fn standard_script(hold_after_first: Option<Duration>) -> Script {
        Self::standard_script_saying(hold_after_first, ANSWER)
    }

    /// The standard script, but a turn of request loudness says `request_words`
    /// (words without the wake phrase, for a held push-to-talk key).
    pub(crate) fn standard_script_saying(
        hold_after_first: Option<Duration>,
        request_words: &'static str,
    ) -> Script {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let text = |piece: &str| AiEvent::Text(piece.to_string());
        let answer = |pieces: &[&str]| {
            let mut events: Vec<AiEvent> = pieces.iter().map(|piece| text(piece)).collect();
            events.push(AiEvent::Done {
                stop: StopReason::Finished,
            });
            events
        };
        Script {
            wake_phrase: "Hey Jeff".to_string(),
            figure: None,
            answers: vec![
                answer(&[
                    "It is half past three. ",
                    "Enjoy the rest of the afternoon. ",
                    "The sun is out today, and the garden looks lovely.",
                ]),
                answer(&["Tomorrow looks sunny."]),
            ],
            engines: VoiceEngines {
                speech_to_text: Arc::new(LoudnessStt {
                    heard: heard.clone(),
                    request_words,
                }),
                text_to_speech: Arc::new(NoisySpeech {
                    speech: FakeTextToSpeech::new(),
                    hold_after_first,
                }),
                speaker_matcher: Arc::new(FakeSpeakerMatcher::of_first_enrolled()),
                speech_gate: Arc::new(|| Box::new(LoudnessGate)),
            },
            heard,
        }
    }

    /// A desk on the given engines and scripted answers.
    async fn start_scripted(echo: EchoCancelling, listening: bool, script: Script) -> Self {
        let Script {
            wake_phrase,
            figure,
            answers,
            engines,
            heard,
        } = script;
        let (server, data, sink, assistant) =
            start_server(&wake_phrase, figure.as_deref(), answers, engines).await;
        let room = Room::default();
        let (inbox, switch, voice): (VoiceInbox, ListeningSwitch, DesktopVoice) =
            desktop_voice(Arc::new(room.clone()), Arc::new(room.clone()), echo);
        if listening {
            switch.set(true);
        }
        let states = Arc::new(Mutex::new(Vec::new()));
        let speech_frames = Arc::new(AtomicUsize::new(0));
        let network = Arc::new(PinnedNetwork::new(Some(
            server.server_key_fingerprint.clone(),
        )));
        let address = connection_url(&format!("127.0.0.1:{}", server.https_addr.port()));
        let relay = Arc::new(
            RelayCore::new(network, address)
                .with_capabilities(Capabilities {
                    screen: true,
                    text_input: true,
                    microphone: true,
                    speaker: true,
                    ..Capabilities::default()
                })
                .with_server_message_observer({
                    let states = states.clone();
                    let inbox = inbox.clone();
                    move |text| {
                        if let Ok(envelope) = Envelope::from_json(text)
                            && let Some(Ok(state)) = envelope.decode::<VoiceState>()
                        {
                            states.lock().unwrap().push(state.state);
                        }
                        inbox.on_server_text(text);
                    }
                })
                .with_session_observer({
                    let inbox = inbox.clone();
                    move |event| inbox.on_session_event(event)
                })
                .with_binary_observer({
                    let speech_frames = speech_frames.clone();
                    move |bytes| {
                        speech_frames.fetch_add(1, Ordering::SeqCst);
                        inbox.on_server_binary(bytes);
                    }
                }),
        );
        let mut ui = Ui::over(relay.clone());
        let _: (Welcome, _) = ui.expect().await;
        let granted = register_desktop(&mut ui, &sink).await;
        record_voice(&server, &granted);

        let link = Arc::new(RecordingLink {
            relay,
            room: room.clone(),
            played: Mutex::new(Vec::new()),
            binaries: AtomicUsize::new(0),
            push_to_talk: Mutex::new(Vec::new()),
        });
        tokio::spawn(voice.run(link.clone()));
        Self {
            server,
            room,
            link,
            switch,
            device: granted.device,
            assistant,
            person_desktop: None,
            events: Arc::new(Mutex::new(Vec::new())),
            states,
            speech_frames,
            heard,
            _data: data,
            client_data: None,
            _sink: sink,
            _ui: ui,
        }
    }

    /// A desk whose desktop is started through the app's own wiring: the
    /// app's `voice_taps` and its real relay core (device store, sync,
    /// figures, pinned network), a page that connects with `session.connect`,
    /// and the voice run on the core as `relay_bridge` does. Only the Tauri
    /// `App` (window, timers) is left out, and listening is switched on by the
    /// test. The core's link is wrapped in a `RecordingLink` to see the stop
    /// reports; the taps are wrapped to see the server's states and speech.
    async fn start_through_app(script: Script) -> Self {
        let (desk, _store) = Self::start_through_app_unswitched(script).await;
        desk.switch.set(true);
        desk
    }

    /// Like [`Desk::start_through_app`], but listening is left as it is (off)
    /// and the app's device store is given, so a test can put its own
    /// listening control on the switch.
    pub(crate) async fn start_through_app_unswitched(script: Script) -> (Self, Arc<DeviceStore>) {
        Self::start_app(script, Registration::Personal).await
    }

    /// Like [`Desk::start_through_app_unswitched`], with the desk a household
    /// device in a room. A person's own desktop signs in first (the admin) and
    /// approves it, so the voice tells who spoke, and listening is switched on.
    pub(crate) async fn start_through_app_household(script: Script) -> (Self, Arc<DeviceStore>) {
        let (desk, store) = Self::start_app(script, Registration::Household).await;
        desk.switch.set(true);
        (desk, store)
    }

    async fn start_app(script: Script, registration: Registration) -> (Self, Arc<DeviceStore>) {
        let Script {
            wake_phrase,
            figure,
            answers,
            engines,
            heard,
        } = script;
        let (server, data, sink, assistant) =
            start_server(&wake_phrase, figure.as_deref(), answers, engines).await;
        let room = Room::default();
        let (mut taps, voice, switch) = crate::voice_taps(
            Arc::new(room.clone()),
            Arc::new(room.clone()),
            EchoCancelling::On,
        );
        let states = Arc::new(Mutex::new(Vec::new()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let started = Instant::now();
        let speech_frames = Arc::new(AtomicUsize::new(0));
        let text = taps.text.take().expect("the app taps the text");
        taps.text = Some(Box::new({
            let states = states.clone();
            let events = events.clone();
            move |text_in, stored| {
                if let Ok(envelope) = Envelope::from_json(text_in) {
                    if let Some(Ok(state)) = envelope.decode::<VoiceState>() {
                        states.lock().unwrap().push(state.state);
                    }
                    if NOTED_KINDS.contains(&envelope.kind.as_str()) {
                        events.lock().unwrap().push(ServerEvent {
                            at_ms: started.elapsed().as_millis() as u64,
                            kind: envelope.kind,
                            body: envelope.body,
                        });
                    }
                }
                text(text_in, stored);
            }
        }));
        let binary = taps.binary.take().expect("the app taps the binary");
        taps.binary = Some(Box::new({
            let speech_frames = speech_frames.clone();
            move |bytes| {
                speech_frames.fetch_add(1, Ordering::SeqCst);
                binary(bytes);
            }
        }));
        let client_data = tempfile::tempdir().unwrap();
        let (core, store) =
            crate::relay_core_with(client_data.path(), taps).expect("the app's core starts");
        let core = Arc::new(core);
        let link = Arc::new(RecordingLink {
            relay: core.clone(),
            room: room.clone(),
            played: Mutex::new(Vec::new()),
            binaries: AtomicUsize::new(0),
            push_to_talk: Mutex::new(Vec::new()),
        });
        // What the app hands its pages: each report of how much was heard.
        let voice = voice.with_heard_watcher({
            let events = events.clone();
            move |played, _loudness| {
                events.lock().unwrap().push(ServerEvent {
                    at_ms: started.elapsed().as_millis() as u64,
                    kind: "voice.played".to_string(),
                    body: serde_json::to_value(played).unwrap(),
                });
            }
        });
        tokio::spawn(voice.run(link.clone()));
        let mut ui = Ui::over(core);
        ui.connect(
            &format!("127.0.0.1:{}", server.https_addr.port()),
            Some(&server.server_key_fingerprint),
        )
        .await;
        let (device, person_desktop) = match registration {
            Registration::Personal => {
                let granted = register_desktop(&mut ui, &sink).await;
                record_voice(&server, &granted);
                (granted.device, None)
            }
            Registration::Household => {
                let mut person = PersonDesktop::first(&server, &sink).await;
                let granted = register_household_desktop(&mut ui, &mut person.ui).await;
                // As the app does when the relay tells it the device's id.
                store
                    .keep_signed_in_device(&granted.device, now_ms())
                    .unwrap();
                (granted.device, Some(person))
            }
        };
        let desk = Self {
            server,
            room,
            link,
            switch,
            device,
            assistant,
            person_desktop,
            events,
            states,
            speech_frames,
            heard,
            _data: data,
            client_data: Some(client_data),
            _sink: sink,
            _ui: ui,
        };
        (desk, store)
    }

    /// The app core's data folder. Only a desk through the app has one.
    pub(crate) fn client_data_path(&self) -> PathBuf {
        self.client_data
            .as_ref()
            .expect("the desk runs through the app")
            .path()
            .to_path_buf()
    }

    pub(crate) fn states(&self) -> Vec<DeviceState> {
        self.states.lock().unwrap().clone()
    }

    /// The noted messages of the server (`NOTED_KINDS`), in the order they came.
    pub(crate) fn events(&self) -> Vec<ServerEvent> {
        self.events.lock().unwrap().clone()
    }

    /// The mail server the household signs in with.
    pub(crate) fn sink(&self) -> &SmtpSink {
        &self._sink
    }

    /// The page of the desk's desktop: it asks the core what the page asks.
    pub(crate) fn ui(&mut self) -> &mut Ui {
        &mut self._ui
    }

    /// The states from the first `Speaking` on.
    pub(crate) fn states_while_answering(&self) -> Vec<DeviceState> {
        let states = self.states();
        match states
            .iter()
            .position(|state| *state == DeviceState::Speaking)
        {
            Some(from) => states[from..].to_vec(),
            None => Vec::new(),
        }
    }

    /// The speaker has played all the speech the server sent.
    pub(crate) fn speaker_caught_up(&self) -> bool {
        let sent = self.speech_frames.load(Ordering::SeqCst) as u64;
        sent > 0 && self.room.played_total() >= sent * SPEECH_FRAME_SAMPLES as u64
    }

    /// The text of the turns heard so far.
    pub(crate) fn heard(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }

    /// The server has left `Speaking` after it started.
    pub(crate) fn answer_over(&self) -> bool {
        self.states_while_answering()
            .iter()
            .any(|state| *state != DeviceState::Speaking)
    }
}

/// Wait until `done` holds, at most `limit`. Gives whether it held.
pub(crate) async fn wait_for(limit: Duration, done: impl Fn() -> bool) -> bool {
    let until = Instant::now() + limit;
    while !done() {
        if Instant::now() >= until {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    true
}

const ANSWER: &str = "Hey Jeff, what time is it";

/// The same request said with a held push-to-talk key: no wake phrase.
pub(crate) const HELD_WORDS: &str = "what time is it";

/// Samples in one second of the assistant's speech.
pub(crate) const ONE_SECOND: u64 = SPEECH_SAMPLE_RATE as u64;

/// Samples in the whole scripted answer: its 21 words, each of a few frames.
pub(crate) const ANSWER_SAMPLES: u64 = (21 * FRAMES_PER_WORD * SPEECH_FRAME_SAMPLES) as u64;

#[tokio::test(flavor = "multi_thread")]
async fn wake_word_speech_gets_the_reply_on_the_speaker_and_its_echo_does_not_wake_it() {
    let desk = Desk::start(EchoCancelling::On).await;
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);

    assert!(
        wait_for(Duration::from_secs(15), || desk.answer_over()
            && desk.speaker_caught_up())
        .await,
        "the answer plays out: {:?}, {} frames, {} samples played",
        desk.states(),
        desk.speech_frames.load(Ordering::SeqCst),
        desk.room.played_total(),
    );
    // A moment more, in case the echo wakes it after the end.
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert!(
        desk.speech_frames.load(Ordering::SeqCst) >= 150,
        "a long answer was sent"
    );
    assert_eq!(desk.heard(), vec![ANSWER], "only the request was heard");
    let states = desk.states_while_answering();
    assert!(
        !states.contains(&DeviceState::Listening),
        "the answer's own sound did not wake it: {states:?}"
    );
    assert_eq!(desk.room.played_total(), ANSWER_SAMPLES, "the whole answer");
    desk.server.shutdown().await;
}

// The control: without echo cancelling the answer's own sound is heard.
#[tokio::test(flavor = "multi_thread")]
async fn without_echo_cancelling_the_reply_wakes_it() {
    let desk = Desk::start(EchoCancelling::Off).await;
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);

    let echo_heard = || desk.heard().iter().any(|text| text == "echo");
    wait_for(Duration::from_secs(15), || {
        echo_heard() || (desk.answer_over() && desk.speaker_caught_up())
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert!(
        echo_heard(),
        "the echo was transcribed as a turn: {:?}, heard {:?}",
        desk.states(),
        desk.heard()
    );
    desk.server.shutdown().await;
}

// Listening is off at the start: the microphone is never opened and nothing
// reaches the server.
#[tokio::test(flavor = "multi_thread")]
async fn with_listening_off_the_microphone_is_never_opened() {
    let desk = Desk::start_with(EchoCancelling::On, None, false).await;
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert_eq!(desk.room.state().opens, 0, "the microphone was not opened");
    assert_eq!(desk.link.binaries.load(Ordering::SeqCst), 0);
    assert!(desk.heard().is_empty());

    desk.switch.set(true);
    assert!(
        wait_for(Duration::from_secs(5), || desk.room.state().opens == 1).await,
        "switching on opens the microphone"
    );
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_said_while_the_reply_plays_interrupts_it() {
    let desk = Desk::start(EchoCancelling::On).await;
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    assert!(
        wait_for(Duration::from_secs(10), || desk
            .states()
            .contains(&DeviceState::Speaking)
            && desk.room.played_total() > ONE_SECOND)
        .await,
        "the answer starts: {:?}",
        desk.states()
    );

    desk.room.person_says(99, 25, STOP_AMPLITUDE);
    assert!(
        wait_for(Duration::from_secs(10), || desk.answer_over()).await,
        "the server leaves Speaking: {:?}",
        desk.states()
    );
    assert!(
        wait_for(Duration::from_secs(5), || !desk
            .link
            .stop_reports()
            .is_empty())
        .await,
        "the device says it stopped"
    );
    assert!(
        wait_for(Duration::from_secs(5), || desk.states().last()
            == Some(&DeviceState::Idle))
        .await,
        "the server is idle: {:?}",
        desk.states()
    );
    assert!(desk.room.stops() >= 1, "the speaker was stopped");

    // The device's own acknowledgement: one report that the speech stopped,
    // sent after the speaker stopped, with what the speaker had played then.
    let stop_reports = desk.link.stop_reports();
    assert_eq!(stop_reports.len(), 1, "one stop report: {stop_reports:?}");
    let (report, stops_before) = &stop_reports[0];
    assert!(*stops_before >= 1, "sent after the speaker stopped");
    assert_eq!(report.output_delay_ms, 0);
    assert_eq!(
        report.samples_played,
        desk.room.state().played_at_stop[stops_before - 1],
        "it names what the speaker had played when it stopped"
    );

    let played = desk.room.played_total();
    assert!(
        played < ANSWER_SAMPLES,
        "the answer was cut short: {played}, {:?}, heard {:?}",
        desk.states(),
        desk.heard(),
    );
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(desk.room.played_total(), played, "nothing plays after it");
    assert!(desk.speech_frames.load(Ordering::SeqCst) > 0);
    desk.server.shutdown().await;
}

// The speaker has drained the first clause while the rest is still on its
// way. Stop is said in that gap. The drain is progress, not a stop, so the
// server is not wedged: it leaves Speaking and gets to Idle.
#[tokio::test(flavor = "multi_thread")]
async fn stop_said_in_a_gap_of_the_speech_ends_the_answer() {
    let desk = Desk::start_holding(EchoCancelling::On, Some(Duration::from_secs(4))).await;
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    assert!(
        wait_for(Duration::from_secs(10), || desk.speaker_caught_up()).await,
        "the first clause plays out: {:?}",
        desk.states()
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        desk.states().last() == Some(&DeviceState::Speaking),
        "still answering in the gap: {:?}",
        desk.states()
    );
    assert!(
        desk.link.stop_reports().is_empty(),
        "the drain is not reported as a stop"
    );

    desk.room.person_says(99, 25, STOP_AMPLITUDE);
    assert!(
        wait_for(Duration::from_secs(3), || desk.answer_over()).await,
        "the server leaves Speaking: {:?}",
        desk.states()
    );
    assert!(
        wait_for(Duration::from_secs(3), || desk.states().last()
            == Some(&DeviceState::Idle))
        .await,
        "the server is idle, not wedged: {:?}",
        desk.states()
    );
    assert!(
        wait_for(Duration::from_secs(3), || !desk
            .link
            .stop_reports()
            .is_empty())
        .await,
        "the stop was reported"
    );
    desk.server.shutdown().await;
}

/// Passes the real recogniser's audio through and notes the text of every
/// turn it ends.
struct NotingStt {
    inner: LocalSpeechToText,
    heard: Arc<Mutex<Vec<String>>>,
}

#[async_trait::async_trait]
impl SpeechToText for NotingStt {
    async fn transcribe(
        &self,
        settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let events = self.inner.transcribe(settings, audio).await?;
        let heard = self.heard.clone();
        Ok(boxed(events.inspect(move |event| {
            if let SttEvent::EndOfTurn { text } = event {
                heard.lock().unwrap().push(text.clone());
            }
        })))
    }
}

/// Speak a text with a Kokoro voice, at the audio rate.
fn speak_with(models: &Path, voice: &str, text: &str) -> Vec<i16> {
    let kokoro = KokoroVoice::load(&models.join("kokoro-en-v0_19"), voice).unwrap();
    let spoken = kokoro.speak(text).unwrap();
    f32_to_i16(&resample(&spoken.samples, spoken.sample_rate, 16_000))
}

/// The quiet kept before the first loud sample of a word: 150 ms at 16 kHz.
/// The "s" of "stop" is quiet, so a trim at the first loud sample cuts it.
const LEAD_IN_SAMPLES: usize = 2_400;

/// A spoken word without the quiet after it and most of the quiet before it
/// (`LEAD_IN_SAMPLES` of it is kept), scaled to a clear level. The person is
/// nearer the microphone than the speaker's echo is. (One run in seven lost
/// the word at Kokoro's own level, so the recogniser heard nothing.)
pub(crate) fn trimmed_and_scaled(word: &[i16]) -> Vec<i16> {
    let loud = |s: &i16| s.unsigned_abs() > 1_000;
    let first = word.iter().position(loud).unwrap_or(0);
    let first = first.saturating_sub(LEAD_IN_SAMPLES);
    let last = word.iter().rposition(loud).unwrap_or(word.len() - 1);
    let word = &word[first..=last];
    let peak = word.iter().map(|s| i32::from(*s).abs()).max().unwrap_or(1);
    word.iter()
        .map(|s| (i32::from(*s) * 20_000 / peak) as i16)
        .collect()
}

/// The seconds since `start`, for the log.
fn at(start: Instant) -> String {
    format!("{:5.1}s", start.elapsed().as_secs_f32())
}

/// The real speech parts of the models folder: the recorded clip and the
/// engines (Moonshine, Silero, Kokoro) that notes what they hear.
pub(crate) struct RealModels {
    pub(crate) models: PathBuf,
    /// The model's own test clip, at the audio rate.
    pub(crate) recording: Vec<i16>,
    engines: VoiceEngines,
    heard: Arc<Mutex<Vec<String>>>,
}

/// The Piper voice of the models folder that the joined voice path speaks
/// with. The server's own default voice (`amy`) is not in the models folder.
pub(crate) const JOINED_PIPER_VOICE: &str = "en_US-ljspeech-medium";

impl Script {
    /// The same script on another wake phrase.
    pub(crate) fn with_wake_phrase(self, wake_phrase: &str) -> Self {
        Self {
            wake_phrase: wake_phrase.to_string(),
            ..self
        }
    }
}

impl RealModels {
    pub(crate) fn load() -> Self {
        Self::load_engines(false)
    }

    /// The engines of the joined voice path: Moonshine, Silero, a Piper voice
    /// for the speech, and the real CAM++ speaker matcher.
    pub(crate) fn load_joined() -> Self {
        Self::load_engines(true)
    }

    fn load_engines(joined: bool) -> Self {
        let models = PathBuf::from(
            std::env::var_os("HEEM_VOICE_MODELS")
                .expect("set HEEM_VOICE_MODELS (see crates/voice/README.md)"),
        );
        let moonshine = models.join("sherpa-onnx-moonshine-tiny-en-int8");
        let silero = models.join("silero_vad.onnx");
        let wav = read_wav(&moonshine.join("test_wavs/0.wav")).unwrap();
        let recording = f32_to_i16(&resample(
            &i16_to_f32(&wav.samples),
            wav.sample_rate,
            16_000,
        ));
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (text_to_speech, speaker_matcher): (Arc<dyn TextToSpeech>, Arc<dyn SpeakerMatcher>) =
            if joined {
                let piper = models
                    .join("piper")
                    .join(format!("{JOINED_PIPER_VOICE}.onnx"));
                let campplus =
                    models.join("3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx");
                (
                    Arc::new(LocalTextToSpeech::new(&piper).unwrap_or_else(|error| {
                        panic!("cannot load the Piper voice {}: {error:?}", piper.display())
                    })),
                    Arc::new(LocalSpeakerMatcher::new(&campplus).unwrap_or_else(|error| {
                        panic!(
                            "cannot load the speaker model {}: {error:?}",
                            campplus.display()
                        )
                    })),
                )
            } else {
                let kokoro =
                    KokoroVoice::load(&models.join("kokoro-en-v0_19"), "af_bella").unwrap();
                (
                    Arc::new(LocalTextToSpeech::with_kokoro(kokoro)),
                    Arc::new(FakeSpeakerMatcher::of_first_enrolled()),
                )
            };
        let engines = VoiceEngines {
            speech_to_text: Arc::new(NotingStt {
                inner: LocalSpeechToText::new(&moonshine, &silero).unwrap(),
                heard: heard.clone(),
            }),
            text_to_speech,
            speaker_matcher,
            speech_gate: Arc::new(move || {
                Box::new(SpeechDetector::new(&silero).expect("the speech gate loads"))
            }),
        };
        Self {
            models,
            recording,
            engines,
            heard,
        }
    }

    /// A script with this wake phrase, the assistant's shipped figure and the
    /// scripted answers, on these engines.
    pub(crate) fn script_with(
        self,
        wake_phrase: &str,
        figure: Option<&str>,
        answers: Vec<Vec<AiEvent>>,
    ) -> Script {
        Script {
            wake_phrase: wake_phrase.to_string(),
            figure: figure.map(str::to_string),
            answers,
            engines: self.engines,
            heard: self.heard,
        }
    }

    /// A script with the wake phrase "After early nightfall" and the first
    /// `answers` scripted answers (at most two).
    pub(crate) fn script(self, answers: usize) -> Script {
        // Both answers contain the wake phrase, so their echo would wake it
        // again if the device did not take it out of the microphone.
        let answer = |pieces: &[&str]| {
            let mut events: Vec<AiEvent> = pieces
                .iter()
                .map(|piece| AiEvent::Text((*piece).to_string()))
                .collect();
            events.push(AiEvent::Done {
                stop: StopReason::Finished,
            });
            events
        };
        let mut all = vec![
            answer(&[
                "After early nightfall the lamps come on. ",
                "They glow yellow along the whole street. ",
                "The quarter looks calm and quiet at that hour, ",
                "and the people go home one after another.",
            ]),
            answer(&[
                "After early nightfall the lamps come on again. ",
                "They glow yellow along the whole street, and the shops close one by one. ",
                "The quarter looks calm and quiet at that hour. ",
                "The people go home one after another, and the night goes on for a long time.",
            ]),
        ];
        all.truncate(answers);
        Script {
            wake_phrase: "After early nightfall".to_string(),
            figure: None,
            answers: all,
            engines: self.engines,
            heard: self.heard,
        }
    }
}

// The real speech parts: the recording is a real person's voice (the model's
// own test clip), the speech to text is Moonshine, the speech gate is Silero,
// and the answer is spoken by Kokoro. Still fake: the AI provider (scripted,
// no paid calls) and the speaker matcher (`FakeSpeakerMatcher`). The "stop"
// is NOT a recording: no recording of it exists here, so Kokoro speaks it in a
// different voice from the assistant's.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs models: see crates/voice/README.md"]
async fn recorded_speech_wakes_it_the_echo_does_not_and_stop_interrupts() {
    let real = RealModels::load();
    let models = real.models.clone();
    let recording = real.recording.clone();
    // Moonshine hears this voice's "Stop." as "Stop" (the server acts on a
    // lone "stop"); it hears am_adam's as "Stop it".
    let stop = trimmed_and_scaled(&speak_with(&models, "am_michael", "Stop."));
    eprintln!(
        "recording {:.1}s, stop {:.1}s",
        recording.len() as f32 / 16_000.0,
        stop.len() as f32 / 16_000.0
    );

    let script = real.script(2);
    let desk = Desk::start_through_app(script).await;
    let start = Instant::now();
    // The recogniser sometimes ends a turn with no words (a breath, a click of
    // the echo); that is not a request, so it is left out.
    let heard_now = || {
        let mut texts = desk.heard();
        texts.retain(|text| !text.trim().is_empty());
        texts
    };

    // Phase A: the recording wakes it, the reply plays, its echo wakes nothing.
    desk.room.person_plays(&recording);
    assert!(
        wait_for(Duration::from_secs(30), || desk.room.played_total()
            > 2 * ONE_SECOND)
        .await,
        "the reply plays: {:?}, heard {:?}",
        desk.states(),
        heard_now()
    );
    eprintln!(
        "[{}] reply audio arrived, heard {:?}",
        at(start),
        heard_now()
    );
    assert!(
        desk.room.state().loud_played > ONE_SECOND / 2,
        "the reply is sound, not silence"
    );
    assert!(
        wait_for(Duration::from_secs(60), || desk.answer_over()
            && desk.speaker_caught_up())
        .await,
        "the reply plays out: {:?}, heard {:?}",
        desk.states(),
        heard_now()
    );
    let reply_samples = desk.room.played_total();
    eprintln!(
        "[{}] reply over after {:.1}s of speech, states {:?}",
        at(start),
        reply_samples as f32 / ONE_SECOND as f32,
        desk.states()
    );
    assert!(reply_samples > 5 * ONE_SECOND, "a real, long reply");
    let heard_at_end = heard_now();
    tokio::time::sleep(Duration::from_secs(3)).await;
    eprintln!("[{}] A heard {:?}", at(start), heard_now());
    assert_eq!(
        heard_now(),
        heard_at_end,
        "nothing new was heard after the reply"
    );
    assert_eq!(
        heard_now().len(),
        1,
        "only the recording was heard: {:?}",
        heard_now()
    );
    assert!(
        heard_now()[0].to_lowercase().contains("nightfall"),
        "the recording was recognised: {:?}",
        heard_now()
    );
    let states = desk.states_while_answering();
    assert!(
        !states.contains(&DeviceState::Listening),
        "the reply's echo did not wake it: {states:?}"
    );
    assert!(
        matches!(
            desk.states().last(),
            Some(DeviceState::Idle | DeviceState::FollowUp)
        ),
        "at rest: {:?}",
        desk.states()
    );

    // Phase B: wake it again, and say "stop" while the second reply plays.
    let played_before = desk.room.played_total();
    let states_before = desk.states().len();
    desk.room.person_plays(&recording);
    assert!(
        wait_for(Duration::from_secs(30), || desk.room.played_total()
            // The echo canceller needs about 5 s of playback to learn the
            // room (see crates/voice/src/echo/tests.rs), so the stop comes later.
            > played_before + 7 * ONE_SECOND
            && desk.states()[states_before..]
                .contains(&DeviceState::Speaking))
        .await,
        "the second reply plays: {:?}, heard {:?}",
        desk.states(),
        heard_now()
    );
    assert_eq!(desk.room.person_pending(), 0, "the recording was heard");
    let stops_before = desk.room.stops();
    let reports_before = desk.link.stop_reports().len();
    let playing_since = desk.room.played_total();
    eprintln!("[{}] second reply playing, saying stop", at(start));
    desk.room.person_plays(&stop);
    let left_speaking = || desk.states().last() != Some(&DeviceState::Speaking);
    assert!(
        wait_for(Duration::from_secs(10), left_speaking).await,
        "the server leaves Speaking: {:?}, heard {:?}",
        desk.states(),
        heard_now()
    );
    eprintln!(
        "[{}] left Speaking: {:?}, heard {:?}",
        at(start),
        desk.states().last(),
        heard_now()
    );
    assert!(
        wait_for(Duration::from_secs(5), || desk.link.stop_reports().len()
            > reports_before)
        .await,
        "the device says it stopped"
    );
    assert!(desk.room.stops() > stops_before, "the speaker was stopped");
    let played = desk.room.played_total();
    assert!(
        played >= playing_since,
        "the speaker played on until it stopped"
    );
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(desk.room.played_total(), played, "nothing plays after it");
    eprintln!(
        "[{}] stop reports {:?}, states {:?}",
        at(start),
        desk.link.stop_reports(),
        desk.states()
    );
    desk.server.shutdown().await;
}

/// What a push-to-talk wire test saw go out.
#[derive(Clone, Debug, PartialEq)]
enum Sent {
    Frame,
    PushToTalk(PushToTalkChange),
}

/// A link that only writes down what it is given, with the connection.
#[derive(Default)]
struct WireLink {
    sent: Mutex<Vec<(SessionId, Sent)>>,
}

#[async_trait::async_trait]
impl VoiceLink for WireLink {
    async fn send_binary(&self, session: SessionId, _bytes: Vec<u8>) -> bool {
        self.sent.lock().unwrap().push((session, Sent::Frame));
        true
    }

    async fn send_played(&self, _session: SessionId, _played: Played) -> bool {
        true
    }

    async fn send_push_to_talk(&self, session: SessionId, change: PushToTalkChange) -> bool {
        self.sent
            .lock()
            .unwrap()
            .push((session, Sent::PushToTalk(change)));
        true
    }

    async fn end_conversation(&self, _session: SessionId) -> bool {
        true
    }
}

/// A microphone that gives the frames the test puts in.
struct ScriptedMicrophone {
    frames: Mutex<Option<futures::channel::mpsc::UnboundedReceiver<AudioFrame>>>,
}

#[async_trait::async_trait]
impl SoundIn for ScriptedMicrophone {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        let frames = self.frames.lock().unwrap().take().expect("opened once");
        Ok(boxed(frames))
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn push_to_talk_goes_out_in_order_with_the_frames_and_again_after_a_new_sign_in() {
    let (frame_sender, frames) = futures::channel::mpsc::unbounded();
    let (inbox, switch, voice) = desktop_voice(
        Arc::new(ScriptedMicrophone {
            frames: Mutex::new(Some(frames)),
        }),
        Arc::new(Room::default()),
        EchoCancelling::Off,
    );
    let link = Arc::new(WireLink::default());
    tokio::spawn(voice.run(link.clone()));
    let sent = || link.sent.lock().unwrap().clone();
    let first = SessionId(1);

    // Held with the frames ready at the release: all of them go out first.
    inbox.on_session_event(SessionEvent::SignedIn(first));
    switch.push_to_talk(PushToTalkChange::Pressed);
    switch.set(true);
    for _ in 0..5 {
        frame_sender
            .unbounded_send(AudioFrame {
                samples: vec![1000; FRAME_SAMPLES],
            })
            .unwrap();
    }
    switch.push_to_talk(PushToTalkChange::Released);
    assert!(
        wait_for(Duration::from_secs(5), || sent().len() >= 7).await,
        "everything goes out: {:?}",
        sent()
    );
    let mut expected = vec![(first, Sent::PushToTalk(PushToTalkChange::Pressed))];
    expected.extend(std::iter::repeat_n((first, Sent::Frame), 5));
    expected.push((first, Sent::PushToTalk(PushToTalkChange::Released)));
    assert_eq!(sent(), expected, "pressed, the frames, released");

    // Held while the connection is signed in again: pressed is sent again.
    let second = SessionId(2);
    switch.push_to_talk(PushToTalkChange::Pressed);
    assert!(
        wait_for(Duration::from_secs(5), || sent().len() >= 8).await,
        "pressed on the first connection: {:?}",
        sent()
    );
    inbox.on_session_event(SessionEvent::SignedIn(second));
    assert!(
        wait_for(Duration::from_secs(5), || sent().len() >= 9).await,
        "pressed again: {:?}",
        sent()
    );
    assert_eq!(
        sent()[8],
        (second, Sent::PushToTalk(PushToTalkChange::Pressed))
    );
}
