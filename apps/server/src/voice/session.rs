//! The voice loop of one device connection.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use futures::StreamExt;
use futures::channel::mpsc;
use heem_core::ports::clock::Clock;
use heem_core::ports::sound::PlaybackPosition;
use heem_core::ports::speech_to_text::{SpeechToText, SttSettings};
use heem_core::ports::text_to_speech::TextToSpeech;
use heem_protocol::audio::{AudioFrame, FRAME_MS};
use heem_protocol::push_to_talk::PushToTalkChange;
use heem_protocol::voice::{DeviceState, Speaker, SpeechClause, VoiceState, VoiceText};
use heem_protocol::{Envelope, Message, MessageIds};
use heem_voice::stream::{
    InterruptionSettings, LoopInput, LoopOutput, LoopState, RequestWriter, SpeechGate, SummonCheck,
    VoiceAssistant, VoiceLoop,
};

use super::frames::{decode_microphone, encode_speech};
use super::timelines::VoiceTimelines;

/// How many microphone frames may wait for the loop: ten seconds.
pub(super) const WAITING_FRAMES: usize = 500;

/// The speech gate notices silence a little late.
const SILENCE_MARGIN_MS: u32 = 200;

/// Where a session's messages go: the device's connection.
pub trait VoiceSink: Send + Sync {
    /// Send a binary message (a frame of speech).
    fn send_binary(&self, bytes: Vec<u8>);
    /// Send a control message.
    fn send(&self, envelope: Envelope);
}

/// The parts one voice loop is made of.
pub struct VoiceParts {
    /// Hears the person.
    pub stt: Arc<dyn SpeechToText>,
    /// Speaks the answer.
    pub tts: Arc<dyn TextToSpeech>,
    /// How the person is heard.
    pub stt_settings: SttSettings,
    /// Answers the person.
    pub assistant: Arc<dyn VoiceAssistant>,
    /// Says whether heard speech is meant for the assistant.
    pub summon_check: Arc<dyn SummonCheck>,
    /// Says whether someone is speaking.
    pub gate: Box<dyn SpeechGate>,
    /// Times the request.
    pub clock: Arc<dyn Clock>,
    /// When speech over the answer counts as an interruption.
    pub interruption: InterruptionSettings,
    /// Gives a better text of the requests.
    pub request_writer: Option<Arc<dyn RequestWriter>>,
    /// Where the timings of finished requests are kept, for the whole server.
    pub timelines: VoiceTimelines,
}

/// One device connection's voice loop, running on tokio.
pub struct VoiceSession {
    /// The microphone: bounded, and a frame may be dropped.
    inputs: Mutex<mpsc::Sender<LoopInput>>,
    /// The device's reports: sound cannot crowd them out.
    reports: mpsc::UnboundedSender<LoopInput>,
    /// The conversation is muted: the microphone's frames are dropped, so they
    /// reach no turn.
    muted: Arc<AtomicBool>,
    /// The device sent sound since the last mute, so a sentence may be going on.
    has_heard: AtomicBool,
    /// Says where a microphone frame comes from, as it arrives.
    summon_check: Arc<dyn SummonCheck>,
}

impl VoiceSession {
    /// Start the loop. Needs a tokio runtime.
    pub fn start(parts: VoiceParts, sink: Arc<dyn VoiceSink>) -> Self {
        let (input_tx, input_rx) = mpsc::channel(WAITING_FRAMES);
        let (report_tx, report_rx) = mpsc::unbounded();
        let (output_tx, mut output_rx) = mpsc::channel(WAITING_FRAMES);
        let summon_check = parts.summon_check.clone();
        let voice_loop = VoiceLoop::new(
            parts.stt,
            parts.tts,
            parts.stt_settings,
            parts.assistant,
            parts.summon_check,
            parts.gate,
            parts.clock,
            parts.interruption,
        )
        .with_request_writer(parts.request_writer);
        tokio::spawn(voice_loop.run(input_rx, report_rx, output_tx));

        let timelines = parts.timelines;
        tokio::spawn(async move {
            let mut sender = DeviceSender::new(sink);
            while let Some(output) = output_rx.next().await {
                if let LoopOutput::RequestFinished(timeline) = output {
                    // The write is blocking: it runs off this task, so it
                    // cannot hold back the next request's sound.
                    let timelines = timelines.clone();
                    tokio::task::spawn_blocking(move || timelines.push(timeline));
                } else {
                    sender.send(output);
                }
            }
        });
        Self {
            inputs: Mutex::new(input_tx),
            reports: report_tx,
            muted: Arc::new(AtomicBool::new(false)),
            has_heard: AtomicBool::new(false),
            summon_check,
        }
    }

    /// Share the flag that says the conversation is muted, which the server sets.
    pub fn with_muted(mut self, muted: Arc<AtomicBool>) -> Self {
        self.muted = muted;
        self
    }

    /// A binary message came from the device: a frame of microphone sound.
    /// One that is not a frame, does not fit in the queue, or comes while the
    /// conversation is muted, is dropped.
    pub fn on_binary(&self, bytes: &[u8]) {
        if self.muted.load(Ordering::SeqCst) {
            return;
        }
        if let Ok(frame) = decode_microphone(bytes) {
            self.has_heard.store(true, Ordering::SeqCst);
            self.push_frame(frame);
        }
    }

