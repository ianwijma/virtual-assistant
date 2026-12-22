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
//! them to the microphone, the speaker and the clock.
//!
//! One binary message is one 20 ms frame of 320 `i16` samples, little-endian,
//! mono, 16 kHz, in both directions.

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::{FutureExt, StreamExt};
use futures_timer::Delay;
use heem_bridge::relay::{RelayCore, SessionEvent, SessionId};
use heem_core::ports::sound::{SoundIn, SoundOut};
use heem_core::ports::{PortError, Stream};
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::voice::{DeviceState, Played, VoiceState};
use heem_voice::echo::EchoCanceller;

mod far_end;
#[cfg(test)]
mod joined_tests;
mod outbox;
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
use outbox::{SharedOutbox, send_outgoing};
use playback::{Command, PlaybackMachine};

/// Bytes in one frame on the wire.
const FRAME_BYTES: usize = FRAME_SAMPLES * 2;

/// The voice's own clock: how often it checks how much was heard.
const TICK: Duration = Duration::from_millis(20);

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
}

#[async_trait::async_trait]
impl VoiceLink for RelayCore {
    async fn send_binary(&self, session: SessionId, bytes: Vec<u8>) -> bool {
        RelayCore::send_binary(self, session, bytes).await
    }

    async fn send_played(&self, session: SessionId, played: Played) -> bool {
        self.send_message_in(session, &played).await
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
    /// The computer is known to be unlocked (true) or not (false). Sent
    /// apart from `Listening`, which stays off when nobody asked for listening.
    Unlocked(bool),
    /// The enrolment screens ask the recorder for something.
    Enrolment(EnrolmentCommand),
    /// The chosen microphone changed: an open microphone opens again.
    Reopen,
}

/// Switches the microphone on and off. Listening starts off. The listening
/// setting switches it (see `listening`).
#[derive(Clone)]
pub struct ListeningSwitch {
    incoming: UnboundedSender<Incoming>,
}

impl ListeningSwitch {
    /// Open the microphone (on) or close it (off). While it is off nothing
    /// is captured and nothing is sent. The speaker is not touched.
    pub fn set(&self, on: bool) {
        let _ = self.incoming.unbounded_send(Incoming::Listening(on));
    }

