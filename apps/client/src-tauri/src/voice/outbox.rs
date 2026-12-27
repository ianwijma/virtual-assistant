//! What the voice sends to the server: one queue per connection.
//!
//! The voice loop only puts items in. A sender future takes them out in order
//! and does the network work, so the voice never waits on the network. The
//! queue holds microphone frames, reports of how much speech was played and
//! push-to-talk changes, in one order, so a stop report is always sent before
//! the microphone frames that were recorded after it, and a push-to-talk
//! change stays between the frames it was made between.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::task::Poll;

use futures::channel::oneshot;
use futures::task::AtomicWaker;
use heem_bridge::relay::{SessionEvent, SessionId};
use heem_protocol::push_to_talk::PushToTalkChange;
use heem_protocol::voice::Played;

use super::VoiceLink;

/// Microphone frames kept in the queue: 1 s. When the connection is slower
/// than the microphone, the oldest frames are dropped.
pub const MIC_FRAMES_MAX: usize = 50;

/// One item for the server.
#[derive(Clone, Debug, PartialEq)]
pub enum Outgoing {
    /// A binary message: one microphone frame.
    Mic(Vec<u8>),
    /// A report of how much speech was played. One that must be kept (a stop
    /// report, the report that the speech drained) is never dropped or
    /// merged into another; the others are merged into the one queued.
    Report { played: Played, must_keep: bool },
    /// The push-to-talk key was pressed or let go. It is never dropped, merged
    /// or overtaken, and it does not count against the microphone frames.
    PushToTalk(PushToTalkChange),
    /// The person ended the conversation. Behind the end of a hold, which would
    /// otherwise open a new one.
    EndConversation(EndSent),
    /// Not for the server: the microphone was muted here. Once this comes out,
    /// every frame recorded before the mute has gone out. It needs no
    /// connection, and the end of one keeps it.
    Muted(u64),
}

/// Says that the end of a conversation went out: its receiver hears it, or that
/// it was dropped with its connection, which ended the conversation too.
#[derive(Clone, Debug)]
pub struct EndSent(Arc<Mutex<Option<oneshot::Sender<()>>>>);

impl EndSent {
    pub fn new() -> (Self, oneshot::Receiver<()>) {
        let (sender, receiver) = oneshot::channel();
        (Self(Arc::new(Mutex::new(Some(sender)))), receiver)
    }

    fn tell(&self) {
        let sender = self.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(sender) = sender {
            let _ = sender.send(());
        }
    }
}

impl PartialEq for EndSent {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The queue of one connection at a time.
#[derive(Default)]
pub struct Outbox {
    /// The signed-in connection the items are for. None: nothing is queued.
    session: Option<SessionId>,
    items: VecDeque<Outgoing>,
}

impl Outbox {
    /// Use `session` for what is queued from now on, or none. The queue is
    /// cleared: its items belong to the old server.
    pub fn set_session(&mut self, session: Option<SessionId>) {
        self.session = session;
        self.items.retain(|item| matches!(item, Outgoing::Muted(_)));
    }

    /// Queue the end of what was recorded before the mute `number`.
    pub fn push_muted(&mut self, number: u64) {
        self.items.push_back(Outgoing::Muted(number));
    }

    /// The mute at the front of the queue, taken out.
    pub fn pop_muted(&mut self) -> Option<u64> {
        let Some(Outgoing::Muted(number)) = self.items.front() else {
            return None;
        };
        let number = *number;
        self.items.pop_front();
        Some(number)
    }

    /// The connection the device was signed in on, or lost.
    pub fn on_session_event(&mut self, event: SessionEvent) {
        match event {
            // Only the Android voice service needs the handle of a connection.
            SessionEvent::Started(_) => {}
            SessionEvent::SignedIn(session) => self.set_session(Some(session)),
            SessionEvent::Ended(session) => {
                if self.session == Some(session) {
                    self.set_session(None);
                }
            }
        }
    }

