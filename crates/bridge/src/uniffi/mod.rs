//! The phone's voice service, seen from Kotlin through UniFFI.
//!
//! The device only streams sound: the server runs the wake word, the speech
//! to text and the voice loop. Kotlin hands microphone frames in, plays the
//! speech frames and shows the notifications that come out. This module sits
//! between that and the relay: the host calls [`attach`] once the relay
//! exists, and chains [`server_text`] and [`server_binary`] into the relay's
//! observers.
//!
//! The exported functions are sync and never block: they put work on a queue
//! that one task sends, in order, on the relay's connection.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use futures::future::BoxFuture;
use heem_echo::EchoCanceller;
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::notifications::{Arrival, NotificationDelivered};
use heem_protocol::voice::Played;

use crate::relay::RelayCore;

/// Bytes in one frame on the wire: 320 samples of 16-bit sound.
const FRAME_BYTES: usize = FRAME_SAMPLES * 2;

/// What this module sends on the connection.
enum Outgoing {
    /// A cleaned microphone frame.
    Sound(Vec<u8>),
    /// How far the speaker has played.
    Played(Played),
}

/// What Kotlin does with what the server sends.
#[uniffi::export(with_foreign)]
pub trait VoiceListener: Send + Sync {
    /// Play one 20 ms speech frame: 640 bytes, 16-bit little-endian, 16 kHz mono.
    fn play_speech_frame(&self, pcm: Vec<u8>);

    /// Show a notification. `arrival` is `silent`, `sound` or `spoken`.
    fn show_notification(
        &self,
        notification_id: String,
        title: String,
        body: String,
        arrival: String,
    );
}

/// Sends one item on the connection. False when it was not sent.
type Sink = Arc<dyn Fn(Outgoing) -> BoxFuture<'static, bool> + Send + Sync>;

/// A live link to the relay.
struct Attached {
    outgoing: UnboundedSender<Outgoing>,
    echo: EchoCanceller,
}

#[derive(Default)]
struct Hub {
    listener: Mutex<Option<Arc<dyn VoiceListener>>>,
    attached: Mutex<Option<Attached>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn samples_of(pcm: &[u8]) -> Option<AudioFrame> {
    if pcm.len() != FRAME_BYTES {
        return None;
    }
    let (pairs, _) = pcm.as_chunks::<2>();
    let samples = pairs.iter().map(|pair| i16::from_le_bytes(*pair)).collect();
    Some(AudioFrame { samples })
}

fn bytes_of(frame: &AudioFrame) -> Vec<u8> {
    frame
        .samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect()
}

impl Hub {
    fn listen(&self, listener: Arc<dyn VoiceListener>) {
        *lock(&self.listener) = Some(listener);
    }

    /// Start the task that sends the queued frames through `sink`, in order.
    fn attach(&self, sink: Sink, runtime: &tokio::runtime::Handle) {
        let Ok(echo) = EchoCanceller::new() else {
            tracing::warn!("the echo canceller did not start: no voice");
            return;
        };
        let (outgoing, mut queue) = unbounded::<Outgoing>();
        runtime.spawn(async move {
            while let Some(item) = queue.next().await {
                if !sink(item).await {
                    tracing::debug!("a voice frame was not sent");
                }
            }
        });
        *lock(&self.attached) = Some(Attached { outgoing, echo });
    }

    fn microphone_frame(&self, pcm: &[u8]) {
        let Some(heard) = samples_of(pcm) else { return };
        let mut attached = lock(&self.attached);
        let Some(attached) = attached.as_mut() else {
            return;
        };
        let cleaned = attached.echo.clean(&heard);
        let _ = attached
            .outgoing
            .unbounded_send(Outgoing::Sound(bytes_of(&cleaned)));
    }

    fn speech_frame_played(&self, pcm: &[u8]) {
        let Some(played) = samples_of(pcm) else {
            return;
        };
        if let Some(attached) = lock(&self.attached).as_mut() {
            attached.echo.push_played(&played);
        }
    }

    fn playback_report(&self, played: Played) {
        if let Some(attached) = lock(&self.attached).as_ref() {
            let _ = attached.outgoing.unbounded_send(Outgoing::Played(played));
        }
    }

    fn server_text(&self, text: &str) {
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>() else {
            return;
        };
        let Some(listener) = lock(&self.listener).clone() else {
            return;
        };
        let arrival = match delivered.arrival {
            Arrival::Silent => "silent",
            Arrival::Sound => "sound",
            Arrival::Spoken => "spoken",
        };
        let notification = delivered.notification;
        listener.show_notification(
            notification.notification_id.0,
            notification.title,
            notification.body,
            arrival.to_owned(),
        );
    }

    fn server_binary(&self, bytes: &[u8]) {
        if bytes.len() != FRAME_BYTES {
            return;
        }
        if let Some(listener) = lock(&self.listener).clone() {
            listener.play_speech_frame(bytes.to_vec());
        }
    }
}

fn hub() -> &'static Hub {
    static HUB: OnceLock<Hub> = OnceLock::new();
    HUB.get_or_init(Hub::default)
}