    /// Tell whether the computer is known to be unlocked. A recording is
    /// cancelled at a lock and refused until unlocked.
    pub fn set_unlocked(&self, unlocked: bool) {
        let _ = self.incoming.unbounded_send(Incoming::Unlocked(unlocked));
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

/// Called with every report of how much speech was heard, as it is made.
/// The page uses these to time the figure's tags (the audio clock).
pub type HeardWatcher = Arc<dyn Fn(&Played) + Send + Sync>;

/// The desktop's microphone and speaker, ready to run.
pub struct DesktopVoice {
    sound_in: Arc<dyn SoundIn>,
    sound_out: Arc<dyn SoundOut>,
    echo: EchoCancelling,
    incoming: UnboundedReceiver<Incoming>,
    heard_watcher: Option<HeardWatcher>,
    enrolment: Option<EnrolmentEvents>,
    /// The number the microphone stamps its frames with; the enrolment
    /// recorder raises it at each run start and end.
    capture_generation: CaptureGeneration,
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
            heard_watcher: None,
            enrolment: None,
            capture_generation: CaptureGeneration::default(),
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
    /// same `Played` that goes to the server. The page uses these to time the
    /// figure's tags (the audio clock).
    pub fn with_heard_watcher(self, watcher: impl Fn(&Played) + Send + Sync + 'static) -> Self {
        Self {
            heard_watcher: Some(Arc::new(watcher)),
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
            enrolment,
            capture_generation,
        } = self;
        let outbox = Arc::new(SharedOutbox::default());
        let voice = std::pin::pin!(voice_loop(
            sound_in,
            sound_out,
            echo,
            incoming,
            outbox.clone(),
            heard_watcher,
            enrolment
                .map(|events| EnrolmentRun::with_capture_generation(events, capture_generation)),
        ));
        let sender = std::pin::pin!(send_outgoing(&outbox, &*link));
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
    open: bool,
) -> Result<(), PortError> {
    // The old stream goes first, so it lets go of the device.
    *microphone = None;
    *canceller = None;
    if open {
        let (stream, new) = open_microphone(sound_in, echo).await?;
        *microphone = Some(stream);
        *canceller = new;
    }
    Ok(())
}

/// A run ended (`change` is Some): a fresh capture, open again only for
/// listening.
async fn after_run(
    change: Option<MicrophoneWanted>,
    listening_on: bool,
    sound_in: &dyn SoundIn,
    echo: EchoCancelling,
    microphone: &mut Option<Stream<'static, AudioFrame>>,
    canceller: &mut Option<EchoCanceller>,
    recovery: &mut Recovery,
) {
    if change.is_none() {
        return;
    }
    recovery.attempt();
    if let Err(error) = fresh_capture(sound_in, echo, microphone, canceller, listening_on).await {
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
}

/// The speech: the state machine and what carries its commands out.
struct Speech {
    machine: PlaybackMachine,
    far_end: FarEnd,
    sound_out: Arc<dyn SoundOut>,
    outbox: Arc<SharedOutbox>,
    heard_watcher: Option<HeardWatcher>,
}

impl Speech {
    /// Queue a report for the server, and show it to the watcher.
    fn report(&self, played: Played, must_keep: bool) {
        if let Some(watcher) = &self.heard_watcher {
            watcher(&played);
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
                        Ok(()) => self.far_end.queued(&samples),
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
                    let samples_played = self.machine.on_stopped(heard, held);
                    self.report(
                        Played {
                            samples_played,
                            output_delay_ms: 0,
                            playback_stopped: true,
                        },
                        true,
                    );
                }
                Command::StopSpeaker => {
                    self.sound_out.stop().await;
                    self.far_end.reset();
                }
                Command::Report {
                    samples_played,
                    must_keep,
                } => self.report(
                    Played {
                        samples_played,
                        output_delay_ms: 0,
                        playback_stopped: false,
                    },
                    must_keep,
                ),
            }
        }
    }
}

/// Open the microphone, with the echo canceller that goes with it.
async fn open_microphone(
    sound_in: &dyn SoundIn,
    echo: EchoCancelling,
) -> Result<(Stream<'static, AudioFrame>, Option<EchoCanceller>), PortError> {
    let stream = sound_in.open().await?;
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

async fn voice_loop(
    sound_in: Arc<dyn SoundIn>,
    sound_out: Arc<dyn SoundOut>,
    echo: EchoCancelling,
    incoming: UnboundedReceiver<Incoming>,
    outbox: Arc<SharedOutbox>,
    heard_watcher: Option<HeardWatcher>,
    mut enrolment: Option<EnrolmentRun>,
) {
    let mut microphone: Option<Stream<'static, AudioFrame>> = None;
    let mut canceller: Option<EchoCanceller> = None;
    // Whether listening is on. The enrolment recorder may hold the
    // microphone open while it is off.
    let mut listening_on = false;
    // Whether the computer is known to be unlocked. A recording needs it.
    let mut unlocked = false;
    // A microphone that ends (unplugged) is opened again while listening is
    // on, on the default when the chosen one is gone, with a back-off and a limit.
    let mut recovery = Recovery::new();
    let mut incoming = incoming.fuse();
    let mut tick = Delay::new(TICK);
    let mut speech = Speech {
        machine: PlaybackMachine::new(),
        far_end: FarEnd::default(),
        sound_out,
        outbox,
        heard_watcher,
    };
    loop {
        let wake = futures::select! {
            frame = next_frame(&mut microphone).fuse() => Wake::Frame(frame),
            event = incoming.next() => Wake::Event(event),
            _ = (&mut tick).fuse() => Wake::Tick,
        };
        match wake {
            // The microphone ended (unplugged): it opens again while listening
            // is on; the speech and its reports go on.
            Wake::Frame(None) => {
                microphone = None;
                canceller = None;
                if let Some(run) = enrolment.as_mut()
                    && run.muted()
                {
                    // The run ends as failed. The capture is already gone, so
                    // no fresh one is made here: listening, when on, brings
                    // the microphone back below, with its back-off.
                    run.fail(FailedReason::MicrophoneNotFound);
                }
                if listening_on {
                    recovery.lost();
                }
            }
            Wake::Frame(Some(frame)) => {
                let heard = speech.sound_out.position().samples_played;
                let far_end = speech.far_end.frame(heard);
                let cleaned = match canceller.as_mut() {
                    Some(canceller) => {
                        canceller.push_played(&far_end);
                        canceller.clean(&frame)
                    }
                    None => frame,
                };
                // While the enrolment recorder runs it takes the sound and the
                // wake word does not hear it. Every run boundary starts a fresh
                // stream and canceller, so what comes out is of the current
                // capture generation.
                if let Some(run) = enrolment.as_mut()
                    && !run.route(run.generation(), &cleaned)
                {
                    continue;
                }
                speech.outbox.push_mic(encode_frame(&cleaned));
            }
            Wake::Tick => {
                tick.reset(TICK);
                let heard = speech.sound_out.position().samples_played;
                let commands = speech.machine.on_tick(heard);
                speech.carry_out(commands, None).await;
                // A lost microphone is opened again after its wait.
                if listening_on && microphone.is_none() && recovery.due() {
                    recovery.attempt();
                    if let Err(error) =
                        fresh_capture(&*sound_in, echo, &mut microphone, &mut canceller, true).await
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
                recovery.attempt();
                if let Err(error) =
                    fresh_capture(&*sound_in, echo, &mut microphone, &mut canceller, true).await
                {
                    recovery.open_failed(&error, listening_on);
                }
            }
            Wake::Event(Some(Incoming::Listening(false))) => {
                listening_on = false;
                // A running enrolment keeps the microphone until it ends.
                if !enrolment.as_ref().is_some_and(|run| run.muted()) {
                    microphone = None;
                    canceller = None;
                }
            }
            Wake::Event(Some(Incoming::Unlocked(now_unlocked))) => {
                unlocked = now_unlocked;
                // Locking the computer cancels a recording, also when listening
                // is off and no `Listening` event follows.
                if !unlocked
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
                        &mut recovery,
                    )
                    .await;
                }
            }
            Wake::Event(Some(Incoming::Enrolment(command))) => {
                let Some(run) = enrolment.as_mut() else {
                    continue;
                };
                match command {
                    EnrolmentCommand::Start(kind) => {
                        // Not before the computer is known to be unlocked.
                        if !unlocked {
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
                        if let Err(error) =
                            fresh_capture(&*sound_in, echo, &mut microphone, &mut canceller, true)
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
                            &mut recovery,
                        )
                        .await;
                    }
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
                if let Err(error) =
                    fresh_capture(&*sound_in, echo, &mut microphone, &mut canceller, true).await
                {
                    recovery.open_failed(&error, listening_on);
                }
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
                speech.outbox.on_session_event(event);
                if ended {
                    let commands = speech.machine.on_session_ended();
                    speech.carry_out(commands, None).await;
                }
            }
        }
    }
}
