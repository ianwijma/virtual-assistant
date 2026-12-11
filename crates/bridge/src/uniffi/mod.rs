//! The phone's voice service, seen from Kotlin through UniFFI.
//!
//! The device only streams sound: the server runs the wake word, the speech
//! to text and the voice loop. Kotlin hands microphone frames in, plays the
//! speech frames and shows the notifications that come out. This module sits
//! between that and the relay: the host calls [`attach`] once the relay
//! exists, and chains [`server_text`], [`server_binary`] and
//! [`session_ended`] into the relay's observers.
//!
//! The exported functions are sync and never block: they put work on a queue
//! that one task sends on the relay's connection. Microphone audio is live
//! sound: the queue is short, a frame that waited too long is dropped, and
//! nothing queued on one connection is sent on the next.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use heem_echo::EchoCanceller;
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::notifications::{Arrival, NotificationDelivered};
use heem_protocol::voice::{DeviceState, Played, VoiceState};
use tokio::sync::Notify;

use crate::relay::RelayCore;

/// Bytes in one frame on the wire: 320 samples of 16-bit sound.
const FRAME_BYTES: usize = FRAME_SAMPLES * 2;

/// Microphone frames that may wait to be sent: 200 ms. The oldest is dropped
/// beyond this.
const MAX_QUEUED_FRAMES: usize = 10;

/// A microphone frame that waited longer than this is dropped at send.
const MAX_FRAME_AGE: Duration = Duration::from_millis(200);

/// Playback reports that may wait to be sent.
const MAX_QUEUED_REPORTS: usize = 16;

/// A playback report that waited longer than this is dropped at send.
const MAX_REPORT_AGE: Duration = Duration::from_secs(2);

/// Notifications held while no listener is registered.
const MAX_HELD_NOTIFICATIONS: usize = 32;

/// Samples of speech written to the track and not yet played, at most: ten
/// seconds. Only a guard against a track that never plays.
const MAX_WRITTEN_SAMPLES: usize = 10 * 16_000;

/// What this module sends on the connection.
enum Outgoing {
    /// A cleaned microphone frame.
    Sound(Vec<u8>),
    /// How far the speaker has played.
    Played(Played),
}

/// What Kotlin does with what the server sends.
///
/// All methods are called on the connection's read task, in the order the
/// server sent them: a speech frame and the state change before or after it
/// arrive in that order. They must return quickly.
#[uniffi::export(with_foreign)]
pub trait VoiceListener: Send + Sync {
    /// Play one 20 ms speech frame: 640 bytes, 16-bit little-endian, 16 kHz mono.
    fn play_speech_frame(&self, pcm: Vec<u8>);

    /// The device state the server sent with `voice.state`, as its name:
    /// `idle`, `listening`, `thinking`, `speaking`, `follow_up`, `refusing`
    /// or `ringing`.
    ///
    /// `speaking` says the server's speech is coming. Any other state says
    /// the speech stops now: drop what is queued and stop the track, and
    /// report the real position once. After `listening` the same answer may
    /// go on (a pause to listen, the position is kept); after any other
    /// state the answer is over and the next speech starts a new answer.
    fn speech_state_changed(&self, state: String);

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

/// A notification to show: id, title, body and arrival.
type HeldNotification = (String, String, String, String);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// What waits to be sent. Playback reports go first, so a stop report never
/// sits behind microphone audio.
#[derive(Default)]
struct Queues {
    reports: VecDeque<(Instant, Played)>,
    sound: VecDeque<(Instant, Vec<u8>)>,
    closed: bool,
}

/// The queues and the wake-up of the task that sends them.
#[derive(Default)]
struct Outbox {
    queues: Mutex<Queues>,
    wake: Notify,
}

impl Outbox {
    fn push_sound(&self, bytes: Vec<u8>) {
        {
            let mut queues = lock(&self.queues);
            queues.sound.push_back((Instant::now(), bytes));
            while queues.sound.len() > MAX_QUEUED_FRAMES {
                queues.sound.pop_front();
            }
        }
        self.wake.notify_one();
    }

