//! The desktop's voice against the real server, over the real relay core,
//! with no sound hardware: the room is a pair of fakes. A microphone that
//! plays a queued utterance and the speaker's echo, and a speaker that plays
//! in real time.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt;
use heem_bridge::native_network::PinnedNetwork;
use heem_bridge::relay::{RelayCore, connection_url};
use heem_core::fakes::{FakeSpeakerMatcher, FakeTextToSpeech, ScriptedAiProvider};
use heem_core::ports::ai::{AiEvent, StopReason};
use heem_core::ports::sound::{PlaybackPosition, SoundIn, SoundOut};
use heem_core::ports::speaker_match::SpeakerMatch;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::session::{Capabilities, Welcome};
use heem_protocol::setup::SetupSaved;
use heem_protocol::signin::Granted;
use heem_protocol::voice::{DeviceState, Played, VoiceState};
use heem_server::assistants::{AssistantWakePhrase, NewAssistant};
use heem_server::bootstrap::VoiceEngines;
use heem_server::{RunningServer, ServerConfig, start};
use heem_voice::stream::LoudnessGate;
use serde_json::json;
use tokio::time::MissedTickBehavior;

use super::{DesktopVoice, EchoCancelling, VoiceInbox, VoiceLink, desktop_voice};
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
/// real sound in the microphone makes a turn. The text of the n-th stream is
/// the n-th of the script, the last one again after that.
struct LoudnessStt {
    texts: Vec<&'static str>,
    opened: AtomicUsize,
    /// Turns that ended, over all streams.
    turns: Arc<AtomicUsize>,
}

/// Where one recogniser stream has got to.
struct Hearing {
    audio: Stream<'static, AudioFrame>,
    text: String,
    loud_frames: usize,
    quiet_frames: usize,
    queued: VecDeque<SttEvent>,
    turns: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl SpeechToText for LoudnessStt {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let opened = self.opened.fetch_add(1, Ordering::SeqCst);
        let hearing = Hearing {
            audio,
            text: self.texts[opened.min(self.texts.len() - 1)].to_string(),
            loud_frames: 0,
            quiet_frames: 0,
            queued: VecDeque::new(),
            turns: self.turns.clone(),
        };
        Ok(boxed(futures::stream::unfold(
            hearing,
            |mut hearing| async move {
                loop {
                    if let Some(event) = hearing.queued.pop_front() {
                        return Some((event, hearing));
                    }
                    let frame = hearing.audio.next().await?;
                    let loud = frame.samples.iter().any(|s| s.unsigned_abs() > 500);
                    if loud {
                        hearing.loud_frames += 1;
                        hearing.quiet_frames = 0;
                        if hearing.loud_frames == 3 {
                            hearing.queued.push_back(SttEvent::SpeechStarted);
                        }
                    } else if hearing.loud_frames >= 3 {
                        hearing.quiet_frames += 1;
                        if hearing.quiet_frames == 4 {
                            hearing.turns.fetch_add(1, Ordering::SeqCst);
                            hearing.queued.push_back(SttEvent::EndOfTurn {
                                text: hearing.text.clone(),
                            });
                        }
                    }
                }
            },
        )))
    }
}

/// A speech maker whose frames are speech-like noise, with the word times
/// of the fake one stretched to match.
struct NoisySpeech(FakeTextToSpeech);

