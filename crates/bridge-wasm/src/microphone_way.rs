//! Where a frame of the page's microphone goes: to the recording of a person's
//! voice, to home, or nowhere. Plain logic, without the browser.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use heem_bridge::enrolment_run::{EnrolmentEvent, EnrolmentRun};
use heem_bridge::enrolment_take::TakeKind;
use heem_bridge::relay::SessionId;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};

/// Bytes in one frame of the microphone.
pub const MICROPHONE_FRAME_BYTES: usize = FRAME_SAMPLES * 2;

type EnrolmentEventQueue = Arc<Mutex<VecDeque<EnrolmentEvent>>>;

fn lock(events: &EnrolmentEventQueue) -> MutexGuard<'_, VecDeque<EnrolmentEvent>> {
    events.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the page listens for, other than a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListensFor {
    Call,
    /// Outside a call too: its person switched that on.
    WakeWord,
}

pub struct MicrophoneWay {
    /// The signed-in connection. No sound goes out without one.
    session: Cell<Option<SessionId>>,
    /// The connection the page listens on, and what for. A call ends with its
    /// connection, and the page may hear of that only after the next one is there.
    listening: Cell<Option<(SessionId, ListensFor)>>,
    /// The connection a call of this page is on. The relay says so itself, so a
    /// page that is late cannot send the sound of a call that is over.
    call_on: Cell<Option<SessionId>>,
    recording: RefCell<EnrolmentRun>,
    /// The page's number for the recording that is on, or was last.
    recording_number: Cell<u32>,
    /// What the recording said. It has to be `Send`, which a way to the page is
    /// not, so it waits here until it is told.
    events: EnrolmentEventQueue,
}

impl MicrophoneWay {
    pub fn new() -> Self {
        let events = EnrolmentEventQueue::default();
        let told = events.clone();
        Self {
            session: Cell::new(None),
            listening: Cell::new(None),
            call_on: Cell::new(None),
            recording: RefCell::new(EnrolmentRun::new(Arc::new(move |event| {
                lock(&told).push_back(event);
            }))),
            recording_number: Cell::new(0),
            events,
        }
    }

    pub fn session(&self) -> Option<SessionId> {
        self.session.get()
    }

    pub fn set_session(&self, session: Option<SessionId>) {
        self.session.set(session);
    }

    /// A call of this page began on the connection of now, or is over.
    pub fn set_call(&self, is_on: bool) {
        self.call_on.set(self.session.get().filter(|_| is_on));
    }

    /// The page starts to listen, on the connection of now, or stops.
    pub fn set_listening(&self, listens_for: Option<ListensFor>) {
        self.listening.set(self.session.get().zip(listens_for));
    }

    /// Record one take. The recording begins with its first take, and goes on
    /// until [`end_recording`](Self::end_recording).
    pub fn start_take(&self, recording_number: u32, kind: TakeKind) {
        // The page has to listen anew for what goes on after it.
        self.listening.set(None);
        self.recording_number.set(recording_number);
        self.recording.borrow_mut().start(kind);
    }

    pub fn end_recording(&self) {
        self.recording.borrow_mut().end();
        // The page asked for the end: what was not told yet is of no use.
        lock(&self.events).clear();
    }

    /// What the recording said since the last time, with its number.
    pub fn take_events(&self) -> (u32, Vec<EnrolmentEvent>) {
        (
            self.recording_number.get(),
            lock(&self.events).drain(..).collect(),
        )
    }

