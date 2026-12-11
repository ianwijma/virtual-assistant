//! The desktop's voice: the microphone goes to the server frame by frame, and
//! the server's speech goes to the speaker. The wake word, the stop word and
//! talk-over all run on the server, so the device only streams its
//! microphone and plays what it is sent.
//!
//! The device does two things of its own. It takes its own voice out of the
//! microphone (echo cancelling), so the server does not hear the answer as a
//! request. And it tells the server how much of the speech it has played, so
//! the server knows where an interrupted answer stopped.
//!
//! One binary message is one 20 ms frame of 320 `i16` samples, little-endian,
//! mono, 16 kHz, in both directions.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::channel::mpsc::{
    Receiver, Sender, UnboundedReceiver, UnboundedSender, channel, unbounded,
};
use futures::{FutureExt, StreamExt};
use heem_bridge::relay::RelayCore;
use heem_core::ports::Stream;
use heem_core::ports::sound::{SoundIn, SoundOut};
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::voice::{DeviceState, Played, VoiceState};
use heem_voice::echo::EchoCanceller;

#[cfg(test)]
mod tests;

/// Bytes in one frame on the wire.
const FRAME_BYTES: usize = FRAME_SAMPLES * 2;

/// Microphone frames between two reports of how much was played: 100 ms.
const FRAMES_PER_REPORT: u32 = 5;

/// Items waiting to be sent: 1 s of microphone frames. When the socket
/// stalls, further items are dropped rather than held up.
const OUTGOING_CAPACITY: usize = 50;

/// What the device sends to the server.
#[async_trait::async_trait]
pub trait VoiceLink: Send + Sync {
    /// Send one binary message. False when there is no connection.
    async fn send_binary(&self, bytes: Vec<u8>) -> bool;
    /// Report how far the speech has been played. False when there is no connection.
    async fn send_played(&self, played: Played) -> bool;
}

#[async_trait::async_trait]
impl VoiceLink for RelayCore {
    async fn send_binary(&self, bytes: Vec<u8>) -> bool {
        RelayCore::send_binary(self, bytes).await
    }

    async fn send_played(&self, played: Played) -> bool {
        self.send_message(&played).await
    }
}

/// Whether the device takes its own voice out of the microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EchoCancelling {
    /// The app always runs with this.
    On,
    /// Only a test uses this, to show that the echo would wake the assistant.
    #[cfg(test)]
    Off,
}

/// What the server sent that the voice acts on.
enum Incoming {
    /// A frame of speech: the bytes of one binary message.
    Speech(Vec<u8>),
    /// The device's new state.
    State(DeviceState),
    /// The connection to the server ended.
    SessionEnded,
    /// The person switched listening on or off.
    // Nothing in the app switches listening on yet (see `ListeningSwitch`).
    #[cfg_attr(not(test), allow(dead_code))]
    Listening(bool),
}

/// Switches the microphone on and off. Listening starts off: push-to-talk is
/// the default, and the person switches always-listening on. Nothing in the
/// app switches it on yet, because the setting for it is not decided.
#[derive(Clone)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct ListeningSwitch {
    incoming: UnboundedSender<Incoming>,
}

#[cfg_attr(not(test), allow(dead_code))]
impl ListeningSwitch {
    /// Open the microphone (on) or close it (off). While it is off nothing
    /// is captured and nothing is sent.
    pub fn set(&self, on: bool) {
        let _ = self.incoming.unbounded_send(Incoming::Listening(on));
    }
}

/// What the voice queues for the server.
enum Outgoing {
    /// One binary message: a microphone frame.
    Binary(Vec<u8>),
    /// A report of how much speech was played.
    Played(Played),
}

/// The queue to the server. The voice never waits on the network: when the
/// queue is full the item is dropped. Each item carries the number of the
/// session it was made in, and the sender drops items of an older session.
struct Outbox {
    queue: Sender<(u64, Outgoing)>,
    session: Arc<AtomicU64>,
}

impl Outbox {
    fn new() -> (Self, Receiver<(u64, Outgoing)>, Arc<AtomicU64>) {
        let (queue, receiver) = channel(OUTGOING_CAPACITY);
        let session = Arc::new(AtomicU64::new(0));
        (
            Self {
                queue,
                session: session.clone(),
            },
            receiver,
            session,
        )
    }