    fn push_report(&self, played: Played) {
        {
            let mut queues = lock(&self.queues);
            queues.reports.push_back((Instant::now(), played));
            // A periodic report is replaced by a newer one; a stop report stays.
            while queues.reports.len() > MAX_QUEUED_REPORTS {
                match queues
                    .reports
                    .iter()
                    .position(|(_, report)| !report.playback_stopped)
                {
                    Some(index) => queues.reports.remove(index),
                    None => queues.reports.pop_front(),
                };
            }
        }
        self.wake.notify_one();
    }

    /// A connection ended: nothing queued before now is sent.
    fn discard_queued(&self) {
        let mut queues = lock(&self.queues);
        queues.sound.clear();
        queues.reports.clear();
    }

    fn close(&self) {
        lock(&self.queues).closed = true;
        self.wake.notify_one();
    }

    /// The next item to send, reports first; items that waited too long are
    /// dropped. `Err` when the outbox is closed.
    fn take_next(&self) -> Result<Option<Outgoing>, ()> {
        let mut queues = lock(&self.queues);
        if queues.closed {
            return Err(());
        }
        while let Some((queued_at, played)) = queues.reports.pop_front() {
            if queued_at.elapsed() <= MAX_REPORT_AGE {
                return Ok(Some(Outgoing::Played(played)));
            }
        }
        while let Some((queued_at, bytes)) = queues.sound.pop_front() {
            if queued_at.elapsed() <= MAX_FRAME_AGE {
                return Ok(Some(Outgoing::Sound(bytes)));
            }
        }
        Ok(None)
    }
}

/// The speech the track has accepted and not yet played, so the echo
/// canceller is told what the speaker plays, when it plays it.
#[derive(Default)]
struct SpeechTrack {
    /// Samples the track accepted, in order, not yet played.
    written: VecDeque<i16>,
    /// The playback head last seen: samples played since the track started.
    head: u64,
    /// Played samples that do not yet fill a frame.
    partial: Vec<i16>,
}

impl SpeechTrack {
    fn written(&mut self, pcm: &[u8]) {
        let (pairs, _) = pcm.as_chunks::<2>();
        self.written
            .extend(pairs.iter().map(|pair| i16::from_le_bytes(*pair)));
        while self.written.len() > MAX_WRITTEN_SAMPLES {
            self.written.pop_front();
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    /// The played frames for one microphone frame, given the track's playback
    /// head: exactly the samples the head advanced since the last call, in
    /// whole frames. A call where the head did not advance gives none, and
    /// the canceller takes a silent frame in its place.
    fn played_frames(&mut self, head: u64) -> Vec<AudioFrame> {
        // A head below the last one: the track started again without a reset.
        let advance = head.saturating_sub(self.head);
        self.head = head;
        let popped = usize::try_from(advance)
            .unwrap_or(usize::MAX)
            .min(self.written.len());
        self.partial.extend(self.written.drain(..popped));
        if self.written.is_empty() && advance == 0 && !self.partial.is_empty() {
            // The speech ended mid-frame: finish the frame with silence.
            self.partial.resize(FRAME_SAMPLES, 0);
        }
        let mut frames = Vec::new();
        while self.partial.len() >= FRAME_SAMPLES {
            let samples = self.partial.drain(..FRAME_SAMPLES).collect();
            frames.push(AudioFrame { samples });
        }
        frames
    }
}

/// A live link to the relay.
struct Attached {
    outbox: Arc<Outbox>,
    echo: EchoCanceller,
    track: SpeechTrack,
}

/// The listener and the notifications that came while there was none.
#[derive(Default)]
struct Listening {
    listener: Option<Arc<dyn VoiceListener>>,
    held: VecDeque<HeldNotification>,
}

#[derive(Default)]
struct Hub {
    listening: Mutex<Listening>,
    attached: Mutex<Option<Attached>>,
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
    /// Register the listener and give it the notifications held so far. The
    /// listener is called with no lock held.
    fn listen(&self, listener: Arc<dyn VoiceListener>) {
        let held = {
            let mut listening = lock(&self.listening);
            listening.listener = Some(listener.clone());
            std::mem::take(&mut listening.held)
        };
        for (id, title, body, arrival) in held {
            listener.show_notification(id, title, body, arrival);
        }
    }

    fn unlisten(&self) {
        lock(&self.listening).listener = None;
    }

    /// The listener, cloned out so Kotlin is never called under the lock.
    fn listener(&self) -> Option<Arc<dyn VoiceListener>> {
        lock(&self.listening).listener.clone()
    }

    /// Start the task that sends the queued items through `sink`.
    fn attach(&self, sink: Sink, runtime: &tokio::runtime::Handle) {
        let Ok(echo) = EchoCanceller::new() else {
            tracing::warn!("the echo canceller did not start: no voice");
            return;
        };
        let outbox = Arc::new(Outbox::default());
        let sending = outbox.clone();
        runtime.spawn(async move {
            loop {
                match sending.take_next() {
                    Err(()) => break,
                    Ok(Some(item)) => {
                        if !sink(item).await {
                            tracing::debug!("a voice item was not sent");
                        }
                    }
                    Ok(None) => sending.wake.notified().await,
                }
            }
        });
        let earlier = lock(&self.attached).replace(Attached {
            outbox,
            echo,
            track: SpeechTrack::default(),
        });
        if let Some(earlier) = earlier {
            earlier.outbox.close();
        }
    }

    fn session_ended(&self) {
        if let Some(attached) = lock(&self.attached).as_ref() {
            attached.outbox.discard_queued();
        }
    }

    fn microphone_frame(&self, pcm: &[u8], playback_head_samples: u64) {
        let Some(heard) = samples_of(pcm) else { return };
        let mut attached = lock(&self.attached);
        let Some(attached) = attached.as_mut() else {
            return;
        };
        for played in attached.track.played_frames(playback_head_samples) {
            attached.echo.push_played(&played);
        }
        let cleaned = attached.echo.clean(&heard);
        attached.outbox.push_sound(bytes_of(&cleaned));
    }

    fn speech_written(&self, pcm: &[u8]) {
        if let Some(attached) = lock(&self.attached).as_mut() {
            attached.track.written(pcm);
        }
    }

    fn speech_reset(&self) {
        if let Some(attached) = lock(&self.attached).as_mut() {
            attached.track.reset();
        }
    }

    fn playback_report(&self, played: Played) {
        if let Some(attached) = lock(&self.attached).as_ref() {
            attached.outbox.push_report(played);
        }
    }

    fn server_text(&self, text: &str) {
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>() {
            let arrival = match delivered.arrival {
                Arrival::Silent => "silent",
                Arrival::Sound => "sound",
                Arrival::Spoken => "spoken",
            };
            let notification = delivered.notification;
            let shown = (
                notification.notification_id.0,
                notification.title,
                notification.body,
                arrival.to_owned(),
            );
            let listener = {
                let mut listening = lock(&self.listening);
                match &listening.listener {
                    Some(listener) => Some(listener.clone()),
                    None => {
                        // Held until the listener registers, so the server's
                        // delivery is not lost.
                        if listening.held.len() >= MAX_HELD_NOTIFICATIONS {
                            listening.held.pop_front();
                        }
                        listening.held.push_back(shown.clone());
                        None
                    }
                }
            };
            if let Some(listener) = listener {
                let (id, title, body, arrival) = shown;
                listener.show_notification(id, title, body, arrival);
            }
        } else if let Some(Ok(state)) = envelope.decode::<VoiceState>() {
            let name = match state.state {
                DeviceState::Idle => "idle",
                DeviceState::Listening => "listening",
                DeviceState::Thinking => "thinking",
                DeviceState::Speaking => "speaking",
                DeviceState::FollowUp => "follow_up",
                DeviceState::Refusing => "refusing",
                DeviceState::Ringing => "ringing",
            };
            if let Some(listener) = self.listener() {
                listener.speech_state_changed(name.to_owned());
            }
        }
    }

    fn server_binary(&self, bytes: &[u8]) {
        if bytes.len() != FRAME_BYTES {
            return;
        }
        if let Some(listener) = self.listener() {
            listener.play_speech_frame(bytes.to_vec());
        }
    }
}

fn hub() -> &'static Hub {
    static HUB: OnceLock<Hub> = OnceLock::new();
    HUB.get_or_init(Hub::default)
}

/// Link the voice service to the relay. Items are sent on `runtime`. Calling
/// it again replaces the earlier link.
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
/// is shown through the listener (held until there is one), and a
/// `voice.state` goes to it as a speech state change. Other messages are
/// ignored. Must not block.
pub fn server_text(text: &str) {
    hub().server_text(text);
}

/// Act on a binary message from the server: a 640-byte speech frame is
/// played through the listener. Other sizes are ignored. Must not block.
pub fn server_binary(bytes: Vec<u8>) {
    hub().server_binary(&bytes);
}

/// A connection of the relay ended: everything queued for it is dropped, so
/// the next connection never gets old audio. Chain it into the relay's
/// session observer. Must not block.
pub fn session_ended() {
    hub().session_ended();
}

/// Register the listener that plays speech and shows notifications. It
/// replaces an earlier one, and gets the notifications that arrived while
/// there was none.
#[uniffi::export]
pub fn voice_listen(listener: Arc<dyn VoiceListener>) {
    hub().listen(listener);
}

/// Remove the listener, when the service stops. Callbacks after this are
/// dropped; notifications that arrive are held until the next listener.
#[uniffi::export]
pub fn voice_unlisten() {
    hub().unlisten();
}

/// One 20 ms microphone frame (640 bytes) and the speech track's playback
/// head: the samples it has played since it started (0 when it has not).
/// Echo is taken out, then the frame goes to the server. A frame of another
/// size is ignored.
#[uniffi::export]
pub fn voice_microphone_frame(pcm: Vec<u8>, playback_head_samples: u64) {
    hub().microphone_frame(&pcm, playback_head_samples);
}

/// The bytes of speech (16-bit little-endian, any length) the speech track
/// accepted from a write. Call it with the count the write returned.
#[uniffi::export]
pub fn voice_speech_written(pcm: Vec<u8>) {
    hub().speech_written(&pcm);
}

/// The speech track was flushed or restarted: its playback head starts from
/// zero and nothing written is left to play.
#[uniffi::export]
pub fn voice_speech_reset() {
    hub().speech_reset();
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

    use heem_protocol::MessageId;
    use heem_protocol::ids::{PersonId, Timestamp};
    use heem_protocol::notifications::{
        Notification, NotificationId, NotificationKind, NotificationOwner, Section,
    };

    use super::*;

    struct FakeListener {
        shown: mpsc::Sender<HeldNotification>,
        played: mpsc::Sender<Vec<u8>>,
        states: mpsc::Sender<String>,
    }

    impl VoiceListener for FakeListener {
        fn play_speech_frame(&self, pcm: Vec<u8>) {
            self.played.send(pcm).unwrap();
        }

        fn speech_state_changed(&self, state: String) {
            self.states.send(state).unwrap();
        }

        fn show_notification(&self, id: String, title: String, body: String, arrival: String) {
            self.shown.send((id, title, body, arrival)).unwrap();
        }
    }

    fn fake_listener() -> (
        Arc<FakeListener>,
        mpsc::Receiver<HeldNotification>,
        mpsc::Receiver<Vec<u8>>,
        mpsc::Receiver<String>,
    ) {
        let (shown, shown_rx) = mpsc::channel();
        let (played, played_rx) = mpsc::channel();
        let (states, states_rx) = mpsc::channel();
        (
            Arc::new(FakeListener {
                shown,
                played,
                states,
            }),
            shown_rx,
            played_rx,
            states_rx,
        )
    }

    fn delivered_text(id: &str) -> String {
        let delivered = NotificationDelivered {
            notification: Notification {
                notification_id: NotificationId(id.into()),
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
        Envelope::new(MessageId(1), &delivered)
            .unwrap()
            .to_json()
            .unwrap()
    }

    #[test]
    fn a_notification_before_the_listener_is_held_and_unlisten_stops_callbacks() {
        let hub = Hub::default();
        hub.server_text(&delivered_text("n1"));
        let (listener, shown, played, states) = fake_listener();
        hub.listen(listener.clone());
        assert_eq!(
            shown.try_recv().unwrap(),
            ("n1".into(), "Title".into(), "Body".into(), "sound".into())
        );
        assert!(shown.try_recv().is_err());

        let state = Envelope::new(
            MessageId(2),
            &VoiceState {
                state: DeviceState::Speaking,
                muted: false,
                winding_down: false,
                notification_arrived: false,
            },
        )
        .unwrap()
        .to_json()
        .unwrap();
        hub.server_text(&state);
        hub.server_binary(&[1_u8; FRAME_BYTES]);
        hub.server_binary(&[1_u8; 3]);
        assert_eq!(states.try_recv().unwrap(), "speaking");
        assert_eq!(played.try_recv().unwrap().len(), FRAME_BYTES);
        assert!(played.try_recv().is_err());

        hub.unlisten();
        hub.server_binary(&[1_u8; FRAME_BYTES]);
        hub.server_text(&state);
        assert!(played.try_recv().is_err());
        assert!(states.try_recv().is_err());
        hub.server_text(&delivered_text("n2"));
        assert!(shown.try_recv().is_err());
    }

    #[test]
    fn held_notifications_are_bounded() {
        let hub = Hub::default();
        for number in 0..(MAX_HELD_NOTIFICATIONS + 5) {
            hub.server_text(&delivered_text(&format!("n{number}")));
        }
        let (listener, shown, _, _) = fake_listener();
        hub.listen(listener);
        let ids: Vec<String> = shown.try_iter().map(|(id, ..)| id).collect();
        assert_eq!(ids.len(), MAX_HELD_NOTIFICATIONS);
        assert_eq!(ids[0], "n5");
    }

    #[test]
    fn the_microphone_queue_is_bounded_and_reports_go_first() {
        let outbox = Outbox::default();
        for number in 0..(MAX_QUEUED_FRAMES + 3) {
            outbox.push_sound(vec![number as u8]);
        }
        outbox.push_report(Played {
            samples_played: 5,
            output_delay_ms: 0,
            playback_stopped: true,
        });
        assert!(matches!(
            outbox.take_next(),
            Ok(Some(Outgoing::Played(played))) if played.samples_played == 5
        ));
        let Ok(Some(Outgoing::Sound(first))) = outbox.take_next() else {
            panic!("no sound");
        };
        assert_eq!(first, vec![3]);
        outbox.discard_queued();
        assert!(matches!(outbox.take_next(), Ok(None)));
        outbox.close();
        assert!(outbox.take_next().is_err());
    }

    #[test]
    fn played_frames_follow_the_playback_head_not_the_writes() {
        let mut track = SpeechTrack::default();
        let samples: Vec<i16> = (0..(FRAME_SAMPLES * 2) as i16).collect();
        let pcm: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        // A burst of two frames is accepted at once.
        track.written(&pcm);
        assert!(track.played_frames(0).is_empty());
        // Half a frame played: nothing whole yet.
        assert!(track.played_frames(160).is_empty());
        // The head reaches one frame: the first frame, exactly.
        let frames = track.played_frames(320);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].samples, samples[..FRAME_SAMPLES]);
        // The head stalls: nothing, the canceller feeds silence.
        assert!(track.played_frames(320).is_empty());
        // Played to the end.
        let frames = track.played_frames(640);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].samples, samples[FRAME_SAMPLES..]);
        // A reset starts again from zero.
        track.reset();
        track.written(&pcm[..FRAME_BYTES]);
        assert_eq!(track.played_frames(320).len(), 1);
    }

    #[test]
    fn a_microphone_frame_reaches_the_sender_with_reports_first() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (sent_tx, sent_rx) = mpsc::channel::<Outgoing>();
        let sent_tx = Mutex::new(sent_tx);
        let sink: Sink = Arc::new(move |item| {
            sent_tx.lock().unwrap().send(item).unwrap();
            Box::pin(async { true })
        });
        let hub = Hub::default();
        hub.attach(sink, runtime.handle());

        hub.microphone_frame(&[0_u8; FRAME_BYTES], 0);
        hub.microphone_frame(&[0_u8; 10], 0);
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
    }
}
