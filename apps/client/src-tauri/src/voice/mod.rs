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
//! The speech is run by a state machine ([`playback`]), everything sent to
//! the server goes through one queue ([`outbox`]), and this loop only joins
//! them to the microphone, the speaker and the clock. The push-to-talk
//! messages share that queue with the microphone frames, so the server gets
//! the press before the first frame and the release after the last.
//!
//! One binary message is one 20 ms frame of 320 `i16` samples, little-endian,
//! mono, 16 kHz, in both directions.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::channel::oneshot;
use futures::future::BoxFuture;
use futures::{FutureExt, StreamExt};
use futures_timer::Delay;
use heem_bridge::relay::{RelayCore, SessionEvent, SessionId};
use heem_core::ports::sound::{SoundIn, SoundOut};
use heem_core::ports::{PortError, Stream};
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::push_to_talk::{PushToTalk, PushToTalkChange};
use heem_protocol::voice::{DeviceState, Played, SpeechLoudness, VoiceState};
use heem_voice::echo::EchoCanceller;

mod far_end;
#[cfg(test)]
mod joined_tests;
mod mute_gate;
mod outbox;
mod own_sounds;
#[cfg(test)]
mod own_sounds_tests;
mod playback;
#[cfg(test)]
mod reopen_tests;
#[cfg(test)]
pub(crate) mod tests;

use crate::enrolment::EnrolmentLink;
use far_end::FarEnd;
use heem_bridge::enrolment_run::{
    CaptureGeneration, EnrolmentCommand, EnrolmentEvents, EnrolmentRun, FailedReason,
    MicrophoneWanted,
};
use heem_bridge::spoken_loudness::SpokenLoudness;
use mute_gate::MuteGate;
use outbox::{EndSent, SharedOutbox, send_outgoing};
pub use own_sounds::OwnSoundKind;
use own_sounds::{OwnSpeaker, mixed};
use playback::{Command, PlaybackMachine};

/// Bytes in one frame on the wire.
const FRAME_BYTES: usize = FRAME_SAMPLES * 2;

/// The voice's own clock: how often it checks how much was heard.
const TICK: Duration = Duration::from_millis(20);

/// The silence sent when listening pauses: 0.8 s, more than the 0.6 s after
/// which the server takes a turn as ended.
const PAUSE_SILENCE_FRAMES: usize = 40;

/// What the device sends to the server, on the connection a session number
/// names. An item for another connection is refused.
#[async_trait::async_trait]
pub trait VoiceLink: Send + Sync {
    /// Send one binary message. False when that connection is not the open,
    /// signed-in one.
    async fn send_binary(&self, session: SessionId, bytes: Vec<u8>) -> bool;
    /// Report how far the speech has been played. False when that
    /// connection is not the open, signed-in one.
    async fn send_played(&self, session: SessionId, played: Played) -> bool;
    /// Tell the server the push-to-talk key was pressed, let go or
    /// cancelled. False when that connection is not the open, signed-in one.
    async fn send_push_to_talk(&self, session: SessionId, change: PushToTalkChange) -> bool;
    /// End the conversation that is open, whoever started it. False when that
    /// connection is not the open, signed-in one.
    async fn end_conversation(&self, session: SessionId) -> bool;
}

#[async_trait::async_trait]
impl VoiceLink for RelayCore {
    async fn send_binary(&self, session: SessionId, bytes: Vec<u8>) -> bool {
        RelayCore::send_binary(self, session, bytes).await
    }

    async fn send_played(&self, session: SessionId, played: Played) -> bool {
        self.send_message_in(session, &played).await
    }

    async fn send_push_to_talk(&self, session: SessionId, change: PushToTalkChange) -> bool {
        self.send_message_in(session, &PushToTalk { change }).await
    }