    /// Queue a microphone frame. With no signed-in connection it is dropped:
    /// no audio goes out before sign-in.
    pub fn push_mic(&mut self, bytes: Vec<u8>) {
        if self.session.is_none() {
            return;
        }
        let queued = self
            .items
            .iter()
            .filter(|item| matches!(item, Outgoing::Mic(_)))
            .count();
        if queued >= MIC_FRAMES_MAX
            && let Some(oldest) = self
                .items
                .iter()
                .position(|item| matches!(item, Outgoing::Mic(_)))
        {
            self.items.remove(oldest);
        }
        self.items.push_back(Outgoing::Mic(bytes));
    }

    /// Queue a report. With no signed-in connection it is dropped. One that
    /// need not be kept replaces the one of its kind that is already queued.
    pub fn push_report(&mut self, played: Played, must_keep: bool) {
        if self.session.is_none() {
            return;
        }
        if !must_keep
            && let Some(Outgoing::Report { played: queued, .. }) =
                self.items.iter_mut().find(|item| {
                    matches!(
                        item,
                        Outgoing::Report {
                            must_keep: false,
                            ..
                        }
                    )
                })
        {
            *queued = played;
            return;
        }
        self.items.push_back(Outgoing::Report { played, must_keep });
    }

    /// Queue a push-to-talk change, in order with the frames. With no
    /// signed-in connection it is dropped.
    pub fn push_push_to_talk(&mut self, change: PushToTalkChange) {
        if self.session.is_none() {
            return;
        }
        self.items.push_back(Outgoing::PushToTalk(change));
    }

    /// Queue the end of the conversation, in order with the rest. With no
    /// signed-in connection it is dropped: there is no conversation.
    pub fn push_end(&mut self, sent: EndSent) {
        if self.session.is_none() {
            return;
        }
        self.items.push_back(Outgoing::EndConversation(sent));
    }

    /// The next item, with the connection it was made for.
    pub fn pop(&mut self) -> Option<(SessionId, Outgoing)> {
        let session = self.session?;
        self.items.pop_front().map(|item| (session, item))
    }
}

/// An outbox shared by the voice loop, which fills it, and the sender.
#[derive(Default)]
pub struct SharedOutbox {
    outbox: Mutex<Outbox>,
    waker: AtomicWaker,
}

impl SharedOutbox {
    fn with<T>(&self, change: impl FnOnce(&mut Outbox) -> T) -> T {
        let result = change(&mut self.outbox.lock().unwrap_or_else(|e| e.into_inner()));
        self.waker.wake();
        result
    }

    pub fn on_session_event(&self, event: SessionEvent) {
        self.with(|outbox| outbox.on_session_event(event));
    }

    pub fn push_mic(&self, bytes: Vec<u8>) {
        self.with(|outbox| outbox.push_mic(bytes));
    }

    pub fn push_report(&self, played: Played, must_keep: bool) {
        self.with(|outbox| outbox.push_report(played, must_keep));
    }

    pub fn push_push_to_talk(&self, change: PushToTalkChange) {
        self.with(|outbox| outbox.push_push_to_talk(change));
    }

    pub fn push_end(&self, sent: EndSent) {
        self.with(|outbox| outbox.push_end(sent));
    }

    pub fn push_muted(&self, number: u64) {
        self.with(|outbox| outbox.push_muted(number));
    }

    /// Everything queued, for a test without a sender.
    #[cfg(test)]
    pub fn take_all(&self) -> Vec<Outgoing> {
        self.with(|outbox| outbox.items.drain(..).collect())
    }