#[async_trait::async_trait]
impl TextToSpeech for NoisySpeech {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let chunks = self.0.speak(voice, clauses).await?;
        Ok(boxed(chunks.map(|mut chunk| {
            let words = chunk.frames.len();
            let samples = words * FRAMES_PER_WORD * FRAME_SAMPLES;
            chunk.frames = speech_like_noise(chunk.clause + 1, samples, 3000.0)
                .chunks(FRAME_SAMPLES)
                .map(|samples| AudioFrame {
                    samples: samples.to_vec(),
                })
                .collect();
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
struct RoomState {
    /// Queued to the speaker, not yet played.
    to_play: VecDeque<i16>,
    /// Samples played since the speaker was last stopped.
    played_since_stop: u64,
    /// Samples played over the whole run.
    played_total: u64,
    /// The last frames the speaker played, newest at the back.
    recent: VecDeque<Vec<i16>>,
    /// What the person will say, the samples not yet heard by the microphone.
    person: VecDeque<i16>,
    /// How often the speaker was stopped.
    stops: usize,
}

/// The room: a speaker that plays in real time, and a microphone that hears
/// the person and the speaker's echo. Both run on the 20 ms tick of the
/// microphone.
#[derive(Clone, Default)]
struct Room {
    state: Arc<Mutex<RoomState>>,
}

impl Room {
    fn state(&self) -> std::sync::MutexGuard<'_, RoomState> {
        self.state.lock().unwrap()
    }

    /// The person speaks: this much loud speech, then silence.
    fn person_says(&self, seed: u32, frames: usize) {
        self.state()
            .person
            .extend(speech_like_noise(seed, frames * FRAME_SAMPLES, 6000.0));
    }

    fn played_total(&self) -> u64 {
        self.state().played_total
    }

    /// How often the speaker was stopped.
    fn stops(&self) -> usize {
        self.state().stops
    }
}

/// One 20 ms of the room: the speaker plays, the microphone hears the person
/// and the echo of what the speaker played 40 ms ago.
fn room_tick(room: &Mutex<RoomState>) -> AudioFrame {
    let mut state = room.lock().unwrap();
    let take = state.to_play.len().min(FRAME_SAMPLES);
    let mut played: Vec<i16> = state.to_play.drain(..take).collect();
    state.played_since_stop += take as u64;
    state.played_total += take as u64;
    played.resize(FRAME_SAMPLES, 0);
    state.recent.push_back(played);
    while state.recent.len() > 3 {
        state.recent.pop_front();
    }
    let echo = if state.recent.len() == 3 {
        state.recent[0].clone()
    } else {
        vec![0; FRAME_SAMPLES]
    };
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
        let mut interval = tokio::time::interval(Duration::from_millis(20));
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Ok(boxed(futures::stream::unfold(
            (interval, self.state.clone()),
            |(mut interval, state)| async move {
                interval.tick().await;
                let frame = room_tick(&state);
                Some((frame, (interval, state)))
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
        Ok(())
    }

    async fn stop(&self) {
        let mut state = self.state();
        state.to_play.clear();
        state.played_since_stop = 0;
        state.stops += 1;
    }

    fn position(&self) -> PlaybackPosition {
        PlaybackPosition {
            samples_played: self.state().played_since_stop,
            output_delay_ms: 0,
        }
    }
}

/// The relay as the voice's link, which notes what the voice reported.
struct RecordingLink {
    relay: Arc<RelayCore>,
    played: Mutex<Vec<Played>>,
}

#[async_trait::async_trait]
impl VoiceLink for RecordingLink {
    async fn send_binary(&self, bytes: Vec<u8>) -> bool {
        self.relay.send_binary(bytes).await
    }

    async fn send_played(&self, played: Played) -> bool {
        self.played.lock().unwrap().push(played.clone());
        self.relay.send_message(&played).await
    }
}

/// A server with a signed-in desktop whose voice runs on a fake room.
struct Desk {
    server: RunningServer,
    room: Room,
    link: Arc<RecordingLink>,
    /// What the server said about the device's state, in order.
    states: Arc<Mutex<Vec<DeviceState>>>,
    /// Frames of speech the server sent.
    speech_frames: Arc<AtomicUsize>,
    /// Turns the recogniser heard.
    turns: Arc<AtomicUsize>,
    _data: tempfile::TempDir,
    _sink: SmtpSink,
    _ui: Ui,
}

impl Desk {
    async fn start(texts: Vec<&'static str>, echo: EchoCancelling) -> Self {
        let data = tempfile::tempdir().unwrap();
        let mut config = ServerConfig::new(data.path());
        config.https_port = 0;
        config.http_port = 0;
        config.announce_on_mdns = false;
        let server = start(config).await.expect("the server starts");
        let sink = SmtpSink::start().await;

        server
            .state
            .assistants
            .create(NewAssistant {
                wake_phrases: vec![AssistantWakePhrase {
                    phrase: "Hey Jeff".to_string(),
                    other_spellings: Vec::new(),
                }],
                ..NewAssistant::default_household("Jeff", "scripted", "test-model")
            })
            .unwrap();
        let text = |piece: &str| AiEvent::Text(piece.to_string());
        let answer = |pieces: &[&str]| {
            let mut events: Vec<AiEvent> = pieces.iter().map(|piece| text(piece)).collect();
            events.push(AiEvent::Done {
                stop: StopReason::Finished,
            });
            events
        };
        let provider = Arc::new(ScriptedAiProvider::new(vec![
            answer(&[
                "It is half past three. ",
                "Enjoy the rest of the afternoon. ",
                "The sun is out today, and the garden looks lovely.",
            ]),
            answer(&["Tomorrow looks sunny."]),
        ]));
        server
            .state
            .conversations
            .providers()
            .insert("scripted", provider);
        let turns = Arc::new(AtomicUsize::new(0));
        server.state.voice.set_engines(VoiceEngines {
            speech_to_text: Arc::new(LoudnessStt {
                texts,
                opened: AtomicUsize::new(0),
                turns: turns.clone(),
            }),
            text_to_speech: Arc::new(NoisySpeech(FakeTextToSpeech::new())),
            speaker_matcher: Arc::new(FakeSpeakerMatcher::new(SpeakerMatch::Unrecognised)),
            speech_gate: Arc::new(|| Box::new(LoudnessGate)),
        });

        let room = Room::default();
        let (inbox, voice): (VoiceInbox, DesktopVoice) =
            desktop_voice(Arc::new(room.clone()), Arc::new(room.clone()), echo);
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
        ui.sign_in(&sink).await;
        let _: Granted = ui
            .ask(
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
            .await;

        let link = Arc::new(RecordingLink {
            relay,
            played: Mutex::new(Vec::new()),
        });
        tokio::spawn(voice.run(link.clone()));
        Self {
            server,
            room,
            link,
            states,
            speech_frames,
            turns,
            _data: data,
            _sink: sink,
            _ui: ui,
        }
    }

    fn states(&self) -> Vec<DeviceState> {
        self.states.lock().unwrap().clone()
    }

    /// The states from the first `Speaking` on.
    fn states_while_answering(&self) -> Vec<DeviceState> {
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
    fn speaker_caught_up(&self) -> bool {
        let sent = self.speech_frames.load(Ordering::SeqCst) as u64;
        sent > 0 && self.room.played_total() >= sent * FRAME_SAMPLES as u64
    }

    /// The server has left `Speaking` after it started.
    fn answer_over(&self) -> bool {
        self.states_while_answering()
            .iter()
            .any(|state| *state != DeviceState::Speaking)
    }
}

/// Wait until `done` holds, at most `limit`. Gives whether it held.
async fn wait_for(limit: Duration, done: impl Fn() -> bool) -> bool {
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

/// Samples in one second of sound.
const ONE_SECOND: u64 = 16_000;

/// Samples in the whole scripted answer: its 21 words, each of a few frames.
const ANSWER_SAMPLES: u64 = (21 * FRAMES_PER_WORD * FRAME_SAMPLES) as u64;

#[tokio::test(flavor = "multi_thread")]
async fn wake_word_speech_gets_the_reply_on_the_speaker_and_its_echo_does_not_wake_it() {
    let desk = Desk::start(vec![ANSWER, ANSWER], EchoCancelling::On).await;
    desk.room.person_says(77, 25);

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
    assert_eq!(desk.turns.load(Ordering::SeqCst), 1, "one turn only");
    let states = desk.states_while_answering();
    assert!(
        !states.contains(&DeviceState::Listening),
        "the answer's own sound did not wake it: {states:?}"
    );
    // The one stop is the answer playing out, which resets the count.
    assert_eq!(desk.room.stops(), 1, "nothing was cut off");
    assert_eq!(desk.room.played_total(), ANSWER_SAMPLES, "the whole answer");
    desk.server.shutdown().await;
}

// The control: without echo cancelling the answer's own sound is heard.
#[tokio::test(flavor = "multi_thread")]
async fn without_echo_cancelling_the_reply_wakes_it() {
    let desk = Desk::start(vec![ANSWER, ANSWER], EchoCancelling::Off).await;
    desk.room.person_says(77, 25);

    wait_for(Duration::from_secs(15), || {
        desk.turns.load(Ordering::SeqCst) >= 2
            || desk
                .states_while_answering()
                .contains(&DeviceState::Listening)
            || (desk.answer_over() && desk.speaker_caught_up())
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    let woken = desk.turns.load(Ordering::SeqCst) >= 2
        || desk
            .states_while_answering()
            .contains(&DeviceState::Listening);
    assert!(
        woken,
        "the echo made a turn or a pause: {:?}, {} turns",
        desk.states(),
        desk.turns.load(Ordering::SeqCst)
    );
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_said_while_the_reply_plays_interrupts_it() {
    let desk = Desk::start(vec![ANSWER, "stop"], EchoCancelling::On).await;
    desk.room.person_says(77, 25);
    assert!(
        wait_for(Duration::from_secs(10), || desk
            .states()
            .contains(&DeviceState::Speaking)
            && desk.room.played_total() > ONE_SECOND)
        .await,
        "the answer starts: {:?}",
        desk.states()
    );

    desk.room.person_says(99, 25);
    assert!(
        wait_for(Duration::from_secs(10), || desk.answer_over()).await,
        "the server leaves Speaking: {:?}",
        desk.states()
    );
    assert!(
        wait_for(Duration::from_secs(5), || desk
            .link
            .played
            .lock()
            .unwrap()
            .iter()
            .any(|played| played.playback_stopped))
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
    let played = desk.room.played_total();
    assert!(
        played < ANSWER_SAMPLES,
        "the answer was cut short: {played}, {:?}, {} turns, {:?}",
        desk.states(),
        desk.turns.load(Ordering::SeqCst),
        desk.link.played.lock().unwrap().last(),
    );
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(desk.room.played_total(), played, "nothing plays after it");
    assert!(desk.speech_frames.load(Ordering::SeqCst) > 0);
    desk.server.shutdown().await;
}