    async fn end_conversation(&self, session: SessionId) -> bool {
        RelayCore::end_conversation(self, session).await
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

/// What the voice acts on, in the order it came.
enum Incoming {
    /// A frame of speech: the bytes of one binary message.
    Speech(Vec<u8>),
    /// The device's new state.
    State(DeviceState),
    /// A connection was signed in or ended.
    Session(SessionEvent),
    /// The microphone is switched on or off.
    Listening(bool),
    /// The microphone is switched off while somebody may be speaking.
    Pause,
    /// A recording of the person's voice may run (true) or not (false): the
    /// computer is known to be unlocked and the microphone is not muted. Sent
    /// apart from `Listening`, which stays off when nobody asked for listening.
    RecordingAllowed(bool),
    /// The mute with this number: let go of the microphone, whoever has it.
    Muted(u64),
    /// The enrolment screens ask the recorder for something.
    Enrolment(EnrolmentCommand),
    /// The chosen microphone changed: an open microphone opens again.
    Reopen,
    /// The push-to-talk key went down or up, or the hold ended otherwise.
    PushToTalk(PushToTalkChange),
    /// The person ended the conversation.
    EndConversation(EndSent),
    /// One of the app's own sounds, as 16 kHz mono samples.
    OwnSound(OwnSoundKind, Vec<i16>),
}

/// Plays the app's own sounds on the second speaker. They are not speech:
/// the reply's reports and stops never see them.
#[derive(Clone)]
pub struct OwnSoundSender {
    incoming: UnboundedSender<Incoming>,
}

impl OwnSoundSender {
    /// Play a sound now, after any own sound that still plays. The voice
    /// drops a notification while an earlier one is still heard. Ignored when
    /// the voice runs without own sounds.
    pub fn play(&self, kind: OwnSoundKind, samples: Vec<i16>) {
        let _ = self
            .incoming
            .unbounded_send(Incoming::OwnSound(kind, samples));
    }
}

/// Switches the microphone on and off, and tells the server when a hold
/// starts and ends. Listening starts off. The listening setting switches it
/// (see `listening`).
#[derive(Clone)]
pub struct ListeningSwitch {
    incoming: UnboundedSender<Incoming>,
    mute_gate: MuteGate,
}

impl ListeningSwitch {
    /// Mute the microphone: from now on nothing it hears is passed on. Gives
    /// the number of this mute. Call [`Self::muted`] with it after the calls
    /// that close the microphone.
    pub fn close_mute_gate(&self) -> u64 {
        self.mute_gate.close()
    }

    /// The microphone was told to close for the mute `number`. The voice says
    /// through [`Self::on_mute_in_effect`] when that is done.
    pub fn muted(&self, number: u64) {
        let _ = self.incoming.unbounded_send(Incoming::Muted(number));
    }

    /// Say it in place of the voice, for a test without one.
    #[cfg(test)]
    pub fn say_mute_in_effect(&self, number: u64) {
        self.mute_gate.tell_in_effect(number);
    }

    /// Unmute. Call it before the calls that open the microphone again.
    pub fn open_mute_gate(&self) {
        self.mute_gate.open();
    }

    /// Call `in_effect` with the number of each mute once the microphone is
    /// let go and what it heard before the mute has gone out.
    pub fn on_mute_in_effect(&self, in_effect: impl Fn(u64) + Send + Sync + 'static) {
        self.mute_gate.on_in_effect(Arc::new(in_effect));
    }

    /// Open the microphone (on) or close it (off). While it is off nothing
    /// is captured and nothing is sent. The speaker is not touched.
    pub fn set(&self, on: bool) {
        let _ = self.incoming.unbounded_send(Incoming::Listening(on));
    }

    /// Close the microphone in the middle of listening, because another
    /// application records or the person muted it. What was said before is
    /// ended as by a silence.
    pub fn pause(&self) {
        let _ = self.incoming.unbounded_send(Incoming::Pause);
    }

    /// Tell whether a recording of the person's voice may run: the computer is
    /// known to be unlocked and the microphone is not muted. A running one is
    /// cancelled when it no longer may.
    pub fn set_recording_allowed(&self, allowed: bool) {
        let _ = self
            .incoming
            .unbounded_send(Incoming::RecordingAllowed(allowed));
    }

    /// Where the app's own sounds are played, for the same voice.
    pub fn own_sounds(&self) -> OwnSoundSender {
        OwnSoundSender {
            incoming: self.incoming.clone(),
        }
    }

    /// The control the enrolment screens use, for the same voice.
    pub fn enrolment(&self) -> EnrolmentLink {
        let incoming = self.incoming.clone();
        EnrolmentLink(Arc::new(move |command| {
            let _ = incoming.unbounded_send(Incoming::Enrolment(command));
        }))
    }

    /// The chosen microphone changed. An open microphone is closed and opened
    /// again, on the new choice; a closed one stays closed.
    pub fn reopen(&self) {
        let _ = self.incoming.unbounded_send(Incoming::Reopen);
    }

    /// Tell the server the push-to-talk key went down or up. It goes through
    /// the same queue as the microphone frames, so it keeps its place between
    /// them: call it before `set(true)` for a press and before `set(false)`
    /// for the end, so the voice still has the microphone open at the end and
    /// sends the frames that were ready before the message.
    pub fn push_to_talk(&self, change: PushToTalkChange) {
        let _ = self.incoming.unbounded_send(Incoming::PushToTalk(change));
    }

    /// Tell the server that the person ended the conversation. It goes through
    /// the same queue as the talk key: call it after the end of a hold, so the
    /// server does not take the hold for a new conversation. The receiver hears
    /// when it went out, or that there was no connection for it.
    pub fn end_conversation(&self) -> oneshot::Receiver<()> {
        let (sent, told) = EndSent::new();
        let _ = self
            .incoming
            .unbounded_send(Incoming::EndConversation(sent));
        told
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

    /// A connection was signed in or ended. It comes through the same channel
    /// as the speech, so it keeps its order with it.
    pub fn on_session_event(&self, event: SessionEvent) {
        let _ = self.incoming.unbounded_send(Incoming::Session(event));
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

/// Called with every report of how much speech was heard, as it is made, and
/// how loud the speech is from there on (nothing for a stop). The page uses
/// these to time the figure's tags (the audio clock) and to move its mouth.
pub type HeardWatcher = Arc<dyn Fn(&Played, Option<&SpeechLoudness>) + Send + Sync>;

/// The desktop's microphone and speaker, ready to run.
pub struct DesktopVoice {
    sound_in: Arc<dyn SoundIn>,
    sound_out: Arc<dyn SoundOut>,
    echo: EchoCancelling,
    incoming: UnboundedReceiver<Incoming>,
    heard_watcher: Option<HeardWatcher>,
    own_sounds: Option<Arc<dyn SoundOut>>,
    enrolment: Option<EnrolmentEvents>,
    /// The number the microphone stamps its frames with; the enrolment
    /// recorder raises it at each run start and end.
    capture_generation: CaptureGeneration,
    mute_gate: MuteGate,
}

/// A voice for this microphone and speaker, and the inbox the connection
/// feeds it through.
pub fn desktop_voice(
    sound_in: Arc<dyn SoundIn>,
    sound_out: Arc<dyn SoundOut>,
    echo: EchoCancelling,
) -> (VoiceInbox, ListeningSwitch, DesktopVoice) {
    let (sender, incoming) = unbounded();
    let mute_gate = MuteGate::default();
    (
        VoiceInbox {
            incoming: sender.clone(),
        },
        ListeningSwitch {
            incoming: sender,
            mute_gate: mute_gate.clone(),
        },
        DesktopVoice {
            sound_in,
            sound_out,
            echo,
            incoming,
            heard_watcher: None,
            own_sounds: None,
            enrolment: None,
            capture_generation: CaptureGeneration::default(),
            mute_gate,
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

impl DesktopVoice {
    /// Also hand every report of how much speech was heard to `watcher`, the
    /// same `Played` that goes to the server, with the loudness of the speech
    /// from there on. See [`HeardWatcher`].
    pub fn with_heard_watcher(
        self,
        watcher: impl Fn(&Played, Option<&SpeechLoudness>) + Send + Sync + 'static,
    ) -> Self {
        Self {
            heard_watcher: Some(Arc::new(watcher)),
            ..self
        }
    }

    /// Play the app's own sounds on `speaker`, a second speaker apart from the
    /// reply's. Without it they are ignored.
    pub fn with_own_sounds(self, speaker: Arc<dyn SoundOut>) -> Self {
        Self {
            own_sounds: Some(speaker),
            ..self
        }
    }

    /// Let the enrolment screens record takes from the microphone: `events`
    /// hears the levels, the takes and the failures.
    pub fn with_enrolment(self, events: EnrolmentEvents) -> Self {
        Self {
            enrolment: Some(events),
            ..self
        }
    }

    /// The capture generation the microphone stamps its frames with (see
    /// `DeviceSoundIn::with_capture_generation`). The recorder raises it at
    /// each run start and end, and the microphone drops what was captured
    /// before.
    pub fn with_capture_generation(self, capture_generation: CaptureGeneration) -> Self {
        Self {
            capture_generation,
            ..self
        }
    }

    /// Stream the microphone and play the speech until the microphone ends.
    /// The microphone is open only while listening is on, which it is not
    /// at the start. The speaker is on its own clock: how much of the speech
    /// is heard is reported whether or not the microphone is open.
    pub async fn run(self, link: Arc<dyn VoiceLink>) {
        let Self {
            sound_in,
            sound_out,
            echo,
            incoming,
            heard_watcher,
            own_sounds,
            enrolment,
            capture_generation,
            mute_gate,
        } = self;
        let outbox = Arc::new(SharedOutbox::default());
        let speech = Speech {
            machine: PlaybackMachine::new(),
            far_end: FarEnd::default(),
            loudness: SpokenLoudness::default(),
            sound_out,
            outbox: outbox.clone(),
            heard_watcher,
            own: own_sounds.map(OwnSpeaker::new),
            mute_gate: mute_gate.clone(),
            mutes_handled: 0,
        };
        let voice = std::pin::pin!(voice_loop(
            sound_in,
            echo,
            incoming,
            speech,
            enrolment
                .map(|events| EnrolmentRun::with_capture_generation(events, capture_generation)),
        ));
        let on_muted = |number| mute_gate.tell_in_effect(number);
        let sender = std::pin::pin!(send_outgoing(&outbox, &*link, &on_muted));
        // The sender never ends by itself: the voice ending ends both.
        futures::future::select(voice, sender).await;
    }
}

/// Wait for the next microphone frame. Never ready while listening is off.
async fn next_frame(microphone: &mut Option<Stream<'static, AudioFrame>>) -> Option<AudioFrame> {
    match microphone {
        Some(stream) => stream.next().await,
        None => std::future::pending().await,
    }
}

/// The one way a capture is made: at a run's start and end, when listening
/// opens, when the microphone is lost, and when another one is chosen. It opens
/// the chosen microphone (the default when it is gone) after the old stream let
/// go of the device. A recording run started or ended: the capture starts fresh. The stream
/// with its queue, partial frame and resampler, and the echo canceller with
/// the samples it holds, are dropped, so nothing captured on one side of the
/// boundary is read on the other. The microphone opens again when `open`: for
/// the run, or for listening after it. Listening has a short gap.
async fn fresh_capture(
    sound_in: &dyn SoundIn,
    echo: EchoCancelling,
    microphone: &mut Option<Stream<'static, AudioFrame>>,
    canceller: &mut Option<EchoCanceller>,
    speech: &mut Speech,
    open: bool,
) -> Result<(), PortError> {
    // The old stream goes first, so it lets go of the device.
    *microphone = None;
    *canceller = None;
    if open {
        let muted = speech.mute_gate.closed(speech.mutes_handled);
        let (stream, new) = open_microphone(sound_in, echo, muted).await?;
        *microphone = Some(stream);
        *canceller = new;
        // The new capture starts from the speakers' position now.
        speech.catch_up();
    }
    Ok(())
}

/// A run ended (`change` is Some): a fresh capture, open again only for
/// listening.
#[allow(clippy::too_many_arguments)] // the capture's parts, the speech and the recovery
async fn after_run(
    change: Option<MicrophoneWanted>,
    listening_on: bool,
    sound_in: &dyn SoundIn,
    echo: EchoCancelling,
    microphone: &mut Option<Stream<'static, AudioFrame>>,
    canceller: &mut Option<EchoCanceller>,
    speech: &mut Speech,
    recovery: &mut Recovery,
) {
    if change.is_none() {
        return;
    }
    recovery.attempt();
    if let Err(error) =
        fresh_capture(sound_in, echo, microphone, canceller, speech, listening_on).await
    {
        recovery.open_failed(&error, listening_on);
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
    Tick,
    /// The device is let go for the mute with this number.
    Released(u64),
}

/// Wait until the device is let go for a mute. Never ready without one.
async fn next_release(releasing: &mut Option<BoxFuture<'static, u64>>) -> u64 {
    match releasing {
        Some(release) => {
            let number = release.await;
            *releasing = None;
            number
        }
        None => std::future::pending().await,
    }
}

/// The speech: the state machine and what carries its commands out.
struct Speech {
    machine: PlaybackMachine,
    far_end: FarEnd,
    /// How loud the speech in the speaker is, for the figure's mouth.
    loudness: SpokenLoudness,
    sound_out: Arc<dyn SoundOut>,
    outbox: Arc<SharedOutbox>,
    heard_watcher: Option<HeardWatcher>,
    /// The second speaker. Nothing above sees it.
    own: Option<OwnSpeaker>,
    mute_gate: MuteGate,
    /// The number of the last mute the voice let go of the microphone for.
    mutes_handled: u64,
}

impl Speech {
    /// A capture opens: what the speakers played while no microphone listened
    /// is not given to the echo canceller. What is queued and not heard yet is.
    fn catch_up(&mut self) {
        self.far_end
            .catch_up(self.sound_out.position().samples_played);
        if let Some(own) = self.own.as_mut() {
            own.catch_up();
        }
    }

    /// Queue a report for the server, and show it to the watcher.
    fn report(&self, played: Played, loudness: Option<&SpeechLoudness>, must_keep: bool) {
        if let Some(watcher) = &self.heard_watcher {
            watcher(&played, loudness);
        }
        self.outbox.push_report(played, must_keep);
    }

    /// Carry out the machine's commands. `frame` is the speech that arrived,
    /// for `Command::Play`.
    async fn carry_out(&mut self, commands: Vec<Command>, mut frame: Option<AudioFrame>) {
        for command in commands {
            match command {
                Command::Play => {
                    let Some(frame) = frame.take() else { continue };
                    let samples = frame.samples.clone();
                    match self.sound_out.play(vec![frame]).await {
                        Ok(()) => {
                            self.far_end.queued(&samples);
                            self.loudness.written(samples);
                        }
                        Err(error) => {
                            eprintln!("heem: could not play speech: {error}");
                            self.machine.on_play_failed(samples.len());
                        }
                    }
                }
                Command::StopSpeakerAndAck { held } => {
                    // The speaker stops first, so nothing more is heard, and
                    // the report names the position the stop returned.
                    let heard = self.sound_out.stop().await.samples_played;
                    self.far_end.reset();
                    self.loudness.reset();
                    let samples_played = self.machine.on_stopped(heard, held);
                    self.report(
                        Played {
                            samples_played,
                            output_delay_ms: 0,
                            playback_stopped: true,
                        },
                        None,
                        true,
                    );
                }
                Command::StopSpeaker => {
                    self.sound_out.stop().await;
                    self.far_end.reset();
                    self.loudness.reset();
                }
                Command::Report {
                    samples_played,
                    must_keep,
                } => {
                    let heard = samples_played.saturating_sub(self.machine.carried());
                    let loudness = self.loudness.ahead(heard, samples_played);
                    self.report(
                        Played {
                            samples_played,
                            output_delay_ms: 0,
                            playback_stopped: false,
                        },
                        Some(&loudness),
                        must_keep,
                    );
                }
            }
        }
    }
}

/// Open the microphone, with the echo canceller that goes with it. When
/// `muted` is ready, now or meanwhile, it is not opened: an opening that is
/// under way is given up, and its stream is dropped with it.
async fn open_microphone(
    sound_in: &dyn SoundIn,
    echo: EchoCancelling,
    muted: impl Future<Output = ()>,
) -> Result<(Stream<'static, AudioFrame>, Option<EchoCanceller>), PortError> {
    let muted = std::pin::pin!(muted);
    // The mute is looked at first, so while muted nothing is even started.
    let stream = match futures::future::select(muted, sound_in.open()).await {
        futures::future::Either::Left(_) => {
            return Err(PortError::refused("the microphone is muted"));
        }
        futures::future::Either::Right((stream, _)) => stream?,
    };
    let canceller = new_canceller(echo)
        .map_err(|error| PortError::other(format!("could not start echo cancelling: {error}")))?;
    Ok((stream, canceller))
}

/// When a lost microphone is opened again while listening is on. Every loss
/// is followed by a longer wait, and after `MAX_LOSSES` in a row it stops until
/// listening is switched on again or a new microphone is chosen. A microphone
/// that lasted `STABLE` before it was lost starts the count again.
struct Recovery {
    losses_in_a_row: u32,
    last_attempt: Instant,
    retry_at: Option<Instant>,
}

impl Recovery {
    const MAX_LOSSES: u32 = 5;
    const FIRST_WAIT: Duration = Duration::from_millis(250);
    const LONGEST_WAIT: Duration = Duration::from_secs(8);
    const STABLE: Duration = Duration::from_secs(10);

    fn new() -> Self {
        Self {
            losses_in_a_row: 0,
            last_attempt: Instant::now(),
            retry_at: None,
        }
    }

    /// Start over: listening was switched on, or a microphone was chosen.
    fn reset(&mut self) {
        self.losses_in_a_row = 0;
        self.retry_at = None;
    }

    /// The microphone is being opened.
    fn attempt(&mut self) {
        self.last_attempt = Instant::now();
        self.retry_at = None;
    }

    /// The microphone was lost, or opening it failed: plan the next try.
    fn lost(&mut self) {
        if self.last_attempt.elapsed() >= Self::STABLE {
            self.losses_in_a_row = 0;
        }
        self.losses_in_a_row += 1;
        self.retry_at = (self.losses_in_a_row <= Self::MAX_LOSSES).then(|| {
            let doublings = (self.losses_in_a_row - 1).min(16);
            Instant::now() + (Self::FIRST_WAIT * 2u32.pow(doublings)).min(Self::LONGEST_WAIT)
        });
    }

    /// Opening the capture failed. While listening is on it is tried again
    /// after a wait, whatever asked for the capture (listening, a new choice,
    /// a run's start or end).
    fn open_failed(&mut self, error: &PortError, listening_on: bool) {
        eprintln!("heem: could not open the microphone: {error}");
        if listening_on {
            self.lost();
            if self.retry_at.is_none() {
                eprintln!(
                    "heem: the microphone stays closed until listening or the choice changes"
                );
            }
        }
    }

    fn due(&self) -> bool {
        self.retry_at.is_some_and(|at| Instant::now() >= at)
    }
}

/// Take the far end out of a microphone frame and queue it for the server.
/// While the enrolment recorder runs it takes the sound instead, and neither
/// the wake word nor a held key hears it. Every run boundary starts a fresh
/// stream and canceller, so what comes out is of the current capture
/// generation.
fn queue_frame(
    speech: &mut Speech,
    canceller: &mut Option<EchoCanceller>,
    enrolment: &mut Option<EnrolmentRun>,
    frame: AudioFrame,
) {
    // Checked here, where every frame comes by, also those of a recording.
    if !speech.mute_gate.passes(speech.mutes_handled) {
        return;
    }
    let heard = speech.sound_out.position().samples_played;
    let mut far_end = speech.far_end.frame(heard);
    // The own sounds on the second speaker are part of what the microphone
    // hears, so the canceller gets them too.
    if let Some(own) = speech.own.as_mut() {
        far_end = mixed(far_end, &own.far_end_frame());
    }
    let cleaned = match canceller.as_mut() {
        Some(canceller) => {
            canceller.push_played(&far_end);
            canceller.clean(&frame)
        }
        None => frame,
    };
    if let Some(run) = enrolment.as_mut()
        && !run.route(run.generation(), &cleaned)
    {
        return;
    }
    speech.outbox.push_mic(encode_frame(&cleaned));
}

/// The microphone ended (unplugged): capture stops, and a recording fails.
fn microphone_ended(
    microphone: &mut Option<Stream<'static, AudioFrame>>,
    canceller: &mut Option<EchoCanceller>,
    enrolment: &mut Option<EnrolmentRun>,
) {
    *microphone = None;
    *canceller = None;
    if let Some(run) = enrolment.as_mut()
        && run.muted()
    {
        run.fail(FailedReason::MicrophoneNotFound);
    }
}

/// Queue every frame the microphone has ready now, without waiting for more.
fn queue_ready_frames(
    speech: &mut Speech,
    microphone: &mut Option<Stream<'static, AudioFrame>>,
    canceller: &mut Option<EchoCanceller>,
    enrolment: &mut Option<EnrolmentRun>,
) {
    while let Some(stream) = microphone.as_mut() {
        match stream.next().now_or_never() {
            Some(Some(frame)) => queue_frame(speech, canceller, enrolment, frame),
            Some(None) => microphone_ended(microphone, canceller, enrolment),
            None => break,
        }
    }
}

/// Sound captured before now is not used, also what the microphone still holds
/// in a partial frame. It raises the capture generation by two: an odd one
/// means that the enrolment recorder runs. A running recorder is left alone,
/// since a held key does not hear the microphone then.
fn drop_captured_sound(enrolment: &Option<EnrolmentRun>) {
    if let Some(run) = enrolment
        && !run.muted()
    {
        run.capture_generation().fetch_add(2, Ordering::AcqRel);
    }
}

async fn voice_loop(
    sound_in: Arc<dyn SoundIn>,
    echo: EchoCancelling,
    incoming: UnboundedReceiver<Incoming>,
    mut speech: Speech,
    mut enrolment: Option<EnrolmentRun>,
) {
    let mut microphone: Option<Stream<'static, AudioFrame>> = None;
    let mut canceller: Option<EchoCanceller> = None;
    // Whether listening is on. The enrolment recorder may hold the
    // microphone open while it is off.
    let mut listening_on = false;
    // Whether a recording may run: unlocked and not muted.
    let mut recording_allowed = false;
    // A microphone that ends (unplugged) is opened again while listening is
    // on, on the default when the chosen one is gone, with a back-off and a limit.
    let mut recovery = Recovery::new();
    // Whether the push-to-talk key is held, with or without a connection.
    let mut push_to_talk_held = false;
    let mut incoming = incoming.fuse();
    let mut tick = Delay::new(TICK);
    // A mute that waits until the device is let go. The wait is no part of
    // what this loop waits on, so the speech goes on meanwhile.
    let mut releasing: Option<BoxFuture<'static, u64>> = None;
    loop {
        let wake = futures::select! {
            number = next_release(&mut releasing).fuse() => Wake::Released(number),
            frame = next_frame(&mut microphone).fuse() => Wake::Frame(frame),
            event = incoming.next() => Wake::Event(event),
            _ = (&mut tick).fuse() => Wake::Tick,
        };
        match wake {
            // The microphone ended (unplugged): it opens again while listening
            // is on; the speech and its reports go on. A running recording
            // ends as failed; no fresh capture is made here, listening, when
            // on, brings the microphone back below, with its back-off.
            Wake::Frame(None) => {
                microphone_ended(&mut microphone, &mut canceller, &mut enrolment);
                if listening_on {
                    recovery.lost();
                }
            }
            Wake::Frame(Some(frame)) => {
                queue_frame(&mut speech, &mut canceller, &mut enrolment, frame);
            }
            Wake::Tick => {
                tick.reset(TICK);
                let heard = speech.sound_out.position().samples_played;
                let commands = speech.machine.on_tick(heard);
                speech.carry_out(commands, None).await;
                // A lost microphone is opened again after its wait.
                if listening_on && microphone.is_none() && recovery.due() {
                    recovery.attempt();
                    if let Err(error) = fresh_capture(
                        &*sound_in,
                        echo,
                        &mut microphone,
                        &mut canceller,
                        &mut speech,
                        true,
                    )
                    .await
                    {
                        recovery.open_failed(&error, listening_on);
                    }
                }
            }
            Wake::Event(None) => {
                if microphone.is_none() {
                    return;
                }
            }
            // Listening only switches the microphone. The speech is not
            // touched.
            Wake::Event(Some(Incoming::Listening(true))) => {
                listening_on = true;
                recovery.reset();
                if microphone.is_some() {
                    continue;
                }
                // fresh_capture starts the capture from the speakers' position
                // now, not from what was played while it was closed.
                recovery.attempt();
                if let Err(error) = fresh_capture(
                    &*sound_in,
                    echo,
                    &mut microphone,
                    &mut canceller,
                    &mut speech,
                    true,
                )
                .await
                {
                    recovery.open_failed(&error, listening_on);
                }
            }
            Wake::Event(Some(event @ (Incoming::Listening(false) | Incoming::Pause))) => {
                listening_on = false;
                // The server ends what was said at a silence. Without one it would
                // join it to what is said after the pause, hours later perhaps.
                let recording = enrolment.as_ref().is_some_and(|run| run.muted());
                if matches!(event, Incoming::Pause) && !recording {
                    let silence = AudioFrame {
                        samples: vec![0; FRAME_SAMPLES],
                    };
                    for _ in 0..PAUSE_SILENCE_FRAMES {
                        speech.outbox.push_mic(encode_frame(&silence));
                    }
                }
                // A running enrolment keeps the microphone until it ends.
                if !enrolment.as_ref().is_some_and(|run| run.muted()) {
                    microphone = None;
                    canceller = None;
                }
            }
            Wake::Event(Some(Incoming::RecordingAllowed(now_allowed))) => {
                recording_allowed = now_allowed;
                // Locking the computer or muting cancels a recording, also when
                // listening is off and no `Listening` event follows.
                if !recording_allowed
                    && let Some(run) = enrolment.as_mut()
                    && run.muted()
                {
                    let change = run.fail(FailedReason::MicrophoneNotAllowed);
                    after_run(
                        change,
                        listening_on,
                        &*sound_in,
                        echo,
                        &mut microphone,
                        &mut canceller,
                        &mut speech,
                        &mut recovery,
                    )
                    .await;
                }
            }
            // It comes after the messages that closed the microphone and ended
            // a recording. Here the capture goes in any case.
            Wake::Event(Some(Incoming::Muted(number))) => {
                microphone = None;
                canceller = None;
                speech.mutes_handled = number;
                // An opening that was given up may still be busy with the
                // device. A later mute takes the place of this one.
                let sound_in = sound_in.clone();
                releasing = Some(Box::pin(async move {
                    sound_in.released().await;
                    number
                }));
            }
            // Behind what was recorded before the mute.
            Wake::Released(number) => speech.outbox.push_muted(number),
            Wake::Event(Some(Incoming::Enrolment(command))) => {
                let Some(run) = enrolment.as_mut() else {
                    continue;
                };
                match command {
                    EnrolmentCommand::Start(kind) => {
                        // Not before the computer is known to be unlocked, and
                        // not while muted.
                        if !recording_allowed {
                            run.fail(FailedReason::MicrophoneNotAllowed);
                            continue;
                        }
                        // A new take in a running run is no boundary.
                        if run.start(kind).is_none() {
                            continue;
                        }
                        // The run starts on a fresh capture, on the microphone
                        // chosen now.
                        recovery.attempt();
                        if let Err(error) = fresh_capture(
                            &*sound_in,
                            echo,
                            &mut microphone,
                            &mut canceller,
                            &mut speech,
                            true,
                        )
                        .await
                        {
                            eprintln!("heem: could not open the microphone: {error}");
                            let change = run.fail(FailedReason::of_error(&error));
                            after_run(
                                change,
                                listening_on,
                                &*sound_in,
                                echo,
                                &mut microphone,
                                &mut canceller,
                                &mut speech,
                                &mut recovery,
                            )
                            .await;
                        }
                    }
                    EnrolmentCommand::Pause
                    | EnrolmentCommand::Cancel
                    | EnrolmentCommand::Finish => {
                        let change = run.end();
                        after_run(
                            change,
                            listening_on,
                            &*sound_in,
                            echo,
                            &mut microphone,
                            &mut canceller,
                            &mut speech,
                            &mut recovery,
                        )
                        .await;
                    }
                }
            }
            Wake::Event(Some(Incoming::OwnSound(kind, samples))) => {
                if let Some(own) = speech.own.as_mut() {
                    let capture_open = microphone.is_some();
                    own.play_while(capture_open, kind, samples, Instant::now())
                        .await;
                }
            }
            // The chosen microphone changed: open it again on the new choice.
            // This holds while listening is on, also when the microphone is
            // absent (a lost one, or an open that failed: a new choice is a
            // new try). During a recording run nothing changes: a run keeps
            // its capture whole, and the choice is read when the next capture
            // is made (the run's end, or the next run).
            Wake::Event(Some(Incoming::Reopen)) => {
                let recording = enrolment.as_ref().is_some_and(|run| run.muted());
                if !listening_on || recording {
                    continue;
                }
                recovery.reset();
                recovery.attempt();
                if let Err(error) = fresh_capture(
                    &*sound_in,
                    echo,
                    &mut microphone,
                    &mut canceller,
                    &mut speech,
                    true,
                )
                .await
                {
                    recovery.open_failed(&error, listening_on);
                }
            }
            Wake::Event(Some(Incoming::EndConversation(sent))) => speech.outbox.push_end(sent),
            Wake::Event(Some(Incoming::PushToTalk(change))) => {
                match change {
                    PushToTalkChange::Pressed => push_to_talk_held = true,
                    PushToTalkChange::Released => {
                        push_to_talk_held = false;
                        // The frames the microphone has ready were recorded
                        // before the release, so they go before it. `select!`
                        // picks at random between a frame and this event.
                        queue_ready_frames(
                            &mut speech,
                            &mut microphone,
                            &mut canceller,
                            &mut enrolment,
                        );
                    }
                    PushToTalkChange::Cancelled => {
                        push_to_talk_held = false;
                        // A new hold may follow at once (the toggle).
                        drop_captured_sound(&enrolment);
                    }
                }
                speech.outbox.push_push_to_talk(change);
            }
            Wake::Event(Some(Incoming::Speech(bytes))) => {
                // A frame of the wrong size is not played, but the answer has
                // started: a later stop must still be reported.
                let frame = decode_frame(&bytes);
                let samples = frame.as_ref().map_or(0, |frame| frame.samples.len());
                let commands = speech.machine.on_audio(samples);
                speech.carry_out(commands, frame).await;
            }
            Wake::Event(Some(Incoming::State(state))) => {
                let commands = speech.machine.on_server_state(state);
                speech.carry_out(commands, None).await;
            }
            Wake::Event(Some(Incoming::Session(event))) => {
                let ended = matches!(event, SessionEvent::Ended(_));
                let signed_in = matches!(event, SessionEvent::SignedIn(_));
                // What was recorded before the sign-in is not in the request:
                // it goes to the old queue, which the sign-in empties.
                if signed_in && push_to_talk_held {
                    queue_ready_frames(
                        &mut speech,
                        &mut microphone,
                        &mut canceller,
                        &mut enrolment,
                    );
                    drop_captured_sound(&enrolment);
                }
                speech.outbox.on_session_event(event);
                // The new connection knows nothing of a key that is still
                // held: what is said from now on is the request.
                if signed_in && push_to_talk_held {
                    speech.outbox.push_push_to_talk(PushToTalkChange::Pressed);
                }
                if ended {
                    let commands = speech.machine.on_session_ended();
                    speech.carry_out(commands, None).await;
                }
            }
        }
    }
}
