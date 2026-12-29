//! The microphone opens again when the choice changes and when it is lost.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use heem_bridge::playback::PlaybackMachine;
use heem_bridge::relay::{SessionEvent, SessionId};
use heem_core::fakes::{FakeClock, FakeSoundOut};
use heem_core::ports::sound::SoundIn;
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::ids::Timestamp;

use super::far_end::FarEnd;
use super::mute_gate::MuteGate;
use super::outbox::Outgoing;
use super::recovery::Recovery;
use super::{EchoCancelling, Incoming, SharedOutbox, Speech, voice_loop};

/// What a stream of the counting microphone does.
#[derive(Clone, Copy)]
enum Behaviour {
    /// One frame, then it stays open.
    Stays,
    /// The first stream ends after its frame; the others stay.
    FirstEnds,
    /// Every stream ends after its frame (a flaky input that stays listed).
    AlwaysEnds,
    /// The first open fails (the device is busy); the others stay.
    FirstFails,
}

/// A microphone that counts its opens.
struct CountingMicrophone {
    opens: Arc<AtomicUsize>,
    behaviour: Behaviour,
}

#[async_trait::async_trait]
impl SoundIn for CountingMicrophone {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        let earlier = self.opens.fetch_add(1, Ordering::SeqCst);
        let frame = AudioFrame {
            samples: vec![0; FRAME_SAMPLES],
        };
        let first = futures::stream::iter([frame]);
        match self.behaviour {
            Behaviour::FirstFails if earlier == 0 => Err(PortError::unavailable("busy")),
            Behaviour::AlwaysEnds => Ok(boxed(first)),
            Behaviour::FirstEnds if earlier == 0 => Ok(boxed(first)),
            _ => Ok(boxed(first.chain(futures::stream::pending()))),
        }
    }
}

/// Speech on a speaker nobody hears, into this outbox.
fn speech_into(outbox: Arc<SharedOutbox>, mute_gate: MuteGate) -> Speech {
    Speech {
        machine: PlaybackMachine::new(),
        far_end: FarEnd::default(),
        loudness: Default::default(),
        sound_out: Arc::new(FakeSoundOut::new(Arc::new(FakeClock::new(Timestamp(0))))),
        outbox,
        heard_watcher: None,
        own: None,
        mute_gate,
        mutes_handled: 0,
    }
}

/// Run the voice loop on `messages`, and return how often the microphone opened.
async fn opens_after(behaviour: Behaviour, messages: Vec<Incoming>, wait: Duration) -> usize {
    let opens = Arc::new(AtomicUsize::new(0));
    let (sender, incoming) = unbounded();
    for message in messages {
        sender.unbounded_send(message).unwrap();
    }
    let voice = voice_loop(
        Arc::new(CountingMicrophone {
            opens: opens.clone(),
            behaviour,
        }),
        EchoCancelling::Off,
        incoming,
        speech_into(Arc::default(), MuteGate::default()),
        None,
        Recovery::new(None),
    );
    let _ = tokio::time::timeout(wait, voice).await;
    opens.load(Ordering::SeqCst)
}

/// A microphone that hears a frame every millisecond, or that never gets open.
/// Its device is let go when `released` says so.
struct BusyMicrophone {
    opens: bool,
    released: tokio::sync::watch::Receiver<bool>,
}

#[async_trait::async_trait]
impl SoundIn for BusyMicrophone {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        if !self.opens {
            return std::future::pending().await;
        }
        Ok(boxed(futures::stream::unfold((), |()| async {
            tokio::time::sleep(Duration::from_millis(1)).await;
            let samples = vec![1; FRAME_SAMPLES];
            Some((AudioFrame { samples }, ()))
        })))
    }

    async fn released(&self) {
        let _ = self.released.clone().wait_for(|released| *released).await;
    }
}

/// What a listening voice with this microphone queues for the server: the
/// messages to it, its gate, and what comes out.
fn listening_voice(
    opens: bool,
    released: tokio::sync::watch::Receiver<bool>,
) -> (
    UnboundedSender<Incoming>,
    MuteGate,
    impl FnMut() -> Vec<Outgoing>,
) {
    let (sender, incoming) = unbounded();
    let (outbox, gate) = (Arc::<SharedOutbox>::default(), MuteGate::default());
    outbox.on_session_event(SessionEvent::SignedIn(SessionId(1)));
    sender.unbounded_send(Incoming::Listening(true)).unwrap();
    let speech = speech_into(outbox.clone(), gate.clone());
    tokio::spawn(voice_loop(
        Arc::new(BusyMicrophone { opens, released }),
        EchoCancelling::Off,
        incoming,
        speech,
        None,
        Recovery::new(None),
    ));
    (sender, gate, move || outbox.take_all())
}

