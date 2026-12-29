//! The voice of the web app: it joins the page's microphone and speaker with the
//! connection. The page opens both, and says when the microphone may be heard.

use std::cell::{Cell, OnceCell, RefCell};
use std::sync::{Arc, Weak};

use futures::FutureExt;
use heem_bridge::Ui;
use heem_bridge::relay::{RelayCore, SessionEvent, SessionId};
use heem_protocol::Envelope;
use heem_protocol::audio::FRAME_SAMPLES;
use heem_protocol::voice::VoiceState;
use js_sys::{Function, Uint8Array};
use wasm_bindgen::JsValue;

use crate::speech_player::{Output, Round, SpeechPlayer};

/// Bytes in one frame of the microphone.
const MICROPHONE_FRAME_BYTES: usize = FRAME_SAMPLES * 2;

/// The silence that is sent when the microphone goes quiet: 0.8 s, more than the
/// 0.6 s after which the server takes a turn as ended.
const QUIET_FRAMES: usize = 40;

pub struct BrowserVoice {
    player: RefCell<SpeechPlayer>,
    /// The page's speaker, while it has one.
    speaker: RefCell<Option<Function>>,
    /// The signed-in connection. No sound goes out without one.
    session: Cell<Option<SessionId>>,
    /// The connection the page listens for. A call ends with its connection, and
    /// the page may hear of that only after the next one is there.
    listening_for: Cell<Option<SessionId>>,
    /// The connection a call of this page is on. The relay says so itself, so a
    /// page that is late cannot send the sound of a call that is over.
    call_on: Cell<Option<SessionId>>,
    link: OnceCell<(Weak<RelayCore>, Ui)>,
}

impl BrowserVoice {
    pub fn new() -> Self {
        Self {
            player: RefCell::new(SpeechPlayer::new()),
            speaker: RefCell::new(None),
            session: Cell::new(None),
            listening_for: Cell::new(None),
            call_on: Cell::new(None),
            link: OnceCell::new(),
        }
    }

    /// Called once, when the relay that this voice listens to is made.
    pub fn connect(self: &Arc<Self>, relay: &Arc<RelayCore>, ui: Ui) {
        let _ = self.link.set((Arc::downgrade(relay), ui));
        let voice = self.clone();
        // It runs under the relay's lock: it only notes this.
        relay.on_call(move |is_on| voice.call_on.set(voice.session.get().filter(|_| is_on)));
    }

    pub fn on_session_event(&self, event: &SessionEvent) {
        match event {
            SessionEvent::Started(_) => {}
            SessionEvent::SignedIn(session) => self.session.set(Some(*session)),
            SessionEvent::Ended(session) if self.session.get() == Some(*session) => {
                self.session.set(None);
                self.run(SpeechPlayer::on_session_ended);
            }
            SessionEvent::Ended(_) => {}
        }
    }

    pub fn on_server_text(&self, text: &str) {
        // Looked at first: most messages are none, and can be large.
        if !text.contains("\"voice.state\"") {
            return;
        }
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        if let Some(Ok(VoiceState { state, .. })) = envelope.decode::<VoiceState>() {
            self.run(|player| player.on_state(state));
        }
    }

    pub fn on_server_binary(&self, bytes: Vec<u8>) {
        self.run(|player| player.on_frame(bytes));
    }

    /// The page has a speaker, or none any more. It is called with a
    /// `Uint8Array` to play, or with the number of a new round.
    pub fn set_speaker(&self, speaker: Option<Function>) {
        let has_speaker = speaker.is_some();
        *self.speaker.borrow_mut() = speaker;
        self.run(|player| player.set_speaker(has_speaker));
    }

    pub fn on_heard(&self, round: Round, samples: u64) {
        self.run(|player| player.on_heard(round, samples));
    }

    /// The page starts to listen, on the connection of now, or stops.
    pub fn set_listening(&self, is_listening: bool) {
        self.listening_for
            .set(self.session.get().filter(|_| is_listening));
    }

    pub fn on_microphone_frame(&self, bytes: Vec<u8>) {
        let session = self.session.get();
        let is_heard = session.is_some()
            && self.listening_for.get() == session
            && self.call_on.get() == session;
        if is_heard && bytes.len() == MICROPHONE_FRAME_BYTES {
            self.send_sound(bytes);
        }
    }

    /// The microphone is not heard for a while: the server ends the turn.
    pub fn on_microphone_quiet(&self) {
        for _ in 0..QUIET_FRAMES {
            self.send_sound(vec![0; MICROPHONE_FRAME_BYTES]);
        }
    }

    fn send_sound(&self, bytes: Vec<u8>) {
        if let Some((relay, session)) = self.relay().zip(self.session.get()) {
            // A browser's socket takes it at once, so the sound keeps its place
            // between the messages.
            let _ = relay.send_binary(session, bytes).now_or_never();
        }
    }

    fn relay(&self) -> Option<Arc<RelayCore>> {
        self.link.get()?.0.upgrade()
    }

    /// Let the player take something in, and do what it asks for.
    fn run(&self, change: impl FnOnce(&mut SpeechPlayer) -> Vec<Output>) {
        let outputs = change(&mut self.player.borrow_mut());
        for output in outputs {
            match output {
                Output::Play(bytes) => self.tell_speaker(&Uint8Array::from(bytes.as_slice())),
                Output::StartRound(round) => self.tell_speaker(&round.into()),
                Output::Loudness(loudness) => {
                    if let (Some(relay), Some((_, ui))) = (self.relay(), self.link.get()) {
                        relay.tell_ui(ui, &loudness);
                    }
                }
                Output::Played(played) => {
                    let Some(relay) = self.relay() else { continue };
                    if let Some(session) = self.session.get() {
                        let _ = relay.send_message_in(session, &played).now_or_never();
                    }
                    if let Some((_, ui)) = self.link.get() {
                        relay.tell_ui(ui, &played);
                    }
                }
            }
        }
    }

    fn tell_speaker(&self, what: &JsValue) {
        let speaker = self.speaker.borrow().clone();
        if let Some(speaker) = speaker {
            // A speaker that throws must not break the core.
            let _ = speaker.call1(&JsValue::NULL, what);
        }
    }
}