    fn push(&mut self, item: Outgoing) {
        let _ = self
            .queue
            .try_send((self.session.load(Ordering::SeqCst), item));
    }

    fn binary(&mut self, bytes: Vec<u8>) {
        self.push(Outgoing::Binary(bytes));
    }

    fn played(&mut self, played: Played) {
        self.push(Outgoing::Played(played));
    }

    /// The connection ended: what is queued for it is not sent.
    fn session_ended(&self) {
        self.session.fetch_add(1, Ordering::SeqCst);
    }
}

/// Send what the voice queued, in order, to the connection it was made for.
async fn send_outgoing(
    mut receiver: Receiver<(u64, Outgoing)>,
    link: &dyn VoiceLink,
    session: Arc<AtomicU64>,
) {
    while let Some((made_in, item)) = receiver.next().await {
        if made_in < session.load(Ordering::SeqCst) {
            continue;
        }
        match item {
            Outgoing::Binary(bytes) => {
                link.send_binary(bytes).await;
            }
            Outgoing::Played(played) => {
                link.send_played(played).await;
            }
        }
    }
}

/// Where the connection hands over what the server sends. It never blocks,
/// and keeps the order in which things arrived.
#[derive(Clone)]
pub struct VoiceInbox {
    incoming: UnboundedSender<Incoming>,
}

impl VoiceInbox {
    /// A binary message from the server.
    pub fn on_server_binary(&self, bytes: Vec<u8>) {
        let _ = self.incoming.unbounded_send(Incoming::Speech(bytes));
    }

    /// The connection to the server ended. It comes through the same channel
    /// as the speech, so it keeps its order with it.
    pub fn on_session_ended(&self) {
        let _ = self.incoming.unbounded_send(Incoming::SessionEnded);
    }

    /// A text message from the server. Only a `voice.state` is used.
    pub fn on_server_text(&self, text: &str) {
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        if let Some(Ok(VoiceState { state, .. })) = envelope.decode::<VoiceState>() {
            let _ = self.incoming.unbounded_send(Incoming::State(state));
        }
    }
}

/// The desktop's microphone and speaker, ready to run.
pub struct DesktopVoice {
    sound_in: Arc<dyn SoundIn>,
    sound_out: Arc<dyn SoundOut>,
    echo: EchoCancelling,
    incoming: UnboundedReceiver<Incoming>,
}

/// A voice for this microphone and speaker, and the inbox the connection
/// feeds it through.
pub fn desktop_voice(
    sound_in: Arc<dyn SoundIn>,
    sound_out: Arc<dyn SoundOut>,
    echo: EchoCancelling,
) -> (VoiceInbox, ListeningSwitch, DesktopVoice) {
    let (sender, incoming) = unbounded();
    (
        VoiceInbox {
            incoming: sender.clone(),
        },
        ListeningSwitch { incoming: sender },
        DesktopVoice {
            sound_in,
            sound_out,
            echo,
            incoming,
        },
    )
}

/// The frame a binary message holds. None when it is not one whole frame.
fn decode_frame(bytes: &[u8]) -> Option<AudioFrame> {
    if bytes.len() != FRAME_BYTES {
        return None;
    }
    let samples = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair))
        .collect();
    Some(AudioFrame { samples })
}

/// The binary message for a microphone frame.
fn encode_frame(frame: &AudioFrame) -> Vec<u8> {
    frame
        .samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect()
}

/// What the voice knows about the speech it plays.
#[derive(Default)]
struct Playback {
    /// Queued to the speaker and not yet heard: the far end of the echo.
    queued_not_heard: VecDeque<i16>,
    /// Heard from the speaker and not yet given to the echo canceller.
    heard_not_fed: VecDeque<i16>,
    /// The speaker's count when the last microphone frame came.
    last_heard: u64,
    /// Samples queued to the speaker since it was last stopped.
    queued: u64,
    /// Speech is being played.
    playing: bool,
    /// An answer is under way: speech arrived and no other state or end of
    /// the connection has ended it. It stays true when the speaker has
    /// drained, and over a talk-over pause (`Listening`).
    in_answer: bool,
    /// The one terminal report of the speech so far has been sent. A second
    /// one would be applied by the server to the next answer.
    acked: bool,
    /// Samples of the same answer played before a talk-over pause. The
    /// speaker's own count starts from 0 after a stop, but the server counts
    /// from the start of each answer, and after a pause (the device is
    /// `Listening`) it resumes the same answer from this count. Within an
    /// answer the speaker is not stopped, so its count goes on.
    carried: u64,
    /// Microphone frames since the last report while playing.
    frames_since_report: u32,
}