#[tokio::test]
async fn nothing_passes_a_closed_mute_gate_before_the_voice_hears_of_the_mute() {
    let wait = || tokio::time::sleep(Duration::from_millis(100));
    let (_released, at_once) = tokio::sync::watch::channel(true);
    let (sender, gate, mut queued) = listening_voice(true, at_once);
    wait().await;
    assert!(!queued().is_empty(), "the microphone is heard");

    // Only the gate: the messages that close the microphone still wait.
    let number = gate.close();
    queued();
    wait().await;
    assert_eq!(queued(), [], "muted");
    // Unmuted at once: that capture ran while muted.
    gate.open();
    wait().await;
    assert_eq!(queued(), []);

    sender.unbounded_send(Incoming::Muted(number)).unwrap();
    wait().await;
    assert_eq!(queued(), [Outgoing::Muted(number)], "let go");
    sender.unbounded_send(Incoming::Listening(true)).unwrap();
    wait().await;
    assert!(!queued().is_empty(), "heard again");
}

#[tokio::test]
async fn a_mute_gives_up_an_opening_and_waits_until_the_device_is_let_go() {
    let (released, later) = tokio::sync::watch::channel(false);
    let (sender, gate, mut queued) = listening_voice(false, later);
    tokio::time::sleep(Duration::from_millis(50)).await;
    let number = gate.close();
    sender.unbounded_send(Incoming::Listening(false)).unwrap();
    sender.unbounded_send(Incoming::Muted(number)).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(queued(), [], "the worker still has the device");
    released.send_replace(true);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(queued(), [Outgoing::Muted(number)]);
}

#[tokio::test]
async fn a_new_choice_reopens_an_open_microphone_but_not_while_listening_is_off() {
    let wait = Duration::from_millis(300);
    let messages = vec![Incoming::Listening(true), Incoming::Reopen];
    assert_eq!(opens_after(Behaviour::Stays, messages, wait).await, 2);
    let closed = vec![Incoming::Reopen];
    assert_eq!(opens_after(Behaviour::Stays, closed, wait).await, 0);
}

#[tokio::test]
async fn a_new_choice_tries_again_when_the_microphone_failed_to_open() {
    let messages = vec![Incoming::Listening(true), Incoming::Reopen];
    let opens = opens_after(Behaviour::FirstFails, messages, Duration::from_millis(200)).await;
    assert_eq!(opens, 2);
}

#[tokio::test]
async fn a_failed_open_is_tried_again_after_a_wait_while_listening_is_on() {
    let messages = vec![Incoming::Listening(true)];
    let opens = opens_after(Behaviour::FirstFails, messages, Duration::from_millis(500)).await;
    assert_eq!(opens, 2);
}

#[tokio::test]
async fn a_microphone_that_ended_opens_again_after_a_wait() {
    let messages = vec![Incoming::Listening(true)];
    let opens = opens_after(Behaviour::FirstEnds, messages, Duration::from_millis(500)).await;
    assert_eq!(opens, 2);
}

/// The microphone is lost, and a retry waits. Then listening goes off, for a
/// lock, a mute or the person: the retry must not open it.
#[tokio::test]
async fn a_lost_microphone_is_not_opened_again_once_listening_is_off() {
    let opens = Arc::new(AtomicUsize::new(0));
    let (sender, incoming) = unbounded();
    let voice = tokio::spawn(voice_loop(
        Arc::new(CountingMicrophone {
            opens: opens.clone(),
            behaviour: Behaviour::FirstEnds,
        }),
        EchoCancelling::Off,
        incoming,
        speech_into(Arc::default(), MuteGate::default()),
        None,
        Recovery::new(None),
    ));
    sender.unbounded_send(Incoming::Listening(true)).unwrap();
    // Lost at once; the first retry comes 250 ms later.
    tokio::time::sleep(Duration::from_millis(100)).await;
    sender.unbounded_send(Incoming::Listening(false)).unwrap();
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(opens.load(Ordering::SeqCst), 1);
    voice.abort();
}

#[tokio::test]
async fn a_flaky_microphone_is_not_opened_again_at_once_every_time() {
    let messages = vec![Incoming::Listening(true)];
    let opens = opens_after(Behaviour::AlwaysEnds, messages, Duration::from_millis(600)).await;
    // The first open, and one retry after the first wait; the next wait is longer.
    assert_eq!(opens, 2);
}
