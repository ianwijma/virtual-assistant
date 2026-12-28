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

use futures::future::{BoxFuture, Either, select};
use futures_timer::Delay;
use heem_echo::EchoCanceller;
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SPEECH_FRAME_SAMPLES, SPEECH_SAMPLE_RATE};
use heem_protocol::notifications::{
    Arrival, DeliveryId, NotificationChanged, NotificationDelivered, NotificationRemoved,
    NotificationsConfirmed, NotificationsReceived, Section,
};
use heem_protocol::voice::{DeviceState, Played, SpeechLoudness, VoiceState};
use tokio::sync::Notify;

use crate::enrolment_run::{
    EnrolmentCommand, EnrolmentEvents, EnrolmentRun, FailedReason, MicrophoneWanted,
};
use crate::relay::{RelayCore, SessionSender};
use crate::spoken_loudness::SpokenLoudness;

/// Bytes in one microphone frame on the wire.
const FRAME_BYTES: usize = FRAME_SAMPLES * 2;

/// Bytes in one frame of speech on the wire.
const SPEECH_FRAME_BYTES: usize = SPEECH_FRAME_SAMPLES * 2;

/// Microphone frames that may wait to be sent: 200 ms. The oldest is dropped
/// beyond this.
const MAX_QUEUED_FRAMES: usize = 10;

/// A microphone frame that waited longer than this is dropped at send.
const MAX_FRAME_AGE: Duration = Duration::from_millis(200);

/// Playback reports that may wait to be sent.
const MAX_QUEUED_REPORTS: usize = 16;

/// A playback report that waited longer than this is dropped at send.
const MAX_REPORT_AGE: Duration = Duration::from_secs(2);

/// A write that takes longer than this is abandoned.
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

/// Notifications held while no listener is registered.
const MAX_HELD_NOTIFICATIONS: usize = 32;

/// Samples of speech written to the track and not yet played, at most: ten
/// seconds. Only a guard against a track that never plays.
const MAX_WRITTEN_SAMPLES: usize = 10 * SPEECH_SAMPLE_RATE as usize;

/// Played frames waiting to be fed to the echo canceller: one second, at most.
const MAX_READY_FRAMES: usize = 50;

/// What this module sends on the connection.
enum Outgoing {
    /// A cleaned microphone frame.
    Sound(Vec<u8>),
    /// How far the speaker has played.
    Played(Played),
    /// Notifications shown: the server counts their delivery as done.
    Received(NotificationsReceived),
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

    /// The connection's session ended: drop what is queued and stop the
    /// track, without reporting (the server's session is gone). Start a new
    /// track generation (`voice_speech_reset`).
    fn voice_session_ended(&self);

    /// The server no longer knows this phone's sign-in, such as after an
    /// admin removed it. Without the screens, stop the voice service: there
    /// is nothing left to listen for. Must return quickly.
    fn sign_in_refused(&self);

    /// A connection to the server became ready (`true`) or ended (`false`).
    /// Also told once, with the current state, when the listener is
    /// registered. Must return quickly.
    fn connection_changed(&self, connected: bool);

    /// Whether the enrolment recorder needs the microphone, as of capture
    /// generation `generation`: `wanted` when a run starts (the generation is
    /// then the run's number), not when it ends (paused, cancelled, finished,
    /// failed or its page gone). The generations only grow, but these calls
    /// may arrive out of order: keep the one with the highest generation and
    /// ignore older ones. Apply it on the main thread: while wanted, the voice
    /// service runs (start it if it does not, and stop it again at the end if
    /// it was started only for the run). When the microphone cannot be used,
    /// tell it with [`voice_enrolment_failed`] and the run's generation. Must
    /// return quickly.
    fn enrolment_microphone_wanted(&self, generation: u64, wanted: bool);

    /// Show a notification. `arrival` is `silent`, `sound` or `spoken`.
    ///
    /// The server sends a delivery again, with the same `delivery_id`, until
    /// the device confirms it: alert once per `delivery_id`, also after a
    /// restart. Once the system notification is posted (or was posted for
    /// this `delivery_id` before), call [`voice_notification_shown`].
    ///
    /// With `ring` it is the ring of an alarm or a timer that this phone does
    /// not hold as its own: it rings until it is stopped, snoozed or removed.
    fn show_notification(
        &self,
        notification_id: String,
        delivery_id: String,
        title: String,
        body: String,
        arrival: String,
        ring: Option<RingOccurrence>,
    );

    /// A notification changed. Update its system notification, if it is
    /// still posted, without alerting; one not posted is not posted now.
    /// Then call [`voice_notification_shown`] with `delivery_id`. The server
    /// sends a change again, with the latest state, until it is confirmed.
    fn change_notification(
        &self,
        notification_id: String,
        delivery_id: String,
        title: String,
        body: String,
    );

    /// A notification was deleted. Take its system notification down, if
    /// there is one, then call [`voice_notification_shown`] with
    /// `delivery_id`. The server sends it again until it is confirmed.
    ///
    /// `ring_snoozed`: it is the ring of an alarm that was snoozed, here or on
    /// another device. It is delivered again when the snooze ends.
    fn remove_notification(&self, notification_id: String, delivery_id: String, ring_snoozed: bool);

    /// The server saved the receipts of these deliveries, changes and
    /// removals, and never sends them again: forget them as shown. Keep a
    /// shown delivery until then, however long, so one sent again never
    /// alerts twice.
    fn deliveries_confirmed(&self, delivery_ids: Vec<String>);
}

/// The occurrence of an alarm or a timer that a notification rings for.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RingOccurrence {
    pub timer_id: String,
    /// When it was due, in milliseconds since 1970.
    pub due_at: i64,
}

/// Sends one item through the handle of the session it was queued in. False
/// when it was not sent.
type Sink = Arc<dyn Fn(SessionSender, Outgoing) -> BoxFuture<'static, bool> + Send + Sync>;

/// A delivery, change or removal of a notification for the listener, or the
/// receipts the server saved.
#[derive(Clone, Debug, PartialEq)]
enum NotificationCall {
    Confirmed {
        delivery_ids: Vec<String>,
    },
    Show {
        notification_id: String,
        delivery_id: String,
        title: String,
        body: String,
        arrival: String,
        ring: Option<RingOccurrence>,
    },
    Change {
        notification_id: String,
        delivery_id: String,
        title: String,
        body: String,
    },
    Remove {
        notification_id: String,
        delivery_id: String,
        ring_snoozed: bool,
    },
}

impl NotificationCall {
    fn notification_id(&self) -> &str {
        match self {
            NotificationCall::Confirmed { .. } => "",
            NotificationCall::Show {
                notification_id, ..
            }
            | NotificationCall::Change {
                notification_id, ..
            }
            | NotificationCall::Remove {
                notification_id, ..
            } => notification_id,
        }
    }

    /// Whether this call makes an older held one of the same notification
    /// needless. As on the server: a delivery replaces a delivery and a
    /// change, a change replaces a change, a removal replaces everything.
    /// Saved receipts are about no one notification: they never replace and
    /// are never replaced.
    fn replaces(&self, older: &NotificationCall) -> bool {
        older.notification_id() == self.notification_id()
            && !matches!(older, NotificationCall::Confirmed { .. })
            && match self {
                NotificationCall::Confirmed { .. } => false,
                NotificationCall::Show { .. } => !matches!(older, NotificationCall::Remove { .. }),
                NotificationCall::Change { .. } => matches!(older, NotificationCall::Change { .. }),
                NotificationCall::Remove { .. } => true,
            }
    }