    /// Takes in one frame, and gives it back when it goes to home.
    pub fn on_frame(&self, bytes: Vec<u8>) -> Option<Vec<u8>> {
        if bytes.len() != MICROPHONE_FRAME_BYTES {
            return None;
        }
        // Before anything about the connection: no sound of a recording is ever
        // sent, also not in a call.
        let mut recording = self.recording.borrow_mut();
        if recording.muted() {
            let (samples, _) = bytes.as_chunks::<2>();
            let samples = samples.iter().copied().map(i16::from_le_bytes).collect();
            let generation = recording.generation();
            recording.route(generation, &AudioFrame { samples });
            return None;
        }
        let (listens_on, listens_for) = self.listening.get()?;
        let is_heard = self.session.get() == Some(listens_on)
            && (listens_for == ListensFor::WakeWord || self.call_on.get() == Some(listens_on));
        is_heard.then_some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(amplitude: i16) -> Vec<u8> {
        amplitude.to_le_bytes().repeat(FRAME_SAMPLES)
    }

    /// The page is in a call, and is heard.
    fn in_a_call() -> MicrophoneWay {
        let way = MicrophoneWay::new();
        way.set_session(Some(SessionId(1)));
        way.set_call(true);
        way.set_listening(Some(ListensFor::Call));
        assert!(way.on_frame(frame(8000)).is_some());
        way
    }

    #[test]
    fn for_the_wake_word_a_frame_goes_to_home_without_a_call() {
        let way = MicrophoneWay::new();
        let is_heard = || way.on_frame(frame(8000)).is_some();
        // Not signed in: nobody hears it, also not later.
        way.set_listening(Some(ListensFor::WakeWord));
        way.set_session(Some(SessionId(1)));
        assert!(!is_heard());
        way.set_listening(Some(ListensFor::WakeWord));
        assert!(is_heard());
        way.start_take(1, TakeKind::Sentence);
        assert!(!is_heard());
        way.end_recording();
        assert!(!is_heard());
        way.set_listening(Some(ListensFor::WakeWord));
        assert!(is_heard());
        // Switched off, or out of view.
        way.set_listening(None);
        assert!(!is_heard());
        way.set_listening(Some(ListensFor::WakeWord));
        way.set_session(Some(SessionId(2)));
        assert!(!is_heard());
    }

    #[test]
    fn no_frame_of_a_recording_goes_to_home_also_during_a_call() {
        let way = in_a_call();
        way.start_take(7, TakeKind::WakeWord);
        // Also when the page says by mistake that it listens for the call.
        way.set_listening(Some(ListensFor::Call));
        let said = [0; 10].into_iter().chain([8000; 25]).chain([0; 40]);
        for amplitude in said {
            assert_eq!(way.on_frame(frame(amplitude)), None);
        }
        let (number, events) = way.take_events();
        assert_eq!(number, 7);
        let takes = events.iter().filter_map(|event| match event {
            EnrolmentEvent::Take { frames, .. } => Some(frames),
            _ => None,
        });
        let [take] = takes.collect::<Vec<_>>()[..] else {
            panic!("one take");
        };
        // The bytes are read as the samples they are.
        assert!(take.iter().any(|frame| frame.samples == [8000; 320]));

        // Between two takes nothing is sent either.
        assert_eq!(way.on_frame(frame(8000)), None);
        assert!(way.take_events().1.is_empty());
    }

    #[test]
    fn after_a_recording_the_call_is_heard_once_the_page_listens_again() {
        let way = in_a_call();
        way.start_take(1, TakeKind::Sentence);
        way.on_frame(frame(8000));
        way.end_recording();
        assert!(way.take_events().1.is_empty());
        assert_eq!(way.on_frame(frame(8000)), None);
        way.set_listening(Some(ListensFor::Call));
        assert!(way.on_frame(frame(8000)).is_some());
    }

    #[test]
    fn a_frame_goes_to_home_only_in_a_call_on_the_connection_it_was_for() {
        let way = in_a_call();
        way.set_session(Some(SessionId(2)));
        assert_eq!(way.session(), Some(SessionId(2)));
        assert_eq!(way.on_frame(frame(8000)), None);
        way.set_call(true);
        way.set_listening(Some(ListensFor::Call));
        assert_eq!(way.on_frame(vec![0; 3]), None);
        assert!(way.on_frame(frame(8000)).is_some());
        way.set_call(false);
        assert_eq!(way.on_frame(frame(8000)), None);
    }
}
