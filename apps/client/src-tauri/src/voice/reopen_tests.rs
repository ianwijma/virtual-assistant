//! The microphone opens again when the choice changes and when it is lost.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use heem_core::fakes::{FakeClock, FakeSoundOut};
use heem_core::ports::sound::SoundIn;
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::ids::Timestamp;

use super::far_end::FarEnd;
use super::playback::PlaybackMachine;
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
        Speech {
            machine: PlaybackMachine::new(),
            far_end: FarEnd::default(),
            loudness: Default::default(),
            sound_out: Arc::new(FakeSoundOut::new(Arc::new(FakeClock::new(Timestamp(0))))),
            outbox: Arc::new(SharedOutbox::default()),
            heard_watcher: None,
            own: None,
        },
        None,
    );
    let _ = tokio::time::timeout(wait, voice).await;
    opens.load(Ordering::SeqCst)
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

#[tokio::test]
async fn a_flaky_microphone_is_not_opened_again_at_once_every_time() {
    let messages = vec![Incoming::Listening(true)];
    let opens = opens_after(Behaviour::AlwaysEnds, messages, Duration::from_millis(600)).await;
    // The first open, and one retry after the first wait; the next wait is longer.
    assert_eq!(opens, 2);
}