impl Playback {
    /// The speaker has been stopped and holds nothing.
    fn emptied(&mut self) {
        self.queued_not_heard.clear();
        self.heard_not_fed.clear();
        self.last_heard = 0;
        self.queued = 0;
        self.playing = false;
        self.frames_since_report = 0;
    }
}

impl DesktopVoice {
    /// Stream the microphone and play the speech until the microphone ends.
    /// The microphone is open only while listening is on, which it is not
    /// at the start.
    ///
    /// The 20 ms clock of the voice is the microphone, so the drain report
    /// of an answer comes only while listening is on. With listening off the
    /// speaker still plays what the inbox gives it, and the answer's end is
    /// reported by the state that follows it.
    pub async fn run(self, link: Arc<dyn VoiceLink>) {
        let Self {
            sound_in,
            sound_out,
            echo,
            incoming,
        } = self;
        let (outbox, outgoing, session) = Outbox::new();
        futures::join!(
            voice_loop(sound_in, sound_out, echo, incoming, outbox),
            send_outgoing(outgoing, &*link, session),
        );
    }
}

/// Wait for the next microphone frame. Never ready while listening is off.
async fn next_frame(microphone: &mut Option<Stream<'static, AudioFrame>>) -> Option<AudioFrame> {
    match microphone {
        Some(stream) => stream.next().await,
        None => std::future::pending().await,
    }
}

/// The echo canceller for a microphone that was just opened.
fn new_canceller(echo: EchoCancelling) -> Result<Option<EchoCanceller>, String> {
    match echo {
        EchoCancelling::On => EchoCanceller::new()
            .map(Some)
            .map_err(|error| error.to_string()),
        #[cfg(test)]
        EchoCancelling::Off => Ok(None),
    }
}

/// What one pass of the voice loop woke up for.
enum Wake {
    Frame(Option<AudioFrame>),
    Event(Option<Incoming>),
}

async fn voice_loop(
    sound_in: Arc<dyn SoundIn>,
    sound_out: Arc<dyn SoundOut>,
    echo: EchoCancelling,
    incoming: UnboundedReceiver<Incoming>,
    mut outbox: Outbox,
) {
    let mut microphone: Option<Stream<'static, AudioFrame>> = None;
    let mut canceller: Option<EchoCanceller> = None;
    let mut incoming = incoming.fuse();
    let mut playback = Playback::default();
    loop {
        let wake = futures::select! {
            frame = next_frame(&mut microphone).fuse() => Wake::Frame(frame),
            event = incoming.next() => Wake::Event(event),
        };
        match wake {
            Wake::Frame(None) => return,
            Wake::Frame(Some(frame)) => on_microphone_frame(
                &frame,
                &mut playback,
                canceller.as_mut(),
                &*sound_out,
                &mut outbox,
            ),
            Wake::Event(None) => {
                if microphone.is_none() {
                    return;
                }
            }
            Wake::Event(Some(Incoming::Listening(true))) => {
                if microphone.is_some() {
                    continue;
                }
                match (sound_in.open().await, new_canceller(echo)) {
                    (Ok(stream), Ok(new)) => {
                        microphone = Some(stream);
                        canceller = new;
                    }
                    (Err(error), _) => eprintln!("heem: could not open the microphone: {error}"),
                    (_, Err(error)) => eprintln!("heem: could not start echo cancelling: {error}"),
                }
            }
            Wake::Event(Some(Incoming::Listening(false))) => {
                microphone = None;
                canceller = None;
                // An answer in progress ends, as for a state other than
                // `Speaking`.
                stop_answer(&mut playback, &*sound_out, &mut outbox, false).await;
            }
            Wake::Event(Some(event)) => {
                on_incoming(event, &mut playback, &*sound_out, &mut outbox).await;
            }
        }
    }
}