    /// The next item for the server. `on_muted` hears of each mute whose
    /// earlier frames have all gone out.
    async fn next(&self, on_muted: &(dyn Fn(u64) + Send + Sync)) -> (SessionId, Outgoing) {
        loop {
            let next = futures::future::poll_fn(|cx| {
                self.waker.register(cx.waker());
                let mut outbox = self.outbox.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(number) = outbox.pop_muted() {
                    return Poll::Ready(Err(number));
                }
                match outbox.pop() {
                    Some(item) => Poll::Ready(Ok(item)),
                    None => Poll::Pending,
                }
            })
            .await;
            match next {
                Ok(item) => return item,
                Err(number) => on_muted(number),
            }
        }
    }
    /// Waits until `session` is no longer the one the outbox is for.
    async fn session_over(&self, session: SessionId) {
        futures::future::poll_fn(|cx| {
            self.waker.register(cx.waker());
            let current = self
                .outbox
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .session;
            if current == Some(session) {
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        })
        .await
    }
}

/// Send what is queued, in order, each item to the connection it was made
/// for. An item the link refuses (an older connection, not signed in) is
/// dropped. Only this future waits on the network. A send that is still
/// waiting when its connection ends is dropped: a stalled write must not
/// hold up the next connection. `on_muted`: see [`SharedOutbox::next`].
pub async fn send_outgoing(
    outbox: &SharedOutbox,
    link: &dyn VoiceLink,
    on_muted: &(dyn Fn(u64) + Send + Sync),
) {
    loop {
        let (session, item) = outbox.next(on_muted).await;
        let send = async {
            match item {
                Outgoing::Mic(bytes) => link.send_binary(session, bytes).await,
                Outgoing::Report { played, .. } => link.send_played(session, played).await,
                Outgoing::PushToTalk(change) => link.send_push_to_talk(session, change).await,
                Outgoing::EndConversation(sent) => {
                    let ended = link.end_conversation(session).await;
                    sent.tell();
                    ended
                }
                // `next` keeps these to itself.
                Outgoing::Muted(_) => true,
            }
        };
        let _ = futures::future::select(
            std::pin::pin!(send),
            std::pin::pin!(outbox.session_over(session)),
        )
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;

    fn report(samples_played: u64, playback_stopped: bool) -> Played {
        Played {
            samples_played,
            output_delay_ms: 0,
            playback_stopped,
        }
    }

    #[test]
    fn a_stalled_connection_loses_old_microphone_frames_and_never_a_stop_report() {
        let mut outbox = Outbox::default();
        outbox.set_session(Some(SessionId(1)));
        for n in 0..60u8 {
            outbox.push_mic(vec![n]);
            if n == 30 {
                outbox.push_report(report(320, true), true);
            }
            if n % 10 == 0 {
                outbox.push_report(report(u64::from(n), false), false);
            }
        }

        let mut mic = Vec::new();
        let mut reports = Vec::new();
        while let Some((session, item)) = outbox.pop() {
            assert_eq!(session, SessionId(1));
            match item {
                Outgoing::Mic(bytes) => mic.push(bytes[0]),
                Outgoing::Report { played, .. } => reports.push(played),
                Outgoing::PushToTalk(_) | Outgoing::EndConversation(_) | Outgoing::Muted(_) => {}
            }
        }
        assert!(mic.len() <= MIC_FRAMES_MAX);
        assert_eq!(
            mic,
            (10..60).collect::<Vec<u8>>(),
            "the oldest were dropped"
        );
        assert_eq!(
            reports.iter().filter(|r| r.playback_stopped).count(),
            1,
            "the stop report is still there"
        );
        assert_eq!(
            reports.iter().filter(|r| !r.playback_stopped).count(),
            1,
            "progress reports were merged"
        );
    }

    #[test]
    fn a_send_that_stalls_is_dropped_when_its_session_ends() {
        use std::sync::Mutex;
        use std::sync::atomic::{AtomicUsize, Ordering};

        /// Session 1 never completes a send; others are recorded.
        #[derive(Default)]
        struct StalledLink {
            sent: Mutex<Vec<(SessionId, Vec<u8>)>>,
            started: AtomicUsize,
        }
        #[async_trait::async_trait]
        impl VoiceLink for StalledLink {
            async fn send_binary(&self, session: SessionId, bytes: Vec<u8>) -> bool {
                self.started.fetch_add(1, Ordering::SeqCst);
                if session == SessionId(1) {
                    futures::future::pending().await
                }
                self.sent.lock().unwrap().push((session, bytes));
                true
            }
            async fn send_played(&self, _: SessionId, _: Played) -> bool {
                true
            }
            async fn send_push_to_talk(&self, _: SessionId, _: PushToTalkChange) -> bool {
                true
            }
            async fn end_conversation(&self, _: SessionId) -> bool {
                true
            }
        }

        let outbox = SharedOutbox::default();
        let link = StalledLink::default();
        outbox.on_session_event(SessionEvent::SignedIn(SessionId(1)));
        outbox.push_mic(vec![1]);

        // Muted while the frame before it is still on its way.
        outbox.push_muted(7);
        let muted = AtomicUsize::new(0);
        let on_muted = |number: u64| muted.store(number as usize, Ordering::SeqCst);

        let mut sender = std::pin::pin!(send_outgoing(&outbox, &link, &on_muted));
        let waker = futures::task::noop_waker();
        let mut cx = std::task::Context::from_waker(&waker);
        assert!(sender.as_mut().poll(&mut cx).is_pending());
        assert_eq!(link.started.load(Ordering::SeqCst), 1);
        assert_eq!(muted.load(Ordering::SeqCst), 0, "a frame is still going");

        // The end of the connection drops the frame, and the mute stays queued.
        outbox.on_session_event(SessionEvent::Ended(SessionId(1)));
        assert!(sender.as_mut().poll(&mut cx).is_pending());
        assert_eq!(muted.load(Ordering::SeqCst), 7);

        outbox.on_session_event(SessionEvent::Ended(SessionId(1)));
        outbox.on_session_event(SessionEvent::SignedIn(SessionId(2)));
        outbox.push_mic(vec![2]);
        assert!(sender.as_mut().poll(&mut cx).is_pending());
        assert_eq!(*link.sent.lock().unwrap(), vec![(SessionId(2), vec![2])]);
    }

    #[test]
    fn the_end_of_a_conversation_goes_out_behind_the_end_of_the_hold() {
        /// Writes down what it is asked to send.
        #[derive(Default)]
        struct WritingLink(Mutex<Vec<String>>);
        #[async_trait::async_trait]
        impl VoiceLink for WritingLink {
            async fn send_binary(&self, _: SessionId, _: Vec<u8>) -> bool {
                true
            }
            async fn send_played(&self, _: SessionId, _: Played) -> bool {
                true
            }
            async fn send_push_to_talk(&self, _: SessionId, change: PushToTalkChange) -> bool {
                self.0.lock().unwrap().push(format!("{change:?}"));
                true
            }
            async fn end_conversation(&self, _: SessionId) -> bool {
                self.0.lock().unwrap().push("End".to_owned());
                true
            }
        }
        let outbox = SharedOutbox::default();
        let link = WritingLink::default();
        outbox.on_session_event(SessionEvent::SignedIn(SessionId(1)));
        outbox.push_push_to_talk(PushToTalkChange::Pressed);
        outbox.push_push_to_talk(PushToTalkChange::Cancelled);
        let (sent, mut told) = EndSent::new();
        outbox.push_end(sent);
        assert_eq!(told.try_recv(), Ok(None), "it has not gone out");

        let mut sender = std::pin::pin!(send_outgoing(&outbox, &link, &|_| {}));
        let waker = futures::task::noop_waker();
        let mut cx = std::task::Context::from_waker(&waker);
        assert!(sender.as_mut().poll(&mut cx).is_pending());
        assert_eq!(*link.0.lock().unwrap(), ["Pressed", "Cancelled", "End"]);
        assert_eq!(told.try_recv(), Ok(Some(())));

        // Without a connection there is nothing to end: nobody waits for it.
        outbox.on_session_event(SessionEvent::Ended(SessionId(1)));
        let (sent, mut told) = EndSent::new();
        outbox.push_end(sent);
        assert!(told.try_recv().is_err());
    }

    #[test]
    fn nothing_is_queued_without_a_session_and_an_end_clears_everything() {
        let mut outbox = Outbox::default();
        outbox.push_mic(vec![1]);
        outbox.push_report(report(1, true), true);
        assert!(outbox.pop().is_none());

        outbox.on_session_event(SessionEvent::SignedIn(SessionId(1)));
        outbox.push_mic(vec![1]);
        outbox.push_report(report(1, true), true);
        // The end of another connection changes nothing.
        outbox.on_session_event(SessionEvent::Ended(SessionId(9)));
        assert!(outbox.pop().is_some());

        outbox.on_session_event(SessionEvent::Ended(SessionId(1)));
        assert!(outbox.pop().is_none());
        outbox.push_mic(vec![2]);
        assert!(outbox.pop().is_none());
    }
}