    fn call(self, listener: &dyn VoiceListener) {
        match self {
            NotificationCall::Confirmed { delivery_ids } => {
                listener.deliveries_confirmed(delivery_ids);
            }
            NotificationCall::Show {
                notification_id,
                delivery_id,
                title,
                body,
                arrival,
                ring,
            } => {
                listener.show_notification(
                    notification_id,
                    delivery_id,
                    title,
                    body,
                    arrival,
                    ring,
                );
            }
            NotificationCall::Change {
                notification_id,
                delivery_id,
                title,
                body,
            } => listener.change_notification(notification_id, delivery_id, title, body),
            NotificationCall::Remove {
                notification_id,
                delivery_id,
                ring_snoozed,
            } => listener.remove_notification(notification_id, delivery_id, ring_snoozed),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// What waits to be sent. Playback reports go first, so a stop report never
/// sits behind microphone audio. The queues hold only the live session's
/// items: a session start or end empties them, and nothing is queued between
/// sessions.
#[derive(Default)]
struct Queues {
    reports: VecDeque<(Instant, Played)>,
    /// Notifications shown and not yet confirmed to the server. They never
    /// expire while their session lives; after it, the server sends them again.
    receipts: VecDeque<DeliveryId>,
    sound: VecDeque<(Instant, Vec<u8>)>,
    /// The handle of the live session. None between sessions.
    session: Option<SessionSender>,
    closed: bool,
}

/// The queues and the wake-ups of the task that sends them.
#[derive(Default)]
struct Outbox {
    queues: Mutex<Queues>,
    wake: Notify,
    /// Told when the live session changes, for a write that waits on it.
    session_changed: Notify,
}

impl Outbox {
    fn push_sound(&self, bytes: Vec<u8>) {
        {
            let mut queues = lock(&self.queues);
            if queues.session.is_none() {
                return;
            }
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
            if queues.session.is_none() {
                return;
            }
            queues.reports.push_back((Instant::now(), played));
            // A progress report is replaced by a newer one; a stop report is
            // never dropped while its session lives.
            while queues.reports.len() > MAX_QUEUED_REPORTS {
                match queues
                    .reports
                    .iter()
                    .position(|(_, report)| !report.playback_stopped)
                {
                    Some(index) => queues.reports.remove(index),
                    None => break,
                };
            }
        }
        self.wake.notify_one();
    }

    fn push_receipt(&self, delivery_id: DeliveryId) {
        {
            let mut queues = lock(&self.queues);
            if queues.session.is_none() {
                return;
            }
            queues.receipts.push_back(delivery_id);
        }
        self.wake.notify_one();
    }

    /// A session started: items are queued for it and sent through `sender`.
    fn start_session(&self, sender: SessionSender) {
        self.replace_session(Some(sender));
    }

    /// A session ended: what was queued is dropped, and a write of that
    /// session that is still waiting is abandoned (`session_over`). Nothing
    /// is queued until the next session starts.
    fn end_session(&self) {
        self.replace_session(None);
    }

    fn replace_session(&self, session: Option<SessionSender>) {
        {
            let mut queues = lock(&self.queues);
            queues.session = session;
            queues.sound.clear();
            queues.reports.clear();
            queues.receipts.clear();
        }
        self.session_changed.notify_waiters();
    }

    /// Whether `sender`'s session is the live one.
    fn is_live(&self, sender: &SessionSender) -> bool {
        lock(&self.queues).session.as_ref() == Some(sender)
    }

    /// Waits until `sender`'s session is no longer the live one.
    async fn session_over(&self, sender: &SessionSender) {
        loop {
            let mut changed = std::pin::pin!(self.session_changed.notified());
            changed.as_mut().enable();
            if lock(&self.queues).session.as_ref() != Some(sender) {
                return;
            }
            changed.await;
        }
    }

    fn close(&self) {
        lock(&self.queues).closed = true;
        self.wake.notify_one();
    }

    /// The next item to send with the handle of its session, reports first.
    /// Microphone frames and progress reports that waited too long are
    /// dropped; a stop report never expires. `Err` when the outbox is closed.
    fn take_next(&self) -> Result<Option<(SessionSender, Outgoing)>, ()> {
        let mut queues = lock(&self.queues);
        if queues.closed {
            return Err(());
        }
        let Some(session) = queues.session.clone() else {
            return Ok(None);
        };
        while let Some((queued_at, played)) = queues.reports.pop_front() {
            if played.playback_stopped || queued_at.elapsed() <= MAX_REPORT_AGE {
                return Ok(Some((session, Outgoing::Played(played))));
            }
        }
        if !queues.receipts.is_empty() {
            let delivery_ids = queues.receipts.drain(..).collect();
            return Ok(Some((
                session,
                Outgoing::Received(NotificationsReceived { delivery_ids }),
            )));
        }
        while let Some((queued_at, bytes)) = queues.sound.pop_front() {
            if queued_at.elapsed() <= MAX_FRAME_AGE {
                return Ok(Some((session, Outgoing::Sound(bytes))));
            }
        }
        Ok(None)
    }
}

/// Send one item with the handle of its session. The write is abandoned when
/// that session ends or the write takes longer than `WRITE_TIMEOUT`, so a
/// dead socket never holds up the next session's audio. A stop report is the
/// server's wait for an acknowledgement: when its write times out, the
/// session is ended instead, so the server settles the interrupted answer at
/// the connection close. False when the item was not sent.
async fn send_item(outbox: &Outbox, sink: &Sink, session: SessionSender, item: Outgoing) -> bool {
    let is_stop_report = matches!(&item, Outgoing::Played(played) if played.playback_stopped);
    let over = async {
        matches!(
            select(
                std::pin::pin!(outbox.session_over(&session)),
                Delay::new(WRITE_TIMEOUT),
            )
            .await,
            Either::Right(_)
        )
    };
    match select(sink(session.clone(), item), std::pin::pin!(over)).await {
        Either::Left((sent, _)) => {
            // A stop report that fails at once on the live session ends it too.
            if !sent && is_stop_report && outbox.is_live(&session) {
                session.end_session().await;
            }
            sent
        }
        Either::Right((timed_out, _)) => {
            if timed_out && is_stop_report {
                session.end_session().await;
            }
            false
        }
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
    /// Head advance not yet matched by registered samples: the head can move
    /// before the write that fed it is registered. Consumed when they are.
    owed: u64,
    /// Whole played frames not yet fed, one goes to each microphone frame.
    ready: VecDeque<AudioFrame>,
    /// The track generation Kotlin last started.
    generation: u64,
    /// How loud the speech is that this generation accepted, for the figure's
    /// mouth.
    loudness: SpokenLoudness,
}

impl SpeechTrack {
    /// Samples the track accepted from a write of `generation`; a write of an
    /// earlier track is ignored.
    fn written(&mut self, pcm: &[u8], generation: u64) {
        if generation != self.generation {
            return;
        }
        let (pairs, _) = pcm.as_chunks::<2>();
        let samples = pairs.iter().map(|pair| i16::from_le_bytes(*pair));
        self.written.extend(samples.clone());
        self.loudness.written(samples);
        while self.written.len() > MAX_WRITTEN_SAMPLES {
            self.written.pop_front();
        }
    }

    /// How loud the speech is from where `played` says it is heard. The report
    /// comes on the thread that writes the speech, so its delay is what this
    /// generation was given and has not played, to a millisecond.
    fn loudness_ahead(&mut self, played: &Played) -> SpeechLoudness {
        let waiting = u64::from(played.output_delay_ms) * u64::from(SPEECH_SAMPLE_RATE) / 1000;
        let heard = self.loudness.written_samples().saturating_sub(waiting);
        self.loudness.ahead(heard, played.samples_played)
    }

    /// A new track generation starts: nothing of the old one is left.
    fn reset(&mut self, generation: u64) {
        *self = Self {
            generation,
            ..Self::default()
        };
    }

    /// The played frame for one microphone frame, given the track's playback
    /// head: the samples the head advanced since the last call, in whole
    /// frames, one frame per call; the rest waits for the next calls. None
    /// when nothing played, and the canceller takes a silent frame instead.
    fn played_frame(&mut self, head: u64) -> Option<AudioFrame> {
        // A head below the last one: the track started again without a reset.
        let advance = head.saturating_sub(self.head);
        self.head = head;
        let due = self.owed.saturating_add(advance);
        let popped = usize::try_from(due)
            .unwrap_or(usize::MAX)
            .min(self.written.len());
        self.owed = due - popped as u64;
        self.partial.extend(self.written.drain(..popped));
        if self.written.is_empty() && due == 0 && !self.partial.is_empty() {
            // The speech ended mid-frame: finish the frame with silence.
            self.partial.resize(SPEECH_FRAME_SAMPLES, 0);
        }
        while self.partial.len() >= SPEECH_FRAME_SAMPLES {
            let samples = self.partial.drain(..SPEECH_FRAME_SAMPLES).collect();
            self.ready.push_back(AudioFrame { samples });
        }
        while self.ready.len() > MAX_READY_FRAMES {
            self.ready.pop_front();
        }
        self.ready.pop_front()
    }
}

/// A live link to the relay.
struct Attached {
    outbox: Arc<Outbox>,
    echo: EchoCanceller,
    /// The capture generation `echo` has cleaned frames of. It only ever
    /// holds samples of that one generation: a frame of the next one gets a
    /// new canceller.
    echo_generation: u64,
    track: SpeechTrack,
}

/// The listener and the notifications that came while there was none.
#[derive(Default)]
struct Listening {
    listener: Option<Arc<dyn VoiceListener>>,
    held: VecDeque<NotificationCall>,
    /// Whether a connection to the server is ready, whether or not the
    /// voice is attached.
    connected: bool,
    /// What the listener was last told, `None` for a new listener.
    told: Option<bool>,
    /// A thread is telling the listener; it also tells later changes.
    telling: bool,
}

#[derive(Default)]
struct Hub {
    listening: Mutex<Listening>,
    attached: Mutex<Option<Attached>>,
    /// Deliveries the device store wrote and the phone has not confirmed yet,
    /// newest last. Only these are confirmed: one the store could not write
    /// may alert, but the server sends it again until the app's own list
    /// holds it.
    stored: Mutex<VecDeque<String>>,
    /// The enrolment recorder. None until the app gives it its events.
    enrolment: Mutex<Option<EnrolmentRun>>,
    /// Also hears how far the speaker has played.
    heard_watcher: Mutex<Option<HeardWatcher>>,
}

/// Hears each report of how much speech was heard, the same `Played` that goes
/// to the server, and how loud the speech is from there on (nothing for a stop).
type HeardWatcher = Arc<dyn Fn(&Played, Option<&SpeechLoudness>) + Send + Sync>;

/// The most written deliveries waiting for their receipt. One pushed out is
/// not confirmed: the server sends it again, and it is written and confirmed
/// then.
const MAX_STORED_UNCONFIRMED: usize = 256;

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
            listening.told = None;
            std::mem::take(&mut listening.held)
        };
        self.tell_connection();
        for call in held {
            call.call(listener.as_ref());
        }
    }

    /// Tell the server a notification was shown: Kotlin calls it once the
    /// system notification is posted. Sent on the live session; when there is
    /// none, the server sends it again at the next one. A delivery the app's
    /// own list did not write is not confirmed: the server sends it again, and
    /// the store takes it then.
    fn notification_shown(&self, delivery_id: String) {
        {
            let mut stored = lock(&self.stored);
            let Some(at) = stored.iter().position(|id| id == &delivery_id) else {
                return;
            };
            stored.remove(at);
        }
        if let Some(attached) = lock(&self.attached).as_ref() {
            attached.outbox.push_receipt(DeliveryId(delivery_id));
        }
    }

    /// Whether the app's own list wrote this delivery and it waits for its
    /// receipt.
    fn delivery_written(&self, delivery_id: &str) -> bool {
        lock(&self.stored).iter().any(|id| id == delivery_id)
    }

    /// Send the receipts of deliveries shown before again: Kotlin calls it
    /// once a connection is ready, for the ones it keeps without a
    /// confirmation, and only those the app's own list wrote. The server
    /// answers each, also one it no longer has, so a confirmation lost with a
    /// connection comes again.
    fn receipts_again(&self, delivery_ids: Vec<String>) {
        if let Some(attached) = lock(&self.attached).as_ref() {
            for delivery_id in delivery_ids {
                attached.outbox.push_receipt(DeliveryId(delivery_id));
            }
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
                    Ok(Some((session, item))) => {
                        if !send_item(&sending, &sink, session, item).await {
                            tracing::debug!("a voice item was not sent");
                        }
                    }
                    Ok(None) => sending.wake.notified().await,
                }
            }
        });
        let echo_generation = self.capture_generation();
        let earlier = lock(&self.attached).replace(Attached {
            outbox,
            echo,
            echo_generation,
            track: SpeechTrack::default(),
        });
        if let Some(earlier) = earlier {
            earlier.outbox.close();
        }
    }

    /// A session started: the audio of this session goes through `sender`.
    fn session_started(&self, sender: SessionSender) {
        if let Some(attached) = lock(&self.attached).as_ref() {
            attached.outbox.start_session(sender);
        }
        self.set_connected(true);
    }

    /// Remember whether a connection is ready, and tell the listener (no
    /// lock held) when that changed.
    fn set_connected(&self, connected: bool) {
        {
            let mut listening = lock(&self.listening);
            if listening.connected == connected {
                return;
            }
            listening.connected = connected;
        }
        self.tell_connection();
    }

    /// Tell the listener the current connection state, in order, with no
    /// lock held. Only one thread tells at a time and it repeats until the
    /// listener knows the latest state, so the listener never gets an older
    /// state after a newer one. A call from inside the listener returns at
    /// once: the thread already telling picks the change up.
    fn tell_connection(&self) {
        {
            let mut listening = lock(&self.listening);
            if listening.telling {
                return;
            }
            listening.telling = true;
        }
        loop {
            let (listener, connected) = {
                let mut listening = lock(&self.listening);
                let listener = listening.listener.clone();
                match listener {
                    Some(listener) if listening.told != Some(listening.connected) => {
                        listening.told = Some(listening.connected);
                        (listener, listening.connected)
                    }
                    _ => {
                        listening.telling = false;
                        return;
                    }
                }
            };
            listener.connection_changed(connected);
        }
    }

    /// A session ended: queued items and the echo and track state are
    /// dropped, then the listener is told (no lock held) to flush playback.
    fn session_ended(&self) {
        let had_session = {
            let mut attached = lock(&self.attached);
            match attached.as_mut() {
                Some(attached) => {
                    attached.outbox.end_session();
                    // No Kotlin generation is this one: writes and head readings
                    // of the old track are ignored until `voice_speech_reset`.
                    attached.track.reset(u64::MAX);
                    if let Ok(echo) = EchoCanceller::new() {
                        attached.echo = echo;
                    }
                    true
                }
                None => false,
            }
        };
        if had_session && let Some(listener) = self.listener() {
            listener.voice_session_ended();
        }
        self.set_connected(false);
    }

    /// A microphone frame, stamped by Kotlin with `capture_generation`.
    /// Returns the current capture generation, for Kotlin to stamp the next
    /// frames with (see [`voice_microphone_frame`]).
    fn microphone_frame(
        &self,
        pcm: &[u8],
        track_generation: u64,
        playback_head_samples: u64,
        capture_generation: u64,
    ) -> u64 {
        let mut attached = lock(&self.attached);
        let current = self.capture_generation();
        // A frame stamped before the last run start or end is dropped before
        // anything reads it, so none of its samples can reach a later frame.
        if capture_generation != current {
            return current;
        }
        let Some(heard) = samples_of(pcm) else {
            return current;
        };
        let Some(attached) = attached.as_mut() else {
            return current;
        };
        // The streaming state starts fresh in every generation: the canceller
        // never holds samples of a run when the frames after it are cleaned.
        if attached.echo_generation != current {
            // Without a new one the frame is dropped, not cleaned by the old.
            let Ok(echo) = EchoCanceller::new() else {
                return current;
            };
            attached.echo = echo;
            attached.echo_generation = current;
        }
        // A frame of a stale track generation is still sent, but its head says
        // nothing about the speech now registered.
        if track_generation == attached.track.generation
            && let Some(played) = attached.track.played_frame(playback_head_samples)
        {
            attached.echo.push_played(&played);
        }
        let cleaned = attached.echo.clean(&heard);
        // The run decides by the frame's capture generation alone: during a
        // run the take gets it, outside one the server does, and a frame
        // stamped before the last run start or end goes nowhere. So a frame
        // captured during a run is never sent, however late it arrives.
        let mut enrolment = lock(&self.enrolment);
        let (stream, current) = match enrolment.as_mut() {
            Some(run) => (run.route(capture_generation, &cleaned), run.generation()),
            None => (true, current),
        };
        drop(enrolment);
        if stream {
            attached.outbox.push_sound(bytes_of(&cleaned));
        }
        current
    }

    /// The current capture generation; 0 before the recorder is set up.
    fn capture_generation(&self) -> u64 {
        lock(&self.enrolment)
            .as_ref()
            .map_or(0, EnrolmentRun::generation)
    }

    /// The app tells where the recorder's events go.
    fn set_enrolment_events(&self, events: EnrolmentEvents) {
        *lock(&self.enrolment) = Some(EnrolmentRun::new(events));
    }

    /// A command of the enrolment screens. A run is from the first start to
    /// the pause, cancel or finish; the listener hears of both, numbered by
    /// the capture generation.
    fn enrolment_command(&self, command: EnrolmentCommand) {
        let change = {
            let mut enrolment = lock(&self.enrolment);
            let Some(run) = enrolment.as_mut() else {
                return;
            };
            match command {
                EnrolmentCommand::Start(kind) => run.start(kind),
                EnrolmentCommand::Pause | EnrolmentCommand::Cancel | EnrolmentCommand::Finish => {
                    run.end()
                }
            }
        };
        if let Some(change) = change {
            self.tell_microphone_wanted(change);
        }
    }

    /// Tell the listener whether the recorder needs the microphone. Called
    /// with no lock held, so the calls of two threads may cross: the
    /// generation tells the listener which is newer. A run that cannot reach
    /// a listener fails at once.
    fn tell_microphone_wanted(&self, change: MicrophoneWanted) {
        match self.listener() {
            Some(listener) => {
                listener.enrolment_microphone_wanted(change.generation, change.wanted)
            }
            None if change.wanted => {
                self.enrolment_failed(change.generation, FailedReason::MicrophoneNotFound)
            }
            None => {}
        }
    }

    /// The microphone cannot be used for the run of capture generation
    /// `generation`: it ends and says so. A report about another run is
    /// ignored.
    fn enrolment_failed(&self, generation: u64, reason: FailedReason) {
        let change = lock(&self.enrolment)
            .as_mut()
            .and_then(|run| run.fail_run(generation, reason));
        if let Some(change) = change {
            self.tell_microphone_wanted(change);
        }
    }

    fn speech_written(&self, pcm: &[u8], track_generation: u64) {
        if let Some(attached) = lock(&self.attached).as_mut() {
            attached.track.written(pcm, track_generation);
        }
    }

    fn speech_reset(&self, track_generation: u64) {
        if let Some(attached) = lock(&self.attached).as_mut() {
            attached.track.reset(track_generation);
        }
    }

    fn playback_report(&self, played: Played) {
        let loudness = if played.playback_stopped {
            None
        } else {
            lock(&self.attached)
                .as_mut()
                .map(|attached| attached.track.loudness_ahead(&played))
        };
        // Called outside the lock.
        let watcher = lock(&self.heard_watcher).clone();
        if let Some(watcher) = watcher {
            watcher(&played, loudness.as_ref());
        }
        if let Some(attached) = lock(&self.attached).as_ref() {
            attached.outbox.push_report(played);
        }
    }

    /// The app's own list wrote this message: it may be confirmed.
    fn note_stored(&self, delivery_id: &str) {
        let mut stored = lock(&self.stored);
        if stored.iter().any(|id| id == delivery_id) {
            return;
        }
        if stored.len() >= MAX_STORED_UNCONFIRMED {
            stored.pop_front();
        }
        stored.push_back(delivery_id.to_owned());
    }

    /// Give a notification call to the listener, with no lock held. Held until
    /// the listener registers, so the server's message is not lost: a newer
    /// call replaces the held ones it makes needless.
    fn notification_call(&self, call: NotificationCall) {
        let listener = {
            let mut listening = lock(&self.listening);
            match listening.listener.clone() {
                Some(listener) => Some(listener),
                None => {
                    listening.held.retain(|older| !call.replaces(older));
                    if listening.held.len() >= MAX_HELD_NOTIFICATIONS {
                        listening.held.pop_front();
                    }
                    listening.held.push_back(call.clone());
                    None
                }
            }
        };
        if let Some(listener) = listener {
            call.call(listener.as_ref());
        }
    }

    fn server_text(&self, text: &str, stored: bool) {
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        if let Some(Ok(delivered)) = envelope.decode::<NotificationDelivered>() {
            // Shown all the same, so the alert is not late; only the receipt
            // waits for the store.
            if stored {
                self.note_stored(&delivered.delivery_id.0);
            }
            let arrival = match delivered.arrival {
                Arrival::Silent => "silent",
                Arrival::Sound => "sound",
                Arrival::Spoken => "spoken",
            };
            let notification = delivered.notification;
            self.notification_call(NotificationCall::Show {
                notification_id: notification.notification_id.0,
                delivery_id: delivered.delivery_id.0,
                title: notification.title,
                body: notification.body,
                arrival: arrival.to_owned(),
                ring: notification.timer_ring.map(|ring| RingOccurrence {
                    timer_id: ring.timer_id.0,
                    due_at: ring.due_at.0,
                }),
            });
        } else if let Some(Ok(changed)) = envelope.decode::<NotificationChanged>() {
            // A change or a removal the app's list could not take is not
            // passed on: unconfirmed, the server sends it again.
            if !stored {
                return;
            }
            self.note_stored(&changed.delivery_id.0);
            let notification = changed.notification;
            // Settled, here or on another device: its system notification
            // comes down, as for a removal (decision 1719). So does a ring that
            // was snoozed: it is delivered again when it returns.
            let snoozed_ring =
                notification.timer_ring.is_some() && notification.snoozed_until.is_some();
            let settled = notification.section == Section::Settled;
            let call = if settled || snoozed_ring {
                NotificationCall::Remove {
                    notification_id: notification.notification_id.0,
                    delivery_id: changed.delivery_id.0,
                    ring_snoozed: !settled,
                }
            } else {
                NotificationCall::Change {
                    notification_id: notification.notification_id.0,
                    delivery_id: changed.delivery_id.0,
                    title: notification.title,
                    body: notification.body,
                }
            };
            self.notification_call(call);
        } else if let Some(Ok(removed)) = envelope.decode::<NotificationRemoved>() {
            if !stored {
                return;
            }
            self.note_stored(&removed.delivery_id.0);
            self.notification_call(NotificationCall::Remove {
                notification_id: removed.notification_id.0,
                delivery_id: removed.delivery_id.0,
                ring_snoozed: false,
            });
        } else if let Some(Ok(confirmed)) = envelope.decode::<NotificationsConfirmed>() {
            // In order after the deliveries before it, so one sent again just
            // before is still known as shown when it arrives.
            self.notification_call(NotificationCall::Confirmed {
                delivery_ids: confirmed.delivery_ids.into_iter().map(|id| id.0).collect(),
            });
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
        if bytes.len() != SPEECH_FRAME_BYTES {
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

/// Link the voice service to the relay. Items are sent on `runtime`, through
/// the handle of the session they were queued in. Calling it again replaces
/// the earlier link. Chain [`session_started`] into the relay's session
/// observer too: a session that is already live is taken up here.
pub fn attach(relay: Arc<RelayCore>, runtime: tokio::runtime::Handle) {
    let sink: Sink = Arc::new(|session, item| {
        Box::pin(async move {
            match item {
                Outgoing::Sound(bytes) => session.send_binary(bytes).await,
                Outgoing::Played(played) => session.send_message(&played).await,
                Outgoing::Received(received) => session.send_message(&received).await,
            }
        })
    });
    hub().attach(sink, &runtime);
    if let Some(sender) = relay.session_sender() {
        hub().session_started(sender);
    }
}

/// A connection of the relay became ready: audio is queued and sent for it
/// from now on, through its own handle. Chain it into the relay's session
/// observer on `SessionEvent::Started`. Must not block.
pub fn session_started(sender: SessionSender) {
    hub().session_started(sender);
}

/// Act on the text of a message from the server: a `notifications.delivered`,
/// `notifications.changed` or `notifications.removed` goes to the listener
/// (held until there is one); Kotlin confirms each with
/// [`voice_notification_shown`]. `stored` says that the app's own list holds
/// it: a delivery it does not hold is shown but not confirmed. A `voice.state`
/// goes to it as a speech state change. Other messages are ignored. Must not
/// block.
pub fn server_text(text: &str, stored: bool) {
    hub().server_text(text, stored);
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

/// The server no longer knows this phone's sign-in. Chain it into the relay's
/// refused sign-in observer. Must not block.
pub fn sign_in_refused() {
    if let Some(listener) = hub().listener() {
        listener.sign_in_refused();
    }
}

/// Tell where the enrolment recorder's events go. Call it once at start. The
/// recorder does nothing before.
pub fn set_enrolment_events(events: EnrolmentEvents) {
    hub().set_enrolment_events(events);
}

/// Also hand every report of how much speech was heard to `watcher`. The page
/// uses these to time the figure's tags (the audio clock), and the loudness of
/// the speech from there on to move its mouth. It must not block.
pub fn set_heard_watcher(
    watcher: impl Fn(&Played, Option<&SpeechLoudness>) + Send + Sync + 'static,
) {
    *lock(&hub().heard_watcher) = Some(Arc::new(watcher));
}

/// A command of the enrolment screens. A run start or end is told to the
/// listener ([`VoiceListener::enrolment_microphone_wanted`]). No frame captured
/// during a run is streamed to the server. Must not block.
pub fn enrolment_command(command: EnrolmentCommand) {
    hub().enrolment_command(command);
}

/// The microphone cannot be used for the enrolment run of capture generation
/// `generation` (the one [`VoiceListener::enrolment_microphone_wanted`] got
/// with `wanted`): `reason` is `microphone_not_allowed` or
/// `microphone_not_found`. The run ends and the screens are told. A report
/// about another run is ignored. Also for a voice service that failed to
/// start or ended unexpectedly while a run was on.
#[uniffi::export]
pub fn voice_enrolment_failed(generation: u64, reason: String) {
    let reason = if reason == FailedReason::MicrophoneNotAllowed.name() {
        FailedReason::MicrophoneNotAllowed
    } else {
        FailedReason::MicrophoneNotFound
    };
    hub().enrolment_failed(generation, reason);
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

/// The system notification of this delivery is posted, now or before, or
/// this change or removal is applied: the server counts it as done
/// (`notifications.received`). Call it only after the post succeeded. Must not
/// block.
#[uniffi::export]
pub fn voice_notification_shown(delivery_id: String) {
    hub().notification_shown(delivery_id);
}

/// Whether the app's own list wrote this delivery, so it may be confirmed.
/// Kotlin keeps the ones it was told yes for, and sends only their receipts
/// again ([`voice_receipts_again`]): one not written stays unconfirmed, and
/// the server sends it again until the list holds it. Must not block.
#[uniffi::export]
pub fn voice_delivery_written(delivery_id: String) -> bool {
    hub().delivery_written(&delivery_id)
}

/// A connection is ready: send the receipts of these deliveries again, the
/// ones shown whose confirmation (`notifications.confirmed`) never came. Must
/// not block.
#[uniffi::export]
pub fn voice_receipts_again(delivery_ids: Vec<String>) {
    hub().receipts_again(delivery_ids);
}

/// One 20 ms microphone frame (640 bytes), the track generation the head
/// belongs to, and the speech track's playback head: the samples it has
/// played since it started (0 when it has not). Echo is taken out, then the
/// frame goes to the server. A frame of another size is ignored. A frame of
/// a stale track generation is sent, but no played speech is fed for it.
///
/// `capture_generation` is the enrolment recorder's capture generation the
/// frame was captured under, and the call returns the current one. Stamp
/// each frame with the last value returned, and when it changes, go on
/// stamping the old value until the recorder's buffer has been read through
/// once more, so no frame stamped with the new value holds sound from before
/// the change. A frame whose stamp is not the current generation is dropped;
/// one of the current generation goes to the enrolment take while a run is on
/// and to the server otherwise.
#[uniffi::export]
pub fn voice_microphone_frame(
    pcm: Vec<u8>,
    track_generation: u64,
    playback_head_samples: u64,
    capture_generation: u64,
) -> u64 {
    hub().microphone_frame(
        &pcm,
        track_generation,
        playback_head_samples,
        capture_generation,
    )
}

/// The bytes of speech (16-bit little-endian, any length) the speech track
/// accepted from a write, with the track generation it was written to. Call
/// it with the count the write returned. Ignored when the generation is stale.
#[uniffi::export]
pub fn voice_speech_written(pcm: Vec<u8>, track_generation: u64) {
    hub().speech_written(&pcm, track_generation);
}

/// A new track generation starts (after a flush, a recreated track or the end
/// of a session): its playback head starts from zero and nothing written is
/// left to play. Earlier generations are ignored from now on.
#[uniffi::export]
pub fn voice_speech_reset(track_generation: u64) {
    hub().speech_reset(track_generation);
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

/// This device's alert settings, as Kotlin reads them each time it alerts.
/// `vibration` is `on`, `off_in_conversation` or `off`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AlertSettings {
    pub conversation_sounds: bool,
    pub other_sounds: bool,
    pub vibration: String,
}

impl Default for AlertSettings {
    /// The defaults of `settings.md`: conversation sounds off, other sounds
    /// on, vibration off.
    fn default() -> Self {
        Self {
            conversation_sounds: false,
            other_sounds: true,
            vibration: "off".into(),
        }
    }
}

type AlertSettingsSource = Arc<dyn Fn() -> AlertSettings + Send + Sync>;

fn alert_settings_source() -> &'static Mutex<Option<AlertSettingsSource>> {
    static SOURCE: OnceLock<Mutex<Option<AlertSettingsSource>>> = OnceLock::new();
    SOURCE.get_or_init(|| Mutex::new(None))
}

/// Tell where the alert settings come from. Call it once at start. Without a
/// source, [`voice_alert_settings`] returns the defaults.
pub fn set_alert_settings_source(source: impl Fn() -> AlertSettings + Send + Sync + 'static) {
    *lock(alert_settings_source()) = Some(Arc::new(source));
}

/// The alert settings of this device, read now.
#[uniffi::export]
pub fn voice_alert_settings() -> AlertSettings {
    // Called outside the lock: the source may take a while.
    let source = lock(alert_settings_source()).clone();
    source.map_or_else(AlertSettings::default, |source| source())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use heem_core::ports::network::{Connection, Frame};
    use heem_protocol::MessageId;
    use heem_protocol::ids::{PersonId, Timestamp};
    use heem_protocol::notifications::{
        Notification, NotificationId, NotificationKind, NotificationOwner, Section,
    };

    use super::*;

    struct FakeListener {
        shown: mpsc::Sender<NotificationCall>,
        played: mpsc::Sender<Vec<u8>>,
        states: mpsc::Sender<String>,
        connections: Mutex<Vec<bool>>,
        microphone_wanted: Mutex<Vec<(u64, bool)>>,
    }

    impl VoiceListener for FakeListener {
        fn connection_changed(&self, connected: bool) {
            lock(&self.connections).push(connected);
        }

        fn enrolment_microphone_wanted(&self, generation: u64, wanted: bool) {
            lock(&self.microphone_wanted).push((generation, wanted));
        }

        fn play_speech_frame(&self, pcm: Vec<u8>) {
            self.played.send(pcm).unwrap();
        }

        fn speech_state_changed(&self, state: String) {
            self.states.send(state).unwrap();
        }

        fn voice_session_ended(&self) {
            self.states.send("session_ended".into()).unwrap();
        }

        fn sign_in_refused(&self) {
            self.states.send("sign_in_refused".into()).unwrap();
        }

        fn show_notification(
            &self,
            notification_id: String,
            delivery_id: String,
            title: String,
            body: String,
            arrival: String,
            ring: Option<RingOccurrence>,
        ) {
            self.shown
                .send(NotificationCall::Show {
                    notification_id,
                    delivery_id,
                    title,
                    body,
                    arrival,
                    ring,
                })
                .unwrap();
        }

        fn change_notification(
            &self,
            notification_id: String,
            delivery_id: String,
            title: String,
            body: String,
        ) {
            self.shown
                .send(NotificationCall::Change {
                    notification_id,
                    delivery_id,
                    title,
                    body,
                })
                .unwrap();
        }

        fn remove_notification(
            &self,
            notification_id: String,
            delivery_id: String,
            ring_snoozed: bool,
        ) {
            self.shown
                .send(NotificationCall::Remove {
                    notification_id,
                    delivery_id,
                    ring_snoozed,
                })
                .unwrap();
        }

        fn deliveries_confirmed(&self, delivery_ids: Vec<String>) {
            self.shown
                .send(NotificationCall::Confirmed { delivery_ids })
                .unwrap();
        }
    }

    fn fake_listener() -> (
        Arc<FakeListener>,
        mpsc::Receiver<NotificationCall>,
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
                connections: Mutex::default(),
                microphone_wanted: Mutex::default(),
            }),
            shown_rx,
            played_rx,
            states_rx,
        )
    }

    /// A session handle on a live fake connection.
    fn live_sender() -> SessionSender {
        use heem_core::fakes::FakeNetwork;
        use heem_core::ports::network::Network;
        let connection = futures::executor::block_on(FakeNetwork::new().connect("wss://x"));
        SessionSender::for_test(Arc::from(connection.unwrap()))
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
                timer_ring: None,
                has_login_code: false,
                approval_view: None,
                list_ref: None,
                feedback_report_key: None,
                reply_may_have_gone_out: false,
            },
            delivery_id: DeliveryId(format!("d-{id}")),
            arrival: Arrival::Sound,
            owner_only: false,
        };
        Envelope::new(MessageId(1), &delivered)
            .unwrap()
            .to_json()
            .unwrap()
    }

    #[test]
    fn the_page_hears_how_much_was_played_also_without_a_connection() {
        let hub = Hub::default();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sink = heard.clone();
        *lock(&hub.heard_watcher) = Some(Arc::new(
            move |played: &Played, _: Option<&SpeechLoudness>| {
                lock(&sink).push(played.samples_played);
            },
        ));
        hub.playback_report(Played {
            samples_played: 320,
            output_delay_ms: 0,
            playback_stopped: false,
        });
        assert_eq!(*lock(&heard), [320]);
    }

    #[test]
    fn the_listener_hears_when_a_connection_starts_and_ends() {
        let hub = Hub::default();
        let (listener, ..) = fake_listener();
        hub.listen(listener.clone());
        hub.session_started(live_sender());
        hub.session_started(live_sender());
        hub.session_ended();
        hub.session_ended();
        assert_eq!(*lock(&listener.connections), [false, true, false]);
    }

    #[test]
    fn a_notification_before_the_listener_is_held_and_unlisten_stops_callbacks() {
        let hub = Hub::default();
        hub.server_text(&delivered_text("n1"), true);
        let (listener, shown, played, states) = fake_listener();
        hub.listen(listener.clone());
        assert_eq!(
            shown.try_recv().unwrap(),
            NotificationCall::Show {
                notification_id: "n1".into(),
                delivery_id: "d-n1".into(),
                title: "Title".into(),
                body: "Body".into(),
                arrival: "sound".into(),
                ring: None,
            }
        );
        assert!(shown.try_recv().is_err());

        let state = Envelope::new(
            MessageId(2),
            &VoiceState {
                state: DeviceState::Speaking,
                muted: false,
                notification_arrived: false,
            },
        )
        .unwrap()
        .to_json()
        .unwrap();
        hub.server_text(&state, true);
        hub.server_binary(&[1_u8; SPEECH_FRAME_BYTES]);
        hub.server_binary(&[1_u8; 3]);
        assert_eq!(states.try_recv().unwrap(), "speaking");
        assert_eq!(played.try_recv().unwrap().len(), SPEECH_FRAME_BYTES);
        assert!(played.try_recv().is_err());

        hub.unlisten();
        hub.server_binary(&[1_u8; SPEECH_FRAME_BYTES]);
        hub.server_text(&state, true);
        assert!(played.try_recv().is_err());
        assert!(states.try_recv().is_err());
        hub.server_text(&delivered_text("n2"), true);
        assert!(shown.try_recv().is_err());
    }

    #[test]
    fn held_notifications_are_bounded() {
        let hub = Hub::default();
        for number in 0..(MAX_HELD_NOTIFICATIONS + 5) {
            hub.server_text(&delivered_text(&format!("n{number}")), true);
        }
        let (listener, shown, _, _) = fake_listener();
        hub.listen(listener);
        let ids: Vec<String> = shown
            .try_iter()
            .map(|call| call.notification_id().to_owned())
            .collect();
        assert_eq!(ids.len(), MAX_HELD_NOTIFICATIONS);
        assert_eq!(ids[0], "n5");

        // Only a delivery the app's list wrote may be confirmed, however many
        // come after one it could not write.
        hub.server_text(&delivered_text("unwritten"), false);
        for number in 0..(MAX_STORED_UNCONFIRMED + 5) {
            hub.server_text(&delivered_text(&format!("w{number}")), true);
        }
        // Kotlin asks before it keeps a delivery for the receipts sent again:
        // one not written is never among them.
        assert!(!hub.delivery_written("d-unwritten"));
        assert!(hub.delivery_written(&format!("d-w{}", MAX_STORED_UNCONFIRMED + 4)));
        let stored = lock(&hub.stored);
        assert!(!stored.contains(&"d-unwritten".to_owned()));
        assert_eq!(stored.len(), MAX_STORED_UNCONFIRMED);
    }

    #[test]
    fn a_held_removal_replaces_the_held_delivery_of_its_notification() {
        let hub = Hub::default();
        hub.server_text(&delivered_text("n1"), true);
        hub.server_text(&delivered_text("n2"), true);
        let removed = NotificationRemoved {
            notification_id: NotificationId("n1".into()),
            delivery_id: DeliveryId("r-n1".into()),
        };
        hub.server_text(
            &Envelope::new(MessageId(2), &removed)
                .unwrap()
                .to_json()
                .unwrap(),
            true,
        );
        // Settled on another device: taken down as a removal (decision 1719).
        let Some(Ok(delivered)) = Envelope::from_json(&delivered_text("n2"))
            .unwrap()
            .decode::<NotificationDelivered>()
        else {
            panic!("no delivery");
        };
        let mut notification = delivered.notification;
        notification.section = Section::Settled;
        let settled = NotificationChanged {
            notification,
            delivery_id: DeliveryId("c-n2".into()),
        };
        hub.server_text(
            &Envelope::new(MessageId(3), &settled)
                .unwrap()
                .to_json()
                .unwrap(),
            true,
        );
        // Saved receipts are held in their place and replace nothing.
        let confirmed = NotificationsConfirmed {
            delivery_ids: vec![DeliveryId("d-n1".into())],
        };
        hub.server_text(
            &Envelope::new(MessageId(4), &confirmed)
                .unwrap()
                .to_json()
                .unwrap(),
            true,
        );
        let (listener, shown, _, _) = fake_listener();
        hub.listen(listener);
        let calls: Vec<NotificationCall> = shown.try_iter().collect();
        assert_eq!(
            calls,
            vec![
                NotificationCall::Remove {
                    notification_id: "n1".into(),
                    delivery_id: "r-n1".into(),
                    ring_snoozed: false,
                },
                NotificationCall::Remove {
                    notification_id: "n2".into(),
                    delivery_id: "c-n2".into(),
                    ring_snoozed: false,
                },
                NotificationCall::Confirmed {
                    delivery_ids: vec!["d-n1".into()],
                },
            ]
        );
    }

    #[test]
    fn the_microphone_queue_is_bounded_and_reports_go_first() {
        let outbox = Outbox::default();
        outbox.start_session(live_sender());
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
            Ok(Some((_, Outgoing::Played(played)))) if played.samples_played == 5
        ));
        let Ok(Some((_, Outgoing::Sound(first)))) = outbox.take_next() else {
            panic!("no sound");
        };
        assert_eq!(first, vec![3]);
        outbox.end_session();
        assert!(matches!(outbox.take_next(), Ok(None)));
        outbox.close();
        assert!(outbox.take_next().is_err());
    }

    #[test]
    fn a_stop_report_survives_age_and_overflow() {
        let outbox = Outbox::default();
        outbox.start_session(live_sender());
        let stopped = |samples_played| Played {
            samples_played,
            output_delay_ms: 0,
            playback_stopped: true,
        };
        outbox.push_report(stopped(7));
        for number in 0..(MAX_QUEUED_REPORTS + 4) {
            outbox.push_report(Played {
                samples_played: number as u64,
                output_delay_ms: 0,
                playback_stopped: false,
            });
        }
        {
            // Everything has waited longer than any age limit.
            let mut queues = lock(&outbox.queues);
            let old = Instant::now() - MAX_REPORT_AGE - Duration::from_secs(1);
            for entry in queues.reports.iter_mut() {
                entry.0 = old;
            }
        }
        let Ok(Some((_, Outgoing::Played(played)))) = outbox.take_next() else {
            panic!("the stop report was lost");
        };
        assert!(played.playback_stopped && played.samples_played == 7);
        assert!(matches!(outbox.take_next(), Ok(None)));
    }

    #[test]
    fn a_write_that_waits_is_abandoned_when_its_session_ends_or_times_out() {
        let outbox = Arc::new(Outbox::default());
        let hanging: Sink = Arc::new(|_, _| Box::pin(futures::future::pending()));
        let sound = || Outgoing::Sound(vec![1]);

        // The session ends while the write waits: the sender goes on at once.
        let sender = live_sender();
        outbox.start_session(sender.clone());
        let ending = outbox.clone();
        let ended = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            ending.end_session();
        });
        let started = Instant::now();
        let sent = futures::executor::block_on(send_item(&outbox, &hanging, sender, sound()));
        ended.join().unwrap();
        assert!(!sent);
        assert!(started.elapsed() < WRITE_TIMEOUT);

        // The session lives on but the write never finishes: the timeout.
        let sender = live_sender();
        outbox.start_session(sender.clone());
        let started = Instant::now();
        let sent = futures::executor::block_on(send_item(&outbox, &hanging, sender, sound()));
        assert!(!sent);
        assert!(started.elapsed() >= WRITE_TIMEOUT);
    }

    /// A connection that only notes it was closed.
    struct CloseSpy(Arc<std::sync::atomic::AtomicBool>);

    #[async_trait::async_trait]
    impl Connection for CloseSpy {
        async fn send(&self, _: Frame) -> Result<(), heem_core::ports::PortError> {
            Ok(())
        }

        fn incoming(&self) -> heem_core::ports::Stream<'static, Frame> {
            heem_core::ports::boxed(futures::stream::pending())
        }

        async fn close(&self) {
            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn a_stop_report_that_cannot_be_written_in_time_ends_the_session() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let outbox = Outbox::default();
        let hanging: Sink = Arc::new(|_, _| Box::pin(futures::future::pending()));
        let report = |playback_stopped| {
            Outgoing::Played(Played {
                samples_played: 1,
                output_delay_ms: 0,
                playback_stopped,
            })
        };
        let closed = Arc::new(AtomicBool::new(false));
        let sender = SessionSender::for_test(Arc::new(CloseSpy(closed.clone())));
        outbox.start_session(sender.clone());

        // A progress report that times out is only dropped.
        assert!(!futures::executor::block_on(send_item(
            &outbox,
            &hanging,
            sender.clone(),
            report(false)
        )));
        assert!(!closed.load(Ordering::SeqCst));

        // A stop report that times out ends the session.
        assert!(!futures::executor::block_on(send_item(
            &outbox,
            &hanging,
            sender,
            report(true)
        )));
        assert!(closed.load(Ordering::SeqCst));
    }

    #[test]
    fn a_stop_report_that_fails_at_once_ends_the_session() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let outbox = Outbox::default();
        let failing: Sink = Arc::new(|_, _| Box::pin(async { false }));
        let report = |playback_stopped| {
            Outgoing::Played(Played {
                samples_played: 1,
                output_delay_ms: 0,
                playback_stopped,
            })
        };
        let closed = Arc::new(AtomicBool::new(false));
        let sender = SessionSender::for_test(Arc::new(CloseSpy(closed.clone())));
        outbox.start_session(sender.clone());

        assert!(!futures::executor::block_on(send_item(
            &outbox,
            &failing,
            sender.clone(),
            report(false)
        )));
        assert!(!closed.load(Ordering::SeqCst));

        assert!(!futures::executor::block_on(send_item(
            &outbox,
            &failing,
            sender,
            report(true)
        )));
        assert!(closed.load(Ordering::SeqCst));
    }

    #[test]
    fn nothing_is_queued_between_sessions_and_an_item_keeps_its_own_session_handle() {
        let outbox = Outbox::default();
        outbox.push_sound(vec![1]);
        assert!(matches!(outbox.take_next(), Ok(None)));

        outbox.start_session(live_sender());
        outbox.push_sound(vec![2]);
        outbox.end_session();
        outbox.push_sound(vec![3]);
        // The first session's audio and the audio refused after it are both gone.
        assert!(matches!(outbox.take_next(), Ok(None)));

        outbox.start_session(live_sender());
        outbox.push_sound(vec![4]);
        let Ok(Some((_, Outgoing::Sound(bytes)))) = outbox.take_next() else {
            panic!("no sound");
        };
        assert_eq!(bytes, vec![4]);
    }

    #[test]
    fn the_loudness_is_that_of_the_speech_at_the_reported_place() {
        let mut track = SpeechTrack::default();
        let quiet = [0_u8; SPEECH_FRAME_BYTES];
        let loud: Vec<u8> = [16_384_i16; SPEECH_FRAME_SAMPLES]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        for pcm in [&quiet[..], &quiet[..], &loud[..], &loud[..]] {
            track.written(pcm, 0);
        }
        // 80 ms written, 40 ms of it not played, in an answer that went on
        // from 48000.
        let ahead = track.loudness_ahead(&Played {
            samples_played: 48_960,
            output_delay_ms: 40,
            playback_stopped: false,
        });
        assert_eq!(ahead.from_sample, 48_480);
        assert_eq!(ahead.loudness, [0.0, 0.5, 0.5]);
    }

    #[test]
    fn played_frames_follow_the_playback_head_not_the_writes() {
        let mut track = SpeechTrack::default();
        let samples: Vec<i16> = (0..(SPEECH_FRAME_SAMPLES * 2) as i16).collect();
        let pcm: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        // A burst of two frames is accepted at once.
        track.written(&pcm, 0);
        assert!(track.played_frame(0).is_none());
        // Half a frame played: nothing whole yet.
        assert!(track.played_frame(240).is_none());
        // The head reaches one frame: the first frame, exactly.
        let frame = track.played_frame(480).unwrap();
        assert_eq!(frame.samples, samples[..SPEECH_FRAME_SAMPLES]);
        // The head stalls: nothing, the canceller feeds silence.
        assert!(track.played_frame(480).is_none());
        // Played to the end.
        let frame = track.played_frame(960).unwrap();
        assert_eq!(frame.samples, samples[SPEECH_FRAME_SAMPLES..]);
        // A reset starts again from zero, on a new generation; old writes are ignored.
        track.reset(1);
        track.written(&pcm, 0);
        track.written(&pcm[..SPEECH_FRAME_BYTES], 1);
        assert!(track.played_frame(480).is_some());
        assert!(track.played_frame(480).is_none());
    }

    #[test]
    fn a_head_that_moves_before_the_write_is_registered_is_owed_not_lost() {
        let mut track = SpeechTrack::default();
        let samples: Vec<i16> = (0..(SPEECH_FRAME_SAMPLES * 2) as i16).collect();
        let pcm: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        // The head moves a whole frame, then two frames are registered.
        assert!(track.played_frame(480).is_none());
        track.written(&pcm, 0);
        // The owed frame is consumed, exactly, on the next call.
        let frame = track.played_frame(480).unwrap();
        assert_eq!(frame.samples, samples[..SPEECH_FRAME_SAMPLES]);
        // A head that jumps two frames feeds one frame per call; the rest waits.
        track.written(&pcm, 0);
        let first = track.played_frame(1440).unwrap();
        assert_eq!(first.samples, samples[SPEECH_FRAME_SAMPLES..]);
        let second = track.played_frame(1440).unwrap();
        assert_eq!(second.samples, samples[..SPEECH_FRAME_SAMPLES]);
        assert!(track.played_frame(1440).is_none());
    }

    #[test]
    fn a_microphone_frame_reaches_the_sender_with_reports_first() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (sent_tx, sent_rx) = mpsc::channel::<Outgoing>();
        let sent_tx = Mutex::new(sent_tx);
        let sink: Sink = Arc::new(move |_, item| {
            sent_tx.lock().unwrap().send(item).unwrap();
            Box::pin(async { true })
        });
        let hub = Hub::default();
        hub.attach(sink, runtime.handle());
        hub.session_started(live_sender());

        hub.microphone_frame(&[0_u8; FRAME_BYTES], 0, 0, 0);
        hub.microphone_frame(&[0_u8; 10], 0, 0, 0);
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

    #[test]
    fn a_failure_of_an_older_run_is_ignored_and_one_of_this_run_ends_it() {
        use crate::enrolment_run::EnrolmentEvent;
        use crate::enrolment_take::TakeKind;

        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let hub = Hub::default();
        hub.set_enrolment_events(Arc::new(move |event| lock(&sink).push(event)));
        let listener = fake_listener().0;
        hub.listen(listener.clone());
        hub.enrolment_command(EnrolmentCommand::Start(TakeKind::Sentence));
        // Run 1 is on. A report about run 7 changes nothing.
        hub.enrolment_failed(7, FailedReason::MicrophoneNotAllowed);
        assert!(lock(&seen).is_empty());
        hub.enrolment_failed(1, FailedReason::MicrophoneNotAllowed);
        assert!(matches!(
            lock(&seen).last(),
            Some(EnrolmentEvent::Failed {
                reason: FailedReason::MicrophoneNotAllowed
            })
        ));
        // It is over: another report about it is ignored too.
        let told = lock(&seen).len();
        hub.enrolment_failed(1, FailedReason::MicrophoneNotFound);
        assert_eq!(lock(&seen).len(), told);
        // Kotlin heard the start and the end of the failed run, numbered.
        assert_eq!(*lock(&listener.microphone_wanted), [(1, true), (2, false)]);
    }

    #[test]
    fn a_frame_captured_during_a_run_is_never_sent_after_it() {
        use crate::enrolment_take::TakeKind;

        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (sent_tx, sent_rx) = mpsc::channel::<Outgoing>();
        let sent_tx = Mutex::new(sent_tx);
        let sink: Sink = Arc::new(move |_, item| {
            sent_tx.lock().unwrap().send(item).unwrap();
            Box::pin(async { true })
        });
        let hub = Hub::default();
        hub.attach(sink, runtime.handle());
        hub.session_started(live_sender());
        hub.set_enrolment_events(Arc::new(|_| {}));
        hub.listen(fake_listener().0);
        let frame = [1_u8; FRAME_BYTES];
        let sent = || {
            std::iter::from_fn(|| sent_rx.recv_timeout(Duration::from_millis(100)).ok())
                .filter(|item| matches!(item, Outgoing::Sound(_)))
                .count()
        };

        assert_eq!(hub.microphone_frame(&frame, 0, 0, 0), 0);
        assert_eq!(sent(), 1);
        hub.enrolment_command(EnrolmentCommand::Start(TakeKind::Sentence));
        // Stamped before the start, arriving during the run: the frame call
        // hands Kotlin the run's generation, nothing is sent.
        assert_eq!(hub.microphone_frame(&frame, 0, 0, 0), 1);
        assert_eq!(hub.microphone_frame(&frame, 0, 0, 1), 1);
        hub.enrolment_command(EnrolmentCommand::Pause);
        let echo_generation = || lock(&hub.attached).as_ref().unwrap().echo_generation;
        // The run's frames had their own canceller.
        assert_eq!(echo_generation(), 1);
        // Stamped during the run, arriving after its end: dropped before the
        // canceller reads it.
        assert_eq!(hub.microphone_frame(&frame, 0, 0, 1), 2);
        assert_eq!(echo_generation(), 1);
        assert_eq!(sent(), 0);
        // Stamped after the end: streamed again, through a new canceller.
        assert_eq!(hub.microphone_frame(&frame, 0, 0, 2), 2);
        assert_eq!(echo_generation(), 2);
        assert_eq!(sent(), 1);
    }
}