    /// The person mutes: what they said until now is a whole sentence. No sound comes
    /// after it, so the silence that ends it, of this many milliseconds, is made here.
    pub fn end_sentence(&self, turn_end_ms: u32) {
        if !self.has_heard.swap(false, Ordering::SeqCst) {
            return;
        }
        for _ in 0..(turn_end_ms + SILENCE_MARGIN_MS).div_ceil(FRAME_MS) {
            self.push_frame(AudioFrame::silence());
        }
    }

    fn push_frame(&self, frame: AudioFrame) {
        let origin = self.summon_check.speech_origin();
        let _ = self
            .inputs
            .lock()
            .unwrap()
            .try_send(LoopInput::MicrophoneFrom(frame, origin));
    }

    /// The push-to-talk key went down, was let go, or was cancelled. It joins the queue of
    /// the microphone frames, so it stays in order with them.
    pub fn on_push_to_talk(&self, change: PushToTalkChange) {
        // A fresh clone of a futures `Sender` has a slot of its own: the message is never
        // dropped when the queue is full, and it does not overtake the frames in it. The
        // reports are not used: they would overtake the frames.
        let _ = self
            .inputs
            .lock()
            .unwrap()
            .clone()
            .try_send(LoopInput::PushToTalk(change));
    }

    /// The device says how far it has played the current answer.
    /// `playback_stopped` marks the one report it sends once it has stopped.
    pub fn on_played(&self, position: PlaybackPosition, playback_stopped: bool) {
        // Never dropped: only a closed loop has no use for it.
        let _ = self.reports.unbounded_send(LoopInput::Played {
            position,
            playback_stopped,
        });
    }

    /// Cut the answer of one request, which was made for the wrong person. It goes with
    /// the reports, so it does not wait for the microphone frames.
    pub fn withdraw_answer(&self, request_id: String) {
        let _ = self
            .reports
            .unbounded_send(LoopInput::WithdrawAnswer { request_id });
    }

    /// Say what the assistant has ready to announce, when the loop does nothing else.
    pub fn announce(&self) {
        let _ = self.reports.unbounded_send(LoopInput::Announce);
    }

    /// The connection is closed: the loop ends once it has handled what is queued.
    pub fn close(&self) {
        self.inputs.lock().unwrap().close_channel();
        self.reports.close_channel();
    }
}

impl Drop for VoiceSession {
    fn drop(&mut self) {
        self.close();
    }
}

/// Turns what the loop says into messages on the connection.
struct DeviceSender {
    sink: Arc<dyn VoiceSink>,
    message_ids: MessageIds,
    /// The line number given out last.
    last_line: u32,
    /// The line the answer being written is on.
    answer_line: Option<u32>,
}

impl DeviceSender {
    fn new(sink: Arc<dyn VoiceSink>) -> Self {
        Self {
            sink,
            message_ids: MessageIds::new(),
            last_line: 0,
            answer_line: None,
        }
    }

    fn next_line(&mut self) -> u32 {
        self.last_line += 1;
        self.last_line
    }

    fn send_state(&mut self, state: DeviceState) {
        self.send_message(&VoiceState {
            state,
            muted: false,
            notification_arrived: false,
        });
    }

    fn send_message<M: Message>(&mut self, message: &M) {
        if let Ok(envelope) = Envelope::new(self.message_ids.next(), message) {
            self.sink.send(envelope);
        }
    }

    /// The one place that maps what the loop says to the wire.
    fn send(&mut self, output: LoopOutput) {
        match output {
            LoopOutput::Heard { text, done } => {
                // A new request starts a new line, and its answer another.
                self.answer_line = None;
                let line = self.next_line();
                self.send_message(&VoiceText {
                    line,
                    from: Speaker::Heard,
                    append: text,
                    done,
                    // Named by the device's state sink, which knows who answers.
                    assistant: None,
                });
            }
            LoopOutput::AnswerText { append, done } => {
                let line = match self.answer_line {
                    Some(line) => line,
                    None => {
                        let line = self.next_line();
                        self.answer_line = Some(line);
                        line
                    }
                };
                if done {
                    self.answer_line = None;
                }
                self.send_message(&VoiceText {
                    line,
                    from: Speaker::Assistant,
                    append,
                    done,
                    // Named by the device's state sink, which knows who answers.
                    assistant: None,
                });
            }
            LoopOutput::State(state) => self.send_state(match state {
                LoopState::Listening => DeviceState::Listening,
                LoopState::Thinking => DeviceState::Thinking,
                LoopState::Speaking => DeviceState::Speaking,
            }),
            LoopOutput::SpeechClause { text, start_sample } => self.send_message(&SpeechClause {
                clause_text: text,
                clause_start_sample: start_sample,
            }),
            LoopOutput::Speech(frame) => self.sink.send_binary(encode_speech(&frame)),
            // How a stop is told is an open question: for now the device is
            // told it is listening again.
            LoopOutput::StopSpeech => self.send_state(DeviceState::Listening),
            LoopOutput::RequestFinished(_) => {}
        }
    }
}