/// Stop the speaker. If an answer is under way and its end was not yet
/// reported, send the one terminal report with the final position. With
/// `keep` the answer goes on from whole frames after a talk-over pause;
/// otherwise it ends.
async fn stop_answer(
    playback: &mut Playback,
    sound_out: &dyn SoundOut,
    outbox: &mut Outbox,
    keep: bool,
) {
    let position = sound_out.stop().await;
    let total = playback.carried + position.samples_played;
    if playback.in_answer && !playback.acked {
        outbox.played(Played {
            samples_played: total,
            output_delay_ms: 0,
            playback_stopped: true,
        });
        playback.acked = true;
    }
    playback.emptied();
    if playback.in_answer && keep {
        playback.carried = total / FRAME_SAMPLES as u64 * FRAME_SAMPLES as u64;
    } else {
        playback.carried = 0;
        playback.in_answer = false;
    }
}

async fn on_incoming(
    event: Incoming,
    playback: &mut Playback,
    sound_out: &dyn SoundOut,
    outbox: &mut Outbox,
) {
    match event {
        Incoming::Listening(_) => {}
        Incoming::Speech(bytes) => {
            let Some(frame) = decode_frame(&bytes) else {
                return;
            };
            let samples = frame.samples.clone();
            if let Err(error) = sound_out.play(vec![frame]).await {
                eprintln!("heem: could not play speech: {error}");
                return;
            }
            playback.in_answer = true;
            playback.acked = false;
            playback.queued += samples.len() as u64;
            playback.queued_not_heard.extend(samples);
            if !playback.playing {
                playback.playing = true;
                playback.frames_since_report = 0;
            }
        }
        Incoming::State(DeviceState::Speaking) => {}
        Incoming::State(state) => {
            // A state other than `Speaking` is the boundary between answers.
            // The speaker is stopped first, so nothing more is heard, and the
            // answer's one stop report names what was played. A pause to
            // listen keeps the same answer, which may go on from whole
            // frames. Any other state ends it.
            stop_answer(playback, sound_out, outbox, state == DeviceState::Listening).await;
        }
        Incoming::SessionEnded => {
            // The connection is gone, so nothing is reported: the server
            // cuts the answer when the connection closes. What is queued for
            // the old connection is not sent.
            outbox.session_ended();
            sound_out.stop().await;
            playback.emptied();
            playback.carried = 0;
            playback.in_answer = false;
        }
    }
}

/// One microphone frame, which is also the 20 ms clock of the voice.
fn on_microphone_frame(
    frame: &AudioFrame,
    playback: &mut Playback,
    canceller: Option<&mut EchoCanceller>,
    sound_out: &dyn SoundOut,
    outbox: &mut Outbox,
) {
    let heard = sound_out.position().samples_played;
    if heard < playback.last_heard {
        playback.last_heard = 0;
    }
    for _ in playback.last_heard..heard {
        if let Some(sample) = playback.queued_not_heard.pop_front() {
            playback.heard_not_fed.push_back(sample);
        }
    }
    playback.last_heard = heard;

    let cleaned = match canceller {
        Some(canceller) => {
            // One far-end frame for every microphone frame, silence included.
            let far_end = (0..FRAME_SAMPLES)
                .map(|_| playback.heard_not_fed.pop_front().unwrap_or(0))
                .collect();
            canceller.push_played(&AudioFrame { samples: far_end });
            canceller.clean(frame)
        }
        None => frame.clone(),
    };
    // With no connection the frame is dropped.
    outbox.binary(encode_frame(&cleaned));

    if !playback.playing {
        return;
    }
    if heard >= playback.queued {
        // Everything queued so far has been heard. The answer may go on, with
        // gaps in its speech, so the speaker is not stopped and the count is
        // kept: more speech of the same answer counts on from here. This is
        // progress, not a stop: the server finishes the answer from it. Only a
        // state other than `Speaking` ends the answer.
        outbox.played(Played {
            samples_played: playback.carried + heard,
            output_delay_ms: 0,
            playback_stopped: false,
        });
        playback.playing = false;
        playback.frames_since_report = 0;
        return;
    }
    playback.frames_since_report += 1;
    if playback.frames_since_report >= FRAMES_PER_REPORT {
        playback.frames_since_report = 0;
        outbox.played(Played {
            samples_played: playback.carried + heard,
            output_delay_ms: 0,
            playback_stopped: false,
        });
    }
}