/// Link the voice service to the relay. Frames are sent on `runtime`, in
/// order. Calling it again replaces the earlier link.
pub fn attach(relay: Arc<RelayCore>, runtime: tokio::runtime::Handle) {
    let sink: Sink = Arc::new(move |item| {
        let relay = relay.clone();
        Box::pin(async move {
            match item {
                Outgoing::Sound(bytes) => relay.send_binary(bytes).await,
                Outgoing::Played(played) => relay.send_message(&played).await,
            }
        })
    });
    hub().attach(sink, &runtime);
}

/// Act on the text of a message from the server: a `notifications.delivered`
/// is shown through the listener. Other messages are ignored. Must not block.
pub fn server_text(text: &str) {
    hub().server_text(text);
}

/// Act on a binary message from the server: a 640-byte speech frame is
/// played through the listener. Other sizes are ignored. Must not block.
pub fn server_binary(bytes: Vec<u8>) {
    hub().server_binary(&bytes);
}

/// Register the listener that plays speech and shows notifications. It
/// replaces an earlier one.
#[uniffi::export]
pub fn voice_listen(listener: Arc<dyn VoiceListener>) {
    hub().listen(listener);
}

/// One 20 ms microphone frame (640 bytes). Echo is taken out, then it goes
/// to the server. A frame of another size is ignored.
#[uniffi::export]
pub fn voice_microphone_frame(pcm: Vec<u8>) {
    hub().microphone_frame(&pcm);
}

/// The speech frame the speaker has just played, so the echo can be removed.
#[uniffi::export]
pub fn voice_speech_frame_played(pcm: Vec<u8>) {
    hub().speech_frame_played(&pcm);
}

/// Tell the server how far the speaker has played.
#[uniffi::export]
pub fn voice_playback_report(samples_played: u64, output_delay_ms: u32, playback_stopped: bool) {
    hub().playback_report(Played {
        samples_played,
        output_delay_ms,
        playback_stopped,
    });
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use heem_protocol::MessageId;
    use heem_protocol::ids::{PersonId, Timestamp};
    use heem_protocol::notifications::{
        Notification, NotificationId, NotificationKind, NotificationOwner, Section,
    };

    use super::*;

    struct FakeListener {
        shown: mpsc::Sender<(String, String, String, String)>,
        played: mpsc::Sender<Vec<u8>>,
    }

    impl VoiceListener for FakeListener {
        fn play_speech_frame(&self, pcm: Vec<u8>) {
            self.played.send(pcm).unwrap();
        }

        fn show_notification(&self, id: String, title: String, body: String, arrival: String) {
            self.shown.send((id, title, body, arrival)).unwrap();
        }
    }

    #[test]
    fn a_microphone_frame_reaches_the_sender_and_a_notification_the_listener() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (sent_tx, sent_rx) = mpsc::channel::<Outgoing>();
        let sent_tx = Mutex::new(sent_tx);
        let sink: Sink = Arc::new(move |item| {
            sent_tx.lock().unwrap().send(item).unwrap();
            Box::pin(async { true })
        });
        let hub = Hub::default();
        hub.attach(sink, runtime.handle());

        hub.microphone_frame(&[0_u8; FRAME_BYTES]);
        hub.microphone_frame(&[0_u8; 10]);
        let Outgoing::Sound(bytes) = sent_rx.recv_timeout(Duration::from_secs(5)).unwrap() else {
            panic!("not sound");
        };
        assert_eq!(bytes.len(), FRAME_BYTES);
        assert!(sent_rx.recv_timeout(Duration::from_millis(100)).is_err());

        hub.playback_report(Played {
            samples_played: 320,
            output_delay_ms: 40,
            playback_stopped: false,
        });
        let Outgoing::Played(played) = sent_rx.recv_timeout(Duration::from_secs(5)).unwrap() else {
            panic!("not a playback report");
        };
        assert_eq!(played.samples_played, 320);

        let (shown_tx, shown_rx) = mpsc::channel();
        let (played_tx, played_rx) = mpsc::channel();
        hub.listen(Arc::new(FakeListener {
            shown: shown_tx,
            played: played_tx,
        }));
        let delivered = NotificationDelivered {
            notification: Notification {
                notification_id: NotificationId("n1".into()),
                owner: NotificationOwner::Person {
                    person: PersonId("p1".into()),
                },
                kind: NotificationKind::Notification,
                source_name: "assistant".into(),
                title: "Title".into(),
                body: "Body".into(),
                arrived_at: Timestamp(1),
                section: Section::NeedsAttention,
                needs_answer: false,
                seen_by: vec![],
                snoozed_until: None,
                answer_text: None,
                forwarded_from: None,
                waiting_for_source: false,
            },
            arrival: Arrival::Sound,
            owner_only: false,
        };
        let text = Envelope::new(MessageId(1), &delivered)
            .unwrap()
            .to_json()
            .unwrap();
        hub.server_text(&text);
        assert_eq!(
            shown_rx.try_recv().unwrap(),
            ("n1".into(), "Title".into(), "Body".into(), "sound".into())
        );

        hub.server_binary(&[1_u8; FRAME_BYTES]);
        hub.server_binary(&[1_u8; 3]);
        assert_eq!(played_rx.try_recv().unwrap().len(), FRAME_BYTES);
        assert!(played_rx.try_recv().is_err());
    }
}
