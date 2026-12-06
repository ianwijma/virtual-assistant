//! The voice loop of one device connection.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use futures::StreamExt;
use futures::channel::mpsc;
use heem_core::ports::clock::Clock;
use heem_core::ports::sound::PlaybackPosition;
use heem_core::ports::speech_to_text::{SpeechToText, SttSettings};
use heem_core::ports::text_to_speech::{TextToSpeech, Voice};
use heem_protocol::voice::{DeviceState, Speaker, VoiceState, VoiceText};
use heem_protocol::{Envelope, Message, MessageIds};
use heem_voice::stream::{
    InterruptionSettings, LoopInput, LoopOutput, LoopState, RequestTimeline, SpeechGate,
    VoiceAssistant, VoiceLoop,
};

use super::frames::{decode_microphone, encode_speech};

/// How many microphone frames may wait for the loop: ten seconds.
const WAITING_FRAMES: usize = 500;

/// How many finished requests' timelines are kept.
const KEPT_TIMELINES: usize = 50;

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
    /// The voice that speaks.
    pub voice: Voice,
    /// How the person is heard.
    pub stt_settings: SttSettings,
    /// Answers the person.
    pub assistant: Arc<dyn VoiceAssistant>,
    /// Says whether someone is speaking.
    pub gate: Box<dyn SpeechGate>,
    /// Times the request.
    pub clock: Arc<dyn Clock>,
    /// When speech over the answer counts as an interruption.
    pub interruption: InterruptionSettings,
}

/// One device connection's voice loop, running on tokio.
pub struct VoiceSession {
    inputs: Mutex<mpsc::Sender<LoopInput>>,
    timelines: Arc<Mutex<VecDeque<RequestTimeline>>>,
}

impl VoiceSession {
    /// Start the loop. Needs a tokio runtime.
    pub fn start(parts: VoiceParts, sink: Arc<dyn VoiceSink>) -> Self {
        let (input_tx, input_rx) = mpsc::channel(WAITING_FRAMES);
        let (output_tx, mut output_rx) = mpsc::channel(WAITING_FRAMES);
        let voice_loop = VoiceLoop::new(
            parts.stt,
            parts.tts,
            parts.voice,
            parts.stt_settings,
            parts.assistant,
            parts.gate,
            parts.clock,
            parts.interruption,
        );
        tokio::spawn(voice_loop.run(input_rx, output_tx));

        let timelines = Arc::new(Mutex::new(VecDeque::new()));
        let kept = timelines.clone();
        tokio::spawn(async move {
            let mut sender = DeviceSender::new(sink);
            while let Some(output) = output_rx.next().await {
                if let LoopOutput::RequestFinished(timeline) = output {
                    let mut kept = kept.lock().unwrap();
                    if kept.len() == KEPT_TIMELINES {
                        kept.pop_front();
                    }
                    kept.push_back(timeline);
                } else {
                    sender.send(output);
                }
            }
        });
        Self {
            inputs: Mutex::new(input_tx),
            timelines,
        }
    }

    /// A binary message came from the device: a frame of microphone sound.
    /// One that is not a frame, or does not fit in the queue, is dropped.
    pub fn on_binary(&self, bytes: &[u8]) {
        if let Ok(frame) = decode_microphone(bytes) {
            let _ = self
                .inputs
                .lock()
                .unwrap()
                .try_send(LoopInput::Microphone(frame));
        }
    }

    /// The device says how far it has played the current answer.
    pub fn on_played(&self, position: PlaybackPosition) {
        let _ = self
            .inputs
            .lock()
            .unwrap()
            .try_send(LoopInput::Played(position));
    }

    /// The connection is closed: the loop ends once it has handled what is queued.
    pub fn close(&self) {
        self.inputs.lock().unwrap().close_channel();
    }

    /// The timings of the last finished requests, oldest first.
    pub fn timelines(&self) -> Vec<RequestTimeline> {
        self.timelines.lock().unwrap().iter().cloned().collect()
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
            winding_down: false,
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
                });
            }
            LoopOutput::State(state) => self.send_state(match state {
                LoopState::Listening => DeviceState::Listening,
                LoopState::Thinking => DeviceState::Thinking,
                LoopState::Speaking => DeviceState::Speaking,
            }),
            LoopOutput::Speech(frame) => self.sink.send_binary(encode_speech(&frame)),
            // How a stop is told is an open question: for now the device is
            // told it is listening again.
            LoopOutput::StopSpeech => self.send_state(DeviceState::Listening),
            LoopOutput::RequestFinished(_) => {}
        }
    }
}
