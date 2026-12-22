//! The microphone opens again when the choice changes and when it ends.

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

use super::{EchoCancelling, Incoming, SharedOutbox, voice_loop};

/// A microphone that counts its opens. Each stream gives one frame, then
/// stays open without more; with `ends`, the first one ends instead.
struct CountingMicrophone {
    opens: Arc<AtomicUsize>,
    ends: bool,
}

#[async_trait::async_trait]
impl SoundIn for CountingMicrophone {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        let earlier = self.opens.fetch_add(1, Ordering::SeqCst);
        let frame = AudioFrame {
            samples: vec![0; FRAME_SAMPLES],
        };
        let first = futures::stream::iter([frame]);
        if self.ends && earlier == 0 {
            Ok(boxed(first))
        } else {
            Ok(boxed(first.chain(futures::stream::pending())))
        }
    }
}

/// Run the voice loop on `messages`, and return how often the microphone opened.
async fn opens_after(ends: bool, messages: Vec<Incoming>, wait: Duration) -> usize {
    let opens = Arc::new(AtomicUsize::new(0));
    let (sender, incoming) = unbounded();
    for message in messages {
        sender.unbounded_send(message).unwrap();
    }
    let voice = voice_loop(
        Arc::new(CountingMicrophone {
            opens: opens.clone(),
            ends,
        }),
        Arc::new(FakeSoundOut::new(Arc::new(FakeClock::new(Timestamp(0))))),
        EchoCancelling::Off,
        incoming,
        Arc::new(SharedOutbox::default()),
        None,
        None,
    );
    let _ = tokio::time::timeout(wait, voice).await;
    opens.load(Ordering::SeqCst)
}

#[tokio::test]
async fn a_new_choice_reopens_an_open_microphone_but_not_a_closed_one() {
    let wait = Duration::from_millis(300);
    let reopened = opens_after(
        false,
        vec![Incoming::Listening(true), Incoming::Reopen],
        wait,
    )
    .await;
    assert_eq!(reopened, 2);
    let closed = opens_after(false, vec![Incoming::Reopen], wait).await;
    assert_eq!(closed, 0);
}

#[tokio::test]
async fn a_microphone_that_ended_after_frames_opens_again_while_listening() {
    let opens = opens_after(
        true,
        vec![Incoming::Listening(true)],
        Duration::from_millis(300),
    )
    .await;
    assert_eq!(opens, 2);
}
