use std::collections::VecDeque;
use std::sync::Arc;

use futures::channel::mpsc;
use futures::future::BoxFuture;
use futures::{FutureExt, SinkExt, StreamExt, select_biased};
use heem_core::ports::clock::Clock;
use heem_core::ports::sound::PlaybackPosition;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech};
use heem_core::ports::{Stream, boxed};
use heem_protocol::audio::{AudioFrame, SPEECH_FRAME_SAMPLES};
use heem_protocol::push_to_talk::PushToTalkChange;

use super::assistant::{AnnouncementEnd, AnswerOutcome, AnswerStart, VoiceAssistant};
use super::clauses::ClauseSplitter;
use super::cut::{SpokenClause, heard_text};
use super::gate::SpeechGate;
use super::interruption::{InterruptionEvent, InterruptionSettings, InterruptionTracker};
use super::own_words::is_from_reply;
use super::summon::{KeptSpeech, SpeechOrigin, SummonCheck, SummonVerdict};
use super::timeline::{RequestTimeline, TimelineStep};
use super::writer::{LiveWriting, RequestWriter, SpokenTurn, text_of};

/// What the loop is fed.
#[derive(Clone, Debug, PartialEq)]
pub enum LoopInput {
    /// The next microphone frame, just heard.
    Microphone(AudioFrame),
    /// The next microphone frame, with where it came from as noted when it arrived: the
    /// loop may handle it later.
    MicrophoneFrom(AudioFrame, SpeechOrigin),
    /// How far the device has played the current answer, in samples from the
    /// start of the answer.
    Played {
        /// Where the device is.
        position: PlaybackPosition,
        /// The device has stopped playing: this is its one last report, and
        /// the final truth about what was played.
        playback_stopped: bool,
    },
    /// The push-to-talk key went down, was let go, or was cancelled. It comes in
    /// the same queue as the microphone frames, so it is in order with them.
    PushToTalk(PushToTalkChange),
    /// The answer of this request may not go on: it was made for the wrong person. It is
    /// cut at once. Ignored when the loop answers another request, or none.
    WithdrawAnswer {
        /// The id the answer started with (`AnswerStart::request_id`).
        request_id: String,
    },
    /// Say what the assistant has ready to announce, such as a notification. It never cuts
    /// in: a loop that hears, thinks or speaks says that it is busy.
    Announce,
    /// The connection is closed. The loop ends.
    Closed,
}

/// What the loop says.
#[derive(Clone, Debug, PartialEq)]
pub enum LoopOutput {
    /// What the person said.
    Heard {
        /// The text.
        text: String,
        /// This is the whole text.
        done: bool,
    },
    /// A piece of the answer text.
    AnswerText {
        /// The text to add.
        append: String,
        /// The answer is complete.
        done: bool,
    },
    /// The loop changed state.
    State(LoopState),
    /// The sound of a clause of the answer follows.
    SpeechClause {
        /// The words of the clause. Empty for an announcement, which has no captions.
        text: String,
        /// Its first sample, counted from the start of the answer.
        start_sample: u64,
    },
    /// A frame of speech to play.
    Speech(AudioFrame),
    /// Stop playing at once.
    StopSpeech,
    /// A request is over. Its timings.
    RequestFinished(RequestTimeline),
}

/// What the loop is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopState {
    /// Waiting for the person to speak.
    Listening,
    /// The person's turn is over; the answer has not started to sound.
    Thinking,
    /// The answer is being spoken.
    Speaking,
}

/// The conversation loop of one connection.
pub struct VoiceLoop {
    stt: Arc<dyn SpeechToText>,
    tts: Arc<dyn TextToSpeech>,
    stt_settings: SttSettings,
    assistant: Arc<dyn VoiceAssistant>,
    summon_check: Arc<dyn SummonCheck>,
    gate: Box<dyn SpeechGate>,
    clock: Arc<dyn Clock>,
    interruption: InterruptionSettings,
    /// Gives a better text of what is said to the assistant.
    request_writer: Option<Arc<dyn RequestWriter>>,
}

impl VoiceLoop {
    /// A loop made of these parts.
    #[allow(clippy::too_many_arguments)] // one argument per part of the loop
    pub fn new(
        stt: Arc<dyn SpeechToText>,
        tts: Arc<dyn TextToSpeech>,
        stt_settings: SttSettings,
        assistant: Arc<dyn VoiceAssistant>,
        summon_check: Arc<dyn SummonCheck>,
        gate: Box<dyn SpeechGate>,
        clock: Arc<dyn Clock>,
        interruption: InterruptionSettings,
    ) -> Self {
        Self {
            stt,
            tts,
            stt_settings,
            assistant,
            summon_check,
            gate,
            clock,
            interruption,
            request_writer: None,
        }
    }

    /// Have the requests written down by another recogniser too.
    pub fn with_request_writer(mut self, writer: Option<Arc<dyn RequestWriter>>) -> Self {
        self.request_writer = writer;
        self
    }

    /// Run until `Closed` arrives, the inputs end or the outputs are dropped.
    ///
    /// `reports` is a way in that sound cannot crowd out: the device's
    /// positions and `Closed` go there, and are handled before the next
    /// microphone frame. `inputs` is the (bounded) way for the microphone.
    pub async fn run(
        self,
        inputs: mpsc::Receiver<LoopInput>,
        reports: mpsc::UnboundedReceiver<LoopInput>,
        outputs: mpsc::Sender<LoopOutput>,
    ) {
        let mut runner = Runner::new(self, outputs);
        // Only fails when the outputs are gone, which is also a reason to stop.
        let _ = runner.drive(inputs, reports).await;
    }
}

/// The outputs are gone.
struct OutputsGone;

type Flow = Result<(), OutputsGone>;

/// One answer on its way out.
struct Answer {
    clauses: Option<mpsc::UnboundedSender<Clause>>,
    splitter: ClauseSplitter,
    answer_text: String,
    clause_texts: Vec<String>,
    /// Where each finished clause sits in the audio.
    spoken: Vec<SpokenClause>,
    frames: Vec<AudioFrame>,
    /// How many of `frames` are sent.
    sent: usize,
    /// The clauses to name before the next of `frames` is sent. An answer that waits for a
    /// person shows no captions yet.
    unsent_clauses: Vec<LoopOutput>,
    samples_played: u64,
    /// It is an announcement: no request asked for it, and only "stop" cuts it.
    announcement: bool,
}

impl Answer {
    fn new(clauses: mpsc::UnboundedSender<Clause>, announcement: bool) -> Self {
        Self {
            clauses: Some(clauses),
            splitter: ClauseSplitter::new(),
            answer_text: String::new(),
            clause_texts: Vec::new(),
            spoken: Vec::new(),
            frames: Vec::new(),
            sent: 0,
            unsent_clauses: Vec::new(),
            samples_played: 0,
            announcement,
        }
    }

    /// All of the answer is made, sent and played.
    fn is_played_out(&self, all_generated: bool) -> bool {
        let total_samples = (self.frames.len() * SPEECH_FRAME_SAMPLES) as u64;
        all_generated && self.sent == self.frames.len() && self.samples_played >= total_samples
    }

    /// The text of a completed answer: all of it, unless a clause got no
    /// audio (or no final chunk), which was never heard.
    fn completed_text(&self) -> String {
        if self.spoken.len() == self.clause_texts.len()
            && self.spoken.iter().all(|clause| clause.start != clause.end)
        {
            return self.answer_text.clone();
        }
        heard_text(
            &self.clause_texts,
            &self.spoken,
            &self.frames,
            (self.frames.len() * SPEECH_FRAME_SAMPLES) as u64,
        )
    }

    fn heard_text(&self) -> String {
        heard_text(
            &self.clause_texts,
            &self.spoken,
            &self.frames,
            self.samples_played,
        )
    }
}

enum Event {
    Chunk(Option<SpeechChunk>),
    Piece(Option<String>),
    Stt(Option<SttEvent>),
    Written(Option<String>),
    StopListener(Option<SttEvent>),
    Report(Option<LoopInput>),
    ReleaseWaitOver,
    HandOverWaitOver,
    AnnouncementStuck,
    StopReportMissing,
    FramesStopped,
    PersonWaitOver,
    BeforePress(Option<SttEvent>),
    Input(Option<LoopInput>),
}

/// How long an announcement waits for the device's stop report of what was spoken before it.
const LAST_STOP_REPORT_WAIT_MS: u64 = 5_000;

/// How long an announcement may go on without the device playing more of it. A device that
/// cannot play now, such as a phone whose voice service has stopped, reports nothing.
const ANNOUNCEMENT_WAIT: std::time::Duration = std::time::Duration::from_secs(15);

/// How long a cut announcement waits for the device to say that it stopped.
pub(super) const STOP_REPORT_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// How long the loop waits for the last text after the key is let go: a hung
/// recogniser cannot hang the device.
const RELEASE_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// How long after a reply has ended its last sound may still start a turn: 500 ms at
/// 20 ms a frame. Speech that starts later is the person's, also in the reply's words.
const REPLY_TAIL_FRAMES: usize = 25;

/// A held push-to-talk key, and what was said since it went down.
struct Hold {
    /// The texts of the turns heard so far. Pauses do not end the request.
    texts: Vec<String>,
    /// The frames of those turns, for the summon check.
    utterance: Vec<AudioFrame>,
    /// The turns themselves, for the text of the request.
    turns: Vec<SpokenTurn>,
    /// The clause that played at the press: from here on the reply's words can be heard.
    first_clause: usize,
    /// The text of an answer that ended by itself during the hold. Its last sound may
    /// still be on its way through the recogniser.
    ended_reply_text: String,
    /// Microphone frames since that answer ended, to tell its last sound from speech
    /// that began later.
    frames_since_reply: usize,
    /// Set at the release: the last text is awaited until this is over.
    release_wait: Option<futures_timer::Delay>,
    /// The sentence that was being said at the press, once its text is known.
    before_press: Option<KeptTurn>,
    /// The key was let go and the hold's own last text is in.
    is_heard: bool,
}

/// How many turns said while the assistant thinks are kept. The oldest goes first.
const MOST_KEPT_TURNS: usize = 8;

/// How long such a turn is kept: 2 minutes from its end, as long as the longest speech.
const KEPT_TURN_AGE_MS: u64 = 120_000;

/// How long an answer waits for somebody who speaks, from when they began: 25 seconds, and
/// then [`LAST_WORDS_WAIT`] for the text of it.
const PERSON_WAIT_MS: u64 = 25_000;

/// How long it waits when no microphone frame comes any more.
const QUIET_MICROPHONE_MS: u64 = 2_000;

/// The recogniser reports speech at most this long after its first frame: 1 second. It can
/// be reading the turn before it.
const REPORT_DELAY_FRAMES: usize = 50;

/// How many frames their origin is kept of: 2 seconds.
const ORIGIN_FRAMES: usize = 100;

/// How long the text of what was said is waited for, once its sound was ended.
const LAST_WORDS_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// One turn that was said while the assistant thought.
struct KeptTurn {
    text: String,
    /// Its frames, for the summon check: each turn can be another person's.
    frames: Vec<AudioFrame>,
    /// Where it came from, noted when it began. Its rights follow from this.
    origin: SpeechOrigin,
    began_ms: u64,
    ended_ms: u64,
}

impl KeptTurn {
    /// Its sound, for the text of the request. As many frames as fit can be a part of it.
    fn spoken(&self) -> SpokenTurn {
        SpokenTurn {
            frames: self.frames.clone(),
            is_cut: self.frames.len() >= MAX_UTTERANCE_FRAMES,
            text: None,
            heard_text: self.text.clone(),
        }
    }

    fn speech(&self) -> KeptSpeech<'_> {
        KeptSpeech {
            frames: &self.frames,
            origin: self.origin,
        }
    }
}

/// A sentence that was being said when the push-to-talk key went down. Its sound ends at the
/// press, so it is apart from the words of the hold: anybody can have said it.
struct BeforePress {
    events: Stream<'static, SttEvent>,
    /// How long its text is waited for.
    wait: futures_timer::Delay,
    frames: Vec<AudioFrame>,
    origin: SpeechOrigin,
    began_ms: u64,
    pressed_ms: u64,
    /// The answer that was paused for it: words of that are the loudspeaker's.
    paused_reply: String,
    /// The hold it belongs to was cancelled: a later one has nothing to do with it.
    hold_cancelled: bool,
}

/// The next event of the sentence before a press: `None` when it ended or took too long.
/// Never ready without one.
async fn next_before_press(slot: &mut Option<BeforePress>) -> Option<SttEvent> {
    match slot {
        Some(before) => select_biased! {
            event = before.events.next().fuse() => event,
            () = (&mut before.wait).fuse() => None,
        },
        None => std::future::pending().await,
    }
}

/// A request that another recogniser writes down. The assistant is asked once its text is
/// there, and the loop goes on hearing until then.
struct Writing {
    /// The better text. `None` when there is none.
    text: BoxFuture<'static, Option<String>>,
    /// The request as the loop's own recogniser heard it.
    own_request: String,
    /// It was called with the wake phrase, which the better text has in front too.
    has_wake_phrase: bool,
}

/// The better text of a request, once it is there. Never ready without a request.
async fn next_written(slot: &mut Option<Writing>) -> Option<String> {
    match slot {
        Some(writing) => (&mut writing.text).await,
        None => std::future::pending().await,
    }
}

/// What was said while the assistant thought: the next requests, once the answer is over.
#[derive(Default)]
struct NextWords {
    /// The turns heard so far, oldest first.
    turns: VecDeque<KeptTurn>,
    /// Somebody is speaking since then. The answer waits until they are done.
    speaking_since_ms: Option<u64>,
    /// When its sound was ended before the recogniser gave its text.
    sound_ended_ms: Option<u64>,
    /// "Stop" was said while the request still waited for the cut answer before it.
    stop: bool,
}

struct Runner {
    config: VoiceLoop,
    outputs: mpsc::Sender<LoopOutput>,
    phase: LoopState,
    tracker: InterruptionTracker,
    /// What was said while the assistant thought, not answered yet.
    next_words: NextWords,
    /// Set while something waits for a person who speaks: over when they speak for too long
    /// or the microphone goes quiet. A clock, as no frames come then.
    person_wait: Option<futures_timer::Delay>,
    /// Where the speech being heard comes from, noted when it began.
    speech_origin: SpeechOrigin,
    /// The origin of each of the last microphone frames, noted as they came.
    frame_origins: VecDeque<SpeechOrigin>,
    /// The sentence that was being said at the press of the key, until its text is known.
    before_press: Option<BeforePress>,
    /// Words were heard in a paused voice, in a text that can still change. The final text
    /// decides; until then no silence makes the answer go on.
    interim_words: bool,
    /// Microphone frames since speech started and a short run-up, kept for a pause.
    buffer: Vec<AudioFrame>,
    stt_audio: Option<mpsc::UnboundedSender<AudioFrame>>,
    /// The longest speech was reached and the recogniser's sound ended: how long its text
    /// is still waited for.
    hand_over_wait: Option<futures_timer::Delay>,
    stt_events: Option<Stream<'static, SttEvent>>,
    /// The frames of the utterance being heard, for the summon check. Bounded
    /// while idle and while speaking; cleared wherever the recogniser is
    /// dropped or replaced and on every end of turn.
    utterance: UtteranceCapture,
    /// The stop listener: a second recogniser that hears every microphone
    /// frame while the device speaks, and only ever acts on the whole
    /// utterance "stop". Open while speaking and not paused.
    stop_audio: Option<mpsc::UnboundedSender<AudioFrame>>,
    stop_events: Option<Stream<'static, SttEvent>>,
    pieces: Option<Stream<'static, String>>,
    chunks: Option<Stream<'static, SpeechChunk>>,
    answer: Option<Answer>,
    /// The rule of the loop: every `StopSpeech` is paired with exactly one
    /// stop report from the device. While one is owed the loop takes no
    /// playback step: no resume, no cut finished, no next answer, no new
    /// `StopSpeech`. Never more than one is owed, as nothing new is spoken.
    stop_report_owed: bool,
    /// A false pause ended while the stop report was owed: the answer goes on
    /// once the report arrives.
    held_resume: bool,
    /// A cut answer that waits for the device's stop report.
    cut_pending: Option<Answer>,
    /// The interrupting request's text, ended before the cut was finished.
    held_request: Option<String>,
    /// The request whose text is still being written down. The loop thinks meanwhile.
    writing: Option<Writing>,
    timeline: RequestTimeline,
    /// When the interrupting request's speech started, heard while the voice
    /// was paused: it belongs to the next request's timeline.
    paused_speech_started_ms: Option<u64>,
    /// The push-to-talk key is held. The normal recogniser hears every frame until
    /// the release, in place of the stop listener and the interruption tracker.
    held: Option<Hold>,
    /// Set while an announcement is said: over when the device plays nothing more of it.
    announcement_wait: Option<futures_timer::Delay>,
    /// Set while a cut announcement waits for the stop report: over when none comes.
    stop_report_wait: Option<futures_timer::Delay>,
    /// Set by each microphone frame while the voice is paused: over when no more come, as
    /// the device closed its microphone. The silence that ends a false pause is not heard.
    frames_wait: Option<futures_timer::Delay>,
    /// When speech last ended without a stop being asked for. The device still reports its
    /// stop once it hears that the speech is over: a report that comes late would count for
    /// the announcement after it. `None` once it came.
    last_stop_expected_since_ms: Option<u64>,
}

/// Frames kept from before the gate notices speech over an answer: 200 ms at 20 ms a frame.
const PRE_ROLL_FRAMES: usize = 10;

/// The longest utterance kept for the summon check: 30 s at 20 ms a frame.
const MAX_UTTERANCE_FRAMES: usize = 1500;

/// The longest utterance kept for the summon check, as a time: 30 s.
pub const MAX_UTTERANCE: std::time::Duration = std::time::Duration::from_millis(
    MAX_UTTERANCE_FRAMES as u64 * heem_protocol::audio::FRAME_MS as u64,
);

/// The longest speech without a pause: 2 minutes, for a long story. What was heard is then
/// handed over as if the person had stopped, so nothing of it is lost.
const LONGEST_SPEECH_FRAMES: usize = 6000;

/// The longest speech without a pause, as a time: 2 minutes.
pub const LONGEST_SPEECH: std::time::Duration = std::time::Duration::from_millis(
    LONGEST_SPEECH_FRAMES as u64 * heem_protocol::audio::FRAME_MS as u64,
);

/// The frames of one utterance, kept for the summon check.
#[derive(Default)]
struct UtteranceCapture {
    /// The frames kept so far.
    frames: Vec<AudioFrame>,
    /// How many frames came since the speech started, kept or not.
    speech_frames: usize,
    /// The recogniser has reported speech.
    speech_started: bool,
    /// The speech is written down elsewhere while it is said.
    writing: Option<LiveWriting>,
}

impl UtteranceCapture {
    /// Keep a frame. Before speech only a short run-up is kept. After it the
    /// start is kept, as it holds the wake phrase, up to the longest utterance.
    fn push(&mut self, frame: AudioFrame) {
        if self.speech_started {
            self.speech_frames += 1;
            if self.frames.len() < MAX_UTTERANCE_FRAMES {
                if let Some(writing) = &self.writing {
                    writing.push(&frame);
                }
                self.frames.push(frame);
            } else {
                // Too long to be written down elsewhere.
                self.writing = None;
            }
            return;
        }
        if self.frames.len() >= crate::stt::PRE_ROLL_FRAMES {
            self.frames.remove(0);
        }
        self.frames.push(frame);
    }

    /// Speech began: the run-up is already bounded.
    fn speech_started(&mut self) {
        self.speech_started = true;
    }

    /// Hand over the frames and start again.
    fn take(&mut self) -> Vec<AudioFrame> {
        self.take_turn("").frames
    }

    /// Hand over the turn of this text, with a better text when that is on its way, and
    /// start again.
    fn take_turn(&mut self, heard_text: &str) -> SpokenTurn {
        let turn = SpokenTurn {
            is_cut: self.speech_frames > MAX_UTTERANCE_FRAMES,
            frames: std::mem::take(&mut self.frames),
            text: self.writing.take().map(LiveWriting::end),
            heard_text: heard_text.to_owned(),
        };
        self.clear();
        turn
    }

    /// Drop the frames and start again.
    fn clear(&mut self) {
        self.frames.clear();
        self.speech_started = false;
        self.speech_frames = 0;
        self.writing = None;
    }
}

/// The whole utterance is the stop word.
fn is_stop_word(text: &str) -> bool {
    text.trim_matches(|c: char| !c.is_alphanumeric())
        .eq_ignore_ascii_case("stop")
}

/// The text has the word "stop" in it.
fn has_stop_word(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("stop"))
}

/// The next item of a stream that may not be there. Never ready without one.
async fn next_of<T>(slot: &mut Option<Stream<'static, T>>) -> Option<T> {
    match slot {
        Some(stream) => stream.next().await,
        None => std::future::pending().await,
    }
}

/// The index of the clause the device is playing now.
fn playing_clause_index(answer: &Answer) -> usize {
    let played = answer.samples_played as usize;
    answer
        .spoken
        .iter()
        .position(|clause| played < clause.end)
        .unwrap_or(answer.clause_texts.len().saturating_sub(1))
}

/// The next input, unless the loop waits for the last text of a released key. Then it
/// is never ready, and the inputs wait in their queue, in order.
async fn next_input(
    inputs: &mut mpsc::Receiver<LoopInput>,
    waiting_for_release: bool,
) -> Option<LoopInput> {
    if waiting_for_release {
        std::future::pending().await
    } else {
        inputs.next().await
    }
}

/// Ready when the wait for the last text of a released key is over.
async fn release_wait_over(held: &mut Option<Hold>) {
    match held.as_mut().and_then(|hold| hold.release_wait.as_mut()) {
        Some(delay) => delay.await,
        None => std::future::pending().await,
    }
}

/// Ready when a wait is over: for the text of the longest speech, or for a device that
/// plays nothing more of an announcement. Never ready without one.
async fn wait_over(wait: &mut Option<futures_timer::Delay>) {
    match wait {
        Some(delay) => delay.await,
        None => std::future::pending().await,
    }
}

/// The next report, if the reports are still open. Never ready without one.
async fn next_report(
    reports: &mut Option<mpsc::UnboundedReceiver<LoopInput>>,
) -> Option<LoopInput> {
    match reports {
        Some(reports) => reports.next().await,
        None => std::future::pending().await,
    }
}

impl Runner {
    fn new(config: VoiceLoop, outputs: mpsc::Sender<LoopOutput>) -> Self {
        Self {
            outputs,
            phase: LoopState::Listening,
            tracker: InterruptionTracker::new(config.interruption),
            config,
            next_words: NextWords::default(),
            person_wait: None,
            speech_origin: SpeechOrigin::default(),
            frame_origins: VecDeque::new(),
            before_press: None,
            interim_words: false,
            buffer: Vec::new(),
            stt_audio: None,
            hand_over_wait: None,
            stt_events: None,
            utterance: UtteranceCapture::default(),
            stop_audio: None,
            stop_events: None,
            pieces: None,
            chunks: None,
            answer: None,
            stop_report_owed: false,
            held_resume: false,
            cut_pending: None,
            held_request: None,
            writing: None,
            timeline: RequestTimeline::new(),
            paused_speech_started_ms: None,
            held: None,
            announcement_wait: None,
            stop_report_wait: None,
            frames_wait: None,
            last_stop_expected_since_ms: None,
        }
    }

    async fn drive(
        &mut self,
        mut inputs: mpsc::Receiver<LoopInput>,
        reports: mpsc::UnboundedReceiver<LoopInput>,
    ) -> Flow {
        let mut reports = Some(reports);
        self.emit(LoopOutput::State(LoopState::Listening)).await?;
        self.open_stt().await;
        loop {
            // The answer's own streams come before the inputs, so what is
            // ready is handled before the next frame. The reports come
            // before the microphone. While the last text of a released key is
            // awaited the inputs wait; everything else goes on.
            let waiting_for_release = self
                .held
                .as_ref()
                .is_some_and(|hold| hold.release_wait.is_some());
            // The reports end only with the session: a closed one waits for no last text.
            if waiting_for_release && reports.is_none() {
                return self.on_closed().await;
            }
            let event = select_biased! {
                chunk = next_of(&mut self.chunks).fuse() => Event::Chunk(chunk),
                piece = next_of(&mut self.pieces).fuse() => Event::Piece(piece),
                before = next_before_press(&mut self.before_press).fuse() => Event::BeforePress(before),
                stt = next_of(&mut self.stt_events).fuse() => Event::Stt(stt),
                text = next_written(&mut self.writing).fuse() => Event::Written(text),
                stop = next_of(&mut self.stop_events).fuse() => Event::StopListener(stop),
                report = next_report(&mut reports).fuse() => Event::Report(report),
                () = release_wait_over(&mut self.held).fuse() => Event::ReleaseWaitOver,
                () = wait_over(&mut self.hand_over_wait).fuse() => Event::HandOverWaitOver,
                () = wait_over(&mut self.announcement_wait).fuse() => Event::AnnouncementStuck,
                () = wait_over(&mut self.stop_report_wait).fuse() => Event::StopReportMissing,
                () = wait_over(&mut self.frames_wait).fuse() => Event::FramesStopped,
                () = wait_over(&mut self.person_wait).fuse() => Event::PersonWaitOver,
                input = next_input(&mut inputs, waiting_for_release).fuse() => Event::Input(input),
            };
            match event {
                Event::Chunk(chunk) => self.on_chunk(chunk).await?,
                Event::Piece(piece) => self.on_piece(piece).await?,
                Event::Stt(stt) => self.on_stt(stt).await?,
                Event::Written(text) => self.on_written(text).await?,
                Event::StopListener(event) => self.on_stop_listener(event).await?,
                Event::ReleaseWaitOver => self.conclude_hold().await?,
                Event::HandOverWaitOver => self.give_up_hand_over().await?,
                Event::AnnouncementStuck => {
                    self.expect_last_stop_report();
                    self.drop_announcement().await?;
                }
                Event::StopReportMissing => self.on_stop_report_missing().await?,
                Event::FramesStopped => self.on_frames_stopped().await?,
                Event::PersonWaitOver => self.on_person_wait_over(),
                Event::BeforePress(event) => self.on_before_press(event).await?,
                Event::Report(Some(input)) | Event::Input(Some(input)) => {
                    if self.on_input(input).await? {
                        return self.on_closed().await;
                    }
                }
                // No more reports will come; the microphone goes on.
                Event::Report(None) => reports = None,
                Event::Input(None) => return self.on_closed().await,
            }
            self.finish_if_played().await?;
            self.answer_next_words_if_free().await?;
        }
    }

    /// Handle one input. Gives true when it was `Closed`.
    async fn on_input(&mut self, input: LoopInput) -> Result<bool, OutputsGone> {
        match input {
            LoopInput::Microphone(frame) => {
                let origin = self.config.summon_check.speech_origin();
                self.on_microphone(frame, origin).await?;
            }
            LoopInput::MicrophoneFrom(frame, origin) => self.on_microphone(frame, origin).await?,
            LoopInput::Played {
                position,
                playback_stopped,
            } => self.on_played(position, playback_stopped).await?,
            LoopInput::PushToTalk(PushToTalkChange::Pressed) => self.on_pressed().await?,
            LoopInput::PushToTalk(PushToTalkChange::Released) => self.on_released().await?,
            LoopInput::PushToTalk(PushToTalkChange::Cancelled) => self.on_cancelled().await?,
            LoopInput::WithdrawAnswer { request_id } => self.withdraw_answer(&request_id).await?,
            LoopInput::Announce => self.announce().await?,
            LoopInput::Closed => return Ok(true),
        }
        Ok(false)
    }

    async fn emit(&mut self, output: LoopOutput) -> Flow {
        self.outputs.send(output).await.map_err(|_| OutputsGone)
    }

    fn mark(&mut self, step: TimelineStep) {
        self.timeline.push(step, self.config.clock.monotonic_ms());
    }

    fn mark_once(&mut self, step: TimelineStep) {
        if !self.timeline.contains(step) {
            self.mark(step);
        }
    }

    async fn set_phase(&mut self, phase: LoopState) -> Flow {
        if self.phase != phase {
            self.phase = phase;
            self.emit(LoopOutput::State(phase)).await?;
            if phase == LoopState::Speaking {
                self.open_stop_listener().await;
            }
        }
        Ok(())
    }

    /// A fresh stop listener. Whatever was open is dropped. While the key is held the
    /// normal recogniser listens in its place, so none is opened.
    async fn open_stop_listener(&mut self) {
        if self.held.is_some() {
            return;
        }
        let (audio_tx, audio_rx) = mpsc::unbounded();
        let settings = self.config.stt_settings.clone();
        self.stop_events = self
            .config
            .stt
            .transcribe(settings, boxed(audio_rx))
            .await
            .ok();
        self.stop_audio = Some(audio_tx);
    }

    fn close_stop_listener(&mut self) {
        self.stop_audio = None;
        self.stop_events = None;
    }

    /// The stop listener ended a turn. Only a lone stop word acts.
    async fn on_stop_listener(&mut self, event: Option<SttEvent>) -> Flow {
        let Some(event) = event else {
            self.stop_events = None;
            return Ok(());
        };
        let SttEvent::EndOfTurn { text } = event else {
            return Ok(());
        };
        if self.phase != LoopState::Speaking
            || self.tracker.is_paused()
            || !is_stop_word(&text)
            || self.playing_clause_says_stop()
        {
            return Ok(());
        }
        self.stop_word().await
    }

    /// The clause the device is playing now: the echo rule. The device's
    /// words must not stop itself when the clause says "stop" (decision 723).
    fn playing_clause_says_stop(&self) -> bool {
        let Some(answer) = &self.answer else {
            return false;
        };
        answer
            .clause_texts
            .get(playing_clause_index(answer))
            .is_some_and(|text| has_stop_word(text))
    }

    /// The person said "stop" over the answer: it is cut at once, the way an
    /// interruption cuts it, and the loop listens again. The word is not a
    /// request.
    async fn stop_word(&mut self) -> Flow {
        // The stop listener keeps no sound, so nobody is known to have said it.
        self.drop_words_before_stop(&[]).await;
        self.close_stop_listener();
        if !self.stop_report_owed {
            self.emit(LoopOutput::StopSpeech).await?;
            self.stop_report_owed = true;
        }
        self.stop_answer().await
    }

    /// Somebody said "stop" while the assistant thought. As over a spoken answer, anybody
    /// may: the request is dropped. What a tool already did stays done.
    async fn stop_thinking(&mut self, said: &[AudioFrame]) -> Flow {
        self.drop_words_before_stop(said).await;
        if let Some(writing) = self.writing.take() {
            // No better text is waited for. The request starts, and is stopped, so that the
            // assistant knows of it and of its end.
            self.ask(writing.own_request).await?;
            if self.phase != LoopState::Thinking {
                return Ok(());
            }
        }
        if self.held_request.is_some() {
            // The request starts, and is stopped, once the answer before it is cut.
            self.next_words.stop = true;
            return Ok(());
        }
        self.stop_answer().await
    }

    /// End the answer after a "stop". What other people said meanwhile is asked next.
    async fn stop_answer(&mut self) -> Flow {
        if self.next_words.turns.is_empty() {
            self.config.summon_check.on_stop_word().await;
        } else {
            self.config.summon_check.on_next_words_waiting().await;
        }
        self.interrupt().await?;
        self.open_stt().await;
        Ok(())
    }

    /// "Stop" also drops what was kept, but not what other known people said.
    async fn drop_words_before_stop(&mut self, said: &[AudioFrame]) {
        let turns = std::mem::take(&mut self.next_words).turns;
        if turns.is_empty() {
            return;
        }
        let kept: Vec<KeptSpeech<'_>> = turns.iter().map(KeptTurn::speech).collect();
        let stop = KeptSpeech {
            frames: said,
            origin: self.speech_origin,
        };
        let stays = self.config.summon_check.kept_after_stop(stop, &kept).await;
        self.next_words.turns = turns
            .into_iter()
            .zip(stays)
            .filter_map(|(turn, stays)| stays.then_some(turn))
            .collect();
    }

    /// Cut the answer of this request, whether it is still thought about, spoken or
    /// paused. Dropping its text stops the work behind it.
    async fn withdraw_answer(&mut self, request_id: &str) -> Flow {
        if self.answer.is_none() || self.timeline.request_id.as_deref() != Some(request_id) {
            return Ok(());
        }
        self.next_words = NextWords::default();
        self.close_stop_listener();
        // A paused voice is stopped already, and owes no second stop report.
        if self.phase == LoopState::Speaking && !self.tracker.is_paused() && !self.stop_report_owed
        {
            self.emit(LoopOutput::StopSpeech).await?;
            self.stop_report_owed = true;
        }
        self.interrupt().await?;
        // A held key's recogniser goes on.
        if self.held.is_none() {
            self.open_stt().await;
        }
        Ok(())
    }

    /// Say what the assistant has ready, when the loop does nothing else.
    async fn announce(&mut self) -> Flow {
        let free = self.phase == LoopState::Listening
            && self.held.is_none()
            && self.answer.is_none()
            && self.cut_pending.is_none()
            && !self.stop_report_owed
            && !self.awaits_last_stop_report()
            && !self.utterance.speech_started;
        if !free {
            self.config
                .assistant
                .finish_announcement(AnnouncementEnd::Busy)
                .await;
            return Ok(());
        }
        let Some(start) = self.config.assistant.start_announcement().await else {
            return Ok(());
        };
        self.stt_audio = None;
        self.stt_events = None;
        self.utterance.clear();
        // The device is not told that something is thought about: nobody asked anything.
        self.phase = LoopState::Thinking;
        // One made for a person who was recognised by voice can be withdrawn.
        self.timeline.request_id = start.request_id.clone();
        if !self.speak_start(start, true).await {
            self.config
                .assistant
                .finish_announcement(AnnouncementEnd::NotSpoken)
                .await;
            self.phase = LoopState::Listening;
            self.open_stt().await;
            return Ok(());
        }
        self.announcement_wait = Some(futures_timer::Delay::new(ANNOUNCEMENT_WAIT));
        Ok(())
    }

    /// The speech is over with no stop asked for: the device's report of it follows.
    fn expect_last_stop_report(&mut self) {
        self.last_stop_expected_since_ms = Some(self.config.clock.monotonic_ms());
    }

    /// Whether the device may still report the stop of what was spoken last. Not for ever:
    /// a report can get lost.
    fn awaits_last_stop_report(&self) -> bool {
        let now = self.config.clock.monotonic_ms();
        self.last_stop_expected_since_ms
            .is_some_and(|since| now < since.saturating_add(LAST_STOP_REPORT_WAIT_MS))
    }

    /// Whether what is said now is an announcement.
    fn is_announcing(&self) -> bool {
        self.answer
            .as_ref()
            .is_some_and(|answer| answer.announcement)
    }

    /// The device does not play the announcement, or no longer: it is over.
    async fn drop_announcement(&mut self) -> Flow {
        if !self.is_announcing() {
            self.announcement_wait = None;
            return Ok(());
        }
        self.close_stop_listener();
        self.interrupt().await?;
        if self.held.is_none() {
            self.open_stt().await;
        }
        Ok(())
    }

    fn send_to_stop_listener(&self, frame: AudioFrame) {
        if let Some(audio) = &self.stop_audio {
            // A closed listener has nothing more to hear.
            let _ = audio.unbounded_send(frame);
        }
    }

    /// The longest speech gave no text, because it had no words or because the recogniser
    /// hangs: the device listens afresh.
    async fn give_up_hand_over(&mut self) -> Flow {
        self.hand_over_wait = None;
        if self.held.is_some() || self.stt_audio.is_some() {
            return Ok(());
        }
        match self.phase {
            LoopState::Listening => {
                self.next_words.speaking_since_ms = None;
                self.config.summon_check.on_turn_without_words().await;
                self.open_stt().await;
                Ok(())
            }
            LoopState::Thinking => {
                self.next_words_heard(None).await?;
                self.send_speech().await
            }
            // Speech over a paused voice that gave no text: the answer goes on.
            LoopState::Speaking => {
                self.frames_wait = None;
                match self.tracker.frames_stopped() {
                    Some(_) => self.resume().await,
                    None => Ok(()),
                }
            }
        }
    }

    /// The recogniser that hears the person while the assistant thinks gave a turn, or
    /// `None` when it ended. The caller speaks an answer that waited for the person.
    async fn next_words_heard(&mut self, text: Option<String>) -> Flow {
        self.hand_over_wait = None;
        self.person_wait = None;
        let frames = self.utterance.take();
        match text {
            Some(text) if is_stop_word(&text) => return self.stop_thinking(&frames).await,
            Some(text) if !text.trim().is_empty() => self.keep_turn(text.trim(), frames),
            Some(_) => {}
            None => self.stt_events = None,
        }
        self.next_words.sound_ended_ms = None;
        self.next_words.speaking_since_ms = None;
        Ok(())
    }

    /// Keep the turn that was just heard as a next request.
    fn keep_turn(&mut self, text: &str, frames: Vec<AudioFrame>) {
        let now = self.config.clock.monotonic_ms();
        let ended_ms = self.next_words.sound_ended_ms.take().unwrap_or(now);
        self.keep(KeptTurn {
            text: text.to_owned(),
            frames,
            origin: self.speech_origin,
            began_ms: self.next_words.speaking_since_ms.unwrap_or(now),
            ended_ms,
        });
    }

    /// Where the speech that is reported now came from. The report comes a moment after the
    /// first sound, so it is the oldest origin of the last frames: speech that may have
    /// begun before a call or a refusal counts as said before it.
    fn origin_of_speech(&self, frames_back: usize) -> SpeechOrigin {
        let from = self.frame_origins.len().saturating_sub(frames_back);
        match self.frame_origins.get(from) {
            Some(origin) => *origin,
            None => self.config.summon_check.speech_origin(),
        }
    }

    /// The sentence that was being said at the press has its text: it waits with the hold,
    /// or with the other kept turns once the hold is over.
    async fn on_before_press(&mut self, event: Option<SttEvent>) -> Flow {
        let text = match event {
            Some(SttEvent::EndOfTurn { text }) => text,
            Some(_) => return Ok(()),
            None => String::new(),
        };
        let Some(before) = self.before_press.take() else {
            return Ok(());
        };
        let text = text.trim();
        let is_echo = is_from_reply(text, &before.paused_reply);
        if !text.is_empty() && !is_stop_word(text) && !is_echo {
            let turn = KeptTurn {
                text: text.to_owned(),
                frames: before.frames,
                origin: before.origin,
                began_ms: before.began_ms,
                ended_ms: before.pressed_ms,
            };
            match &mut self.held {
                Some(hold) if !before.hold_cancelled => hold.before_press = Some(turn),
                _ => self.keep(turn),
            }
        }
        // The released key waited for this text.
        if self.held.as_ref().is_some_and(|hold| hold.is_heard) {
            return self.conclude_hold().await;
        }
        Ok(())
    }

    /// Keep a turn. What no longer fits is dropped, the oldest first, and the timeline says
    /// so.
    fn keep(&mut self, turn: KeptTurn) {
        self.next_words.turns.push_back(turn);
        while self.next_words.turns.len() > MOST_KEPT_TURNS {
            self.drop_oldest_kept_turn();
        }
    }

    fn drop_oldest_kept_turn(&mut self) {
        if self.next_words.turns.pop_front().is_some() {
            self.mark(TimelineStep::KeptTurnDropped);
        }
    }

    /// Drop the kept turns that were said too long ago to answer.
    fn drop_old_kept_turns(&mut self) {
        while self
            .next_words
            .turns
            .front()
            .is_some_and(|turn| self.is_too_old(turn))
        {
            self.drop_oldest_kept_turn();
        }
    }

    /// Whether a kept turn was said too long ago to answer.
    fn is_too_old(&self, turn: &KeptTurn) -> bool {
        let now = self.config.clock.monotonic_ms();
        now > turn.ended_ms.saturating_add(KEPT_TURN_AGE_MS)
    }

    /// An event of the recogniser while the assistant thinks. The answer goes on, and what
    /// is said is kept as the next request.
    async fn on_stt_thinking(&mut self, event: Option<SttEvent>) -> Flow {
        match event {
            None => self.next_words_heard(None).await,
            Some(SttEvent::EndOfTurn { text }) => self.next_words_heard(Some(text)).await,
            Some(SttEvent::SpeechStarted) => {
                let now = self.config.clock.monotonic_ms();
                self.next_words.speaking_since_ms.get_or_insert(now);
                self.speech_origin = self.origin_of_speech(REPORT_DELAY_FRAMES);
                self.utterance.speech_started();
                self.wait_for_person();
                Ok(())
            }
            Some(_) => Ok(()),
        }
    }

    /// Handle what the recogniser has ready while the assistant thinks. Called before that
    /// recogniser is dropped or handed on, so nothing it already heard is lost.
    async fn hear_ready_words(&mut self) -> Flow {
        while self.phase == LoopState::Thinking
            && self.held.is_none()
            && let Some(event) = next_of(&mut self.stt_events).now_or_never()
        {
            self.on_stt_thinking(event).await?;
        }
        Ok(())
    }

    /// While an answer or a kept turn waits for somebody who speaks, wait for the next
    /// frame, and an answer not longer than for the longest wait.
    fn wait_for_person(&mut self) {
        self.person_wait = self.is_person_waited_for().then(|| {
            let mut wait_ms = QUIET_MICROPHONE_MS;
            if let (Some(since), LoopState::Thinking) =
                (self.next_words.speaking_since_ms, self.phase)
            {
                let spoken_ms = self.config.clock.monotonic_ms().saturating_sub(since);
                wait_ms = wait_ms.min(PERSON_WAIT_MS.saturating_sub(spoken_ms));
            }
            futures_timer::Delay::new(std::time::Duration::from_millis(wait_ms))
        });
    }

    /// Somebody speaks into an open recogniser, and an answer or a kept turn waits for the end.
    fn is_person_waited_for(&self) -> bool {
        self.held.is_none()
            && self.phase != LoopState::Speaking
            && self.stt_audio.is_some()
            && (self.next_words.speaking_since_ms.is_some()
                || !self.next_words.turns.is_empty() && self.utterance.speech_started)
    }

    /// The person speaks for too long, or is not heard any more. The recogniser gives the
    /// text of what it has when its sound ends, and that is waited for only shortly.
    fn on_person_wait_over(&mut self) {
        self.person_wait = None;
        if self.is_person_waited_for() {
            self.stt_audio = None;
            self.next_words.sound_ended_ms = Some(self.config.clock.monotonic_ms());
            self.hand_over_wait = Some(futures_timer::Delay::new(LAST_WORDS_WAIT));
        }
    }

    /// Something was said while the assistant thought, or is being said now.
    fn has_next_words(&self) -> bool {
        self.next_words.speaking_since_ms.is_some() || !self.next_words.turns.is_empty()
    }

    /// The answer is over: what was said while the assistant thought is the next request.
    /// Not before the device has reported the end of that answer, which would count for the
    /// next one, and not while somebody speaks, whose words belong to it.
    async fn answer_next_words_if_free(&mut self) -> Flow {
        let free = self.phase == LoopState::Listening
            && !self.next_words.turns.is_empty()
            && self.next_words.speaking_since_ms.is_none()
            && !self.utterance.speech_started
            && self.held.is_none()
            && self.answer.is_none()
            && self.cut_pending.is_none()
            && !self.stop_report_owed
            && !self.awaits_last_stop_report();
        if !free {
            return Ok(());
        }
        // Only turns of one known speaker are one request. The rest waits for its own turn.
        let turns = &self.next_words.turns;
        let mut together = 1;
        if turns.len() > 1 {
            let kept: Vec<KeptSpeech<'_>> = turns.iter().map(KeptTurn::speech).collect();
            together = self
                .config
                .summon_check
                .kept_turns_together(&kept)
                .await
                .clamp(1, kept.len());
        }
        // The age is checked after the match, which takes a moment too. When all of this
        // request is dropped, that stays on the timeline of the next one.
        self.timeline = RequestTimeline::new();
        let kept_before = self.next_words.turns.len();
        self.drop_old_kept_turns();
        let dropped = kept_before - self.next_words.turns.len();
        let together = together.saturating_sub(dropped);
        let Some(first) = self.next_words.turns.front().filter(|_| together > 0) else {
            return Ok(());
        };
        let origin = first.origin;
        let mut texts = Vec::new();
        let mut utterance: Vec<AudioFrame> = Vec::new();
        let mut spoken = Vec::new();
        self.timeline = RequestTimeline::new();
        for turn in self.next_words.turns.drain(..together) {
            spoken.push(turn.spoken());
            if texts.is_empty() {
                self.timeline
                    .push(TimelineStep::SpeechStarted, turn.began_ms);
            }
            texts.push(turn.text);
            let room = MAX_UTTERANCE_FRAMES.saturating_sub(utterance.len());
            utterance.extend(turn.frames.into_iter().take(room));
        }
        for _ in 0..dropped {
            self.mark(TimelineStep::KeptTurnDropped);
        }
        let speech = KeptSpeech {
            frames: &utterance,
            origin,
        };
        let heard_text = texts.join(" ");
        let verdict = self
            .config
            .summon_check
            .check_kept(&heard_text, speech)
            .await;
        self.follow_verdict(verdict, &heard_text, spoken).await
    }

    /// A fresh speech recogniser stream. Whatever was open is dropped.
    async fn open_stt(&mut self) {
        self.hand_over_wait = None;
        let (audio_tx, audio_rx) = mpsc::unbounded();
        let settings = self.config.stt_settings.clone();
        self.utterance.clear();
        self.stt_events = self
            .config
            .stt
            .transcribe(settings, boxed(audio_rx))
            .await
            .ok();
        self.stt_audio = Some(audio_tx);
    }

    fn send_to_stt(&mut self, frame: AudioFrame) {
        let (Some(audio), Some(_)) = (&self.stt_audio, &self.stt_events) else {
            return;
        };
        self.utterance.push(frame.clone());
        // A closed recogniser has nothing more to hear.
        let _ = audio.unbounded_send(frame);
    }

    async fn on_microphone(&mut self, frame: AudioFrame, origin: SpeechOrigin) -> Flow {
        if self.frame_origins.len() >= ORIGIN_FRAMES {
            self.frame_origins.pop_front();
        }
        self.frame_origins.push_back(origin);
        // While the key is held every frame goes to the recogniser, in any phase: no
        // gate, tracker, buffer or stop listener.
        if let Some(hold) = &mut self.held {
            hold.frames_since_reply += 1;
            self.send_to_stt(frame);
            return Ok(());
        }
        match self.phase {
            LoopState::Listening => {
                self.send_to_stt(frame);
                if self.utterance.speech_frames >= LONGEST_SPEECH_FRAMES && self.stt_audio.is_some()
                {
                    // The recogniser gives the text of what it has when its sound ends.
                    self.stt_audio = None;
                    self.hand_over_wait = Some(futures_timer::Delay::new(RELEASE_WAIT));
                }
                self.wait_for_person();
            }
            LoopState::Thinking if self.is_announcing() => {}
            // What is said now is the next request.
            LoopState::Thinking => {
                if self.stt_audio.is_none() && self.stt_events.is_none() {
                    self.open_stt().await;
                }
                self.send_to_stt(frame);
                self.wait_for_person();
            }
            // People who talk in the room do not cut an announcement, only "stop" does.
            LoopState::Speaking if self.is_announcing() => self.send_to_stop_listener(frame),
            LoopState::Speaking => {
                let was_paused = self.tracker.is_paused();
                let is_speech = self.config.gate.is_speech(&frame.samples);
                if !was_paused {
                    self.send_to_stop_listener(frame.clone());
                }
                // The frame is kept first: the one that triggers the pause
                // belongs to the speech the new recogniser must hear.
                if was_paused {
                    self.send_to_stt(frame);
                    if self.utterance.speech_frames >= LONGEST_SPEECH_FRAMES
                        && self.stt_audio.is_some()
                    {
                        self.stt_audio = None;
                        self.hand_over_wait = Some(futures_timer::Delay::new(RELEASE_WAIT));
                    }
                } else {
                    self.buffer.push(frame);
                }
                let event = if was_paused && self.interim_words {
                    None
                } else {
                    self.tracker.push_frame(is_speech)
                };
                if !was_paused && event.is_none() && !self.tracker.is_counting() {
                    // A short run-up is kept: the gate notices speech a moment late.
                    let extra = self.buffer.len().saturating_sub(PRE_ROLL_FRAMES);
                    self.buffer.drain(..extra);
                }
                match event {
                    Some(InterruptionEvent::Pause) => self.pause().await?,
                    Some(InterruptionEvent::Resume) => self.resume().await?,
                    _ => {}
                }
                self.wait_for_frames();
            }
        }
        Ok(())
    }

    /// While the voice is paused, wait for the next frame as long as for the silence that
    /// ends a false pause.
    fn wait_for_frames(&mut self) {
        self.frames_wait = self.tracker.is_paused().then(|| {
            let silence_ms = self.config.interruption.false_interruption_silence_ms;
            futures_timer::Delay::new(std::time::Duration::from_millis(silence_ms.into()))
        });
    }

    /// The microphone closed while the voice was paused, for a lock or for another
    /// application that records: with no words heard, the answer goes on now and not when
    /// the microphone opens again. A held key keeps it paused until the hold is over.
    async fn on_frames_stopped(&mut self) -> Flow {
        if self.held.is_some() {
            self.wait_for_frames();
            return Ok(());
        }
        if self.interim_words && self.stt_audio.is_some() {
            // Words were heard: the end of the sound gives their final text, which decides.
            self.stt_audio = None;
            self.wait_for_frames();
            return Ok(());
        }
        self.frames_wait = None;
        if self.tracker.frames_stopped().is_some() {
            self.resume().await?;
        }
        Ok(())
    }

    async fn on_played(&mut self, position: PlaybackPosition, playback_stopped: bool) -> Flow {
        // Only one answer is playing or was playing: a cut one waits, and no
        // answer starts while it does.
        if playback_stopped {
            return self.on_stop_report(position).await;
        }
        if let Some(answer) = &mut self.cut_pending {
            answer.samples_played = answer.samples_played.max(position.samples_played);
            return Ok(());
        }
        let Some(answer) = &mut self.answer else {
            return Ok(());
        };
        let plays_on = position.samples_played > answer.samples_played;
        answer.samples_played = answer.samples_played.max(position.samples_played);
        if plays_on && answer.announcement {
            self.announcement_wait = Some(futures_timer::Delay::new(ANNOUNCEMENT_WAIT));
        }
        if position.samples_played > 0 {
            self.mark_once(TimelineStep::FirstSoundPlayed);
        }
        Ok(())
    }

    /// The device's one report after it stopped: the final truth about what
    /// was played. A report nobody is owed is the end of an answer that
    /// played on its own: it counts for the playing answer only.
    async fn on_stop_report(&mut self, position: PlaybackPosition) -> Flow {
        if !self.stop_report_owed {
            return self.on_unasked_stop_report(position).await;
        }
        self.stop_report_owed = false;
        self.stop_report_wait = None;
        if let Some(mut answer) = self.cut_pending.take() {
            answer.samples_played = position.samples_played;
            self.finish_cut(answer).await;
            let Some(request_text) = self.held_request.take() else {
                return Ok(());
            };
            self.begin_answer(request_text).await?;
            if std::mem::take(&mut self.next_words.stop) && self.phase == LoopState::Thinking {
                return self.stop_answer().await;
            }
            return Ok(());
        }
        if let Some(answer) = &mut self.answer {
            answer.samples_played = position.samples_played;
        }
        if self.held_resume {
            self.held_resume = false;
            return self.carry_out_resume().await;
        }
        Ok(())
    }

    /// The device never said that it stopped a cut announcement: the last place it reported
    /// counts. Its report may still come, and is then not taken for that of the next one.
    async fn on_stop_report_missing(&mut self) -> Flow {
        self.stop_report_wait = None;
        let Some(cut) = &self.cut_pending else {
            return Ok(());
        };
        let position = PlaybackPosition {
            samples_played: cut.samples_played,
            output_delay_ms: 0,
        };
        self.expect_last_stop_report();
        self.on_stop_report(position).await
    }

    /// The device reported a stop that was not asked for. It only updates the
    /// played place of the answer that is playing; the answer completes through
    /// the usual check. With no answer playing (or one that has sent nothing
    /// yet) the report is late and is ignored.
    async fn on_unasked_stop_report(&mut self, position: PlaybackPosition) -> Flow {
        self.last_stop_expected_since_ms = None;
        // A pause leaves the voice stopped on purpose.
        if self.tracker.is_paused() {
            return Ok(());
        }
        let Some(answer) = &mut self.answer else {
            return Ok(());
        };
        if answer.sent == 0 {
            return Ok(());
        }
        answer.samples_played = answer.samples_played.max(position.samples_played);
        // The device was told to do something else, such as to listen for a call that
        // began: an announcement gives way.
        let sent_samples = (answer.sent * SPEECH_FRAME_SAMPLES) as u64;
        if answer.announcement && answer.samples_played < sent_samples {
            return self.drop_announcement().await;
        }
        Ok(())
    }

    async fn pause(&mut self) -> Flow {
        // A pause that comes while the stop report is owed (a held resume was
        // overtaken) stops nothing new: the voice is already stopped.
        if !self.stop_report_owed {
            self.emit(LoopOutput::StopSpeech).await?;
            self.stop_report_owed = true;
        }
        self.held_resume = false;
        self.interim_words = false;
        // The normal recogniser takes over.
        self.close_stop_listener();
        self.mark(TimelineStep::Paused);
        // A new recogniser hears the speech from its first frame.
        self.open_stt().await;
        // The buffer is speech already: all of it is kept for the summon check, which may
        // match the voice that said the wake word at its start.
        self.utterance.speech_started();
        for frame in std::mem::take(&mut self.buffer) {
            self.send_to_stt(frame);
        }
        Ok(())
    }

    async fn resume(&mut self) -> Flow {
        self.stt_audio = None;
        self.stt_events = None;
        self.hand_over_wait = None;
        self.interim_words = false;
        self.utterance.clear();
        self.paused_speech_started_ms = None;
        self.mark(TimelineStep::Resumed);
        if self.stop_report_owed {
            // The answer goes on from where the stop report says.
            self.held_resume = true;
            return Ok(());
        }
        self.carry_out_resume().await
    }

    /// Speak on from the played place, now that it is final.
    async fn carry_out_resume(&mut self) -> Flow {
        if let Some(answer) = &mut self.answer {
            let played_frames = (answer.samples_played as usize) / SPEECH_FRAME_SAMPLES;
            answer.sent = played_frames.min(answer.frames.len());
        }
        self.emit(LoopOutput::State(LoopState::Speaking)).await?;
        self.open_stop_listener().await;
        self.send_speech().await
    }

    /// Send the frames that are ready, unless the voice is paused. An answer that has not
    /// begun waits for a person who is speaking.
    async fn send_speech(&mut self) -> Flow {
        if self.answer.as_ref().is_some_and(|it| !it.frames.is_empty()) {
            self.hear_ready_words().await?;
        }
        let waits_for_person =
            self.phase == LoopState::Thinking && self.next_words.speaking_since_ms.is_some();
        if self.tracker.is_paused() || self.stop_report_owed || waits_for_person {
            return Ok(());
        }
        // A withdrawal that still waits in the reports counts already.
        let has_ready_sound = self
            .answer
            .as_ref()
            .is_some_and(|answer| answer.sent < answer.frames.len());
        if has_ready_sound
            && let Some(request_id) = self.timeline.request_id.clone()
            && !self.config.assistant.may_be_said(&request_id)
        {
            return self.withdraw_answer(&request_id).await;
        }
        let Some(answer) = &mut self.answer else {
            return Ok(());
        };
        let ready: Vec<AudioFrame> = answer.frames[answer.sent..].to_vec();
        answer.sent += ready.len();
        if ready.is_empty() {
            return Ok(());
        }
        let clauses = std::mem::take(&mut answer.unsent_clauses);
        if self.phase == LoopState::Thinking && self.held.is_none() {
            // The stop listener and the tracker hear the person from here on.
            self.stt_audio = None;
            self.stt_events = None;
            self.hand_over_wait = None;
            self.buffer = self.utterance.take();
        }
        for clause in clauses {
            self.emit(clause).await?;
        }
        self.set_phase(LoopState::Speaking).await?;
        self.mark_once(TimelineStep::FirstSoundSent);
        for frame in ready {
            self.emit(LoopOutput::Speech(frame)).await?;
        }
        Ok(())
    }

    async fn on_stt(&mut self, event: Option<SttEvent>) -> Flow {
        if self.held.is_some() {
            return self.on_stt_held(event).await;
        }
        if self.phase == LoopState::Thinking {
            self.on_stt_thinking(event).await?;
            return self.send_speech().await;
        }
        let Some(event) = event else {
            self.stt_events = None;
            self.utterance.clear();
            self.next_words.speaking_since_ms = None;
            // Its sound was ended after the longest speech, and it had no words to give.
            return self.give_up_hand_over().await;
        };
        let words = match &event {
            SttEvent::Interim { text }
            | SttEvent::EarlyEndOfTurn { text }
            | SttEvent::EndOfTurn { text } => {
                if self.tracker.is_paused() && self.is_echo_of_answer(text) {
                    // The loudspeaker was heard, not the person: the answer goes on.
                    if matches!(event, SttEvent::EndOfTurn { .. })
                        && self.tracker.frames_stopped().is_some()
                    {
                        self.frames_wait = None;
                        return self.resume().await;
                    }
                    return Ok(());
                }
                !text.trim().is_empty()
            }
            _ => false,
        };
        // A text that can still change cuts nothing: one misheard word in it would.
        if matches!(event, SttEvent::EndOfTurn { .. }) {
            self.interim_words = false;
            if words && self.tracker.confirm().is_some() {
                self.interrupt().await?;
            }
        } else if words && self.tracker.is_paused() {
            self.interim_words = true;
        }
        match event {
            SttEvent::SpeechStarted if self.tracker.is_paused() => {
                // It was counted for a while before the pause.
                self.speech_origin = self.origin_of_speech(ORIGIN_FRAMES);
                let now = self.config.clock.monotonic_ms();
                self.paused_speech_started_ms.get_or_insert(now);
                self.utterance.speech_started();
            }
            SttEvent::SpeechStarted => {
                self.speech_origin = self.origin_of_speech(REPORT_DELAY_FRAMES);
                self.utterance.speech_started();
                self.mark_once(TimelineStep::SpeechStarted);
                if self.config.summon_check.is_spoken_to() {
                    self.write_while_said();
                }
                self.config.summon_check.on_speech_started().await;
            }
            SttEvent::EndOfTurn { .. } if self.phase == LoopState::Listening && !words => {
                self.next_words.speaking_since_ms = None;
                self.utterance.clear();
                self.config.summon_check.on_turn_without_words().await;
            }
            SttEvent::EndOfTurn { .. } if self.phase != LoopState::Listening => {
                self.utterance.clear();
            }
            SttEvent::EndOfTurn { text } if self.phase == LoopState::Listening && words => {
                let text = text.trim();
                let turn = self.utterance.take_turn(text);
                if is_stop_word(text) {
                    self.drop_words_before_stop(&turn.frames).await;
                }
                if self.has_next_words() && !is_stop_word(text) {
                    // What was said while the assistant thought comes before these words.
                    self.keep_turn(text, turn.frames);
                    self.next_words.speaking_since_ms = None;
                } else {
                    let speech = KeptSpeech {
                        frames: &turn.frames,
                        origin: self.speech_origin,
                    };
                    let verdict = self.config.summon_check.check_said(text, speech).await;
                    self.follow_verdict(verdict, text, vec![turn]).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Have the speech that just began written down while it is said, when another recogniser
    /// writes the requests down.
    fn write_while_said(&mut self) {
        if let Some(writer) = &self.config.request_writer {
            let language = &self.config.stt_settings.language;
            let so_far = &self.utterance.frames;
            self.utterance.writing = Some(LiveWriting::begin(writer.as_ref(), language, so_far));
        }
    }

    /// The other recogniser is done with the request, or gave up: the assistant is asked.
    async fn on_written(&mut self, text: Option<String>) -> Flow {
        let Some(writing) = self.writing.take() else {
            return Ok(());
        };
        let request = match text {
            Some(text) if writing.has_wake_phrase => self.config.summon_check.request_in(&text),
            Some(text) => text,
            None => String::new(),
        };
        self.ask(if request.trim().is_empty() {
            writing.own_request
        } else {
            request
        })
        .await
    }

    /// What a person said in these turns is a request, or overheard.
    async fn follow_verdict(
        &mut self,
        verdict: SummonVerdict,
        heard_text: &str,
        turns: Vec<SpokenTurn>,
    ) -> Flow {
        match verdict {
            SummonVerdict::ForAssistant { request_text } => {
                self.mark(TimelineStep::SpeechStopped);
                if self.config.summon_check.is_answered()
                    && let Some(writer) = &self.config.request_writer
                {
                    let language = &self.config.stt_settings.language;
                    self.writing = Some(Writing {
                        text: text_of(writer.as_ref(), language, turns),
                        has_wake_phrase: request_text != heard_text,
                        own_request: request_text,
                    });
                    // The person sees at once that they were heard.
                    return self.think().await;
                }
                self.start_answer(request_text).await
            }
            SummonVerdict::NotForAssistant => {
                // Overheard: nothing is shown. A fresh recogniser and a fresh timeline wait
                // for the next turn.
                self.timeline = RequestTimeline::new();
                self.open_stt().await;
                Ok(())
            }
        }
    }

    /// Whether the text is the sound of the answer from the loudspeaker, heard over it: words
    /// of the clause that plays or of the one before it.
    fn is_echo_of_answer(&self, text: &str) -> bool {
        let Some(answer) = &self.answer else {
            return false;
        };
        let playing = playing_clause_index(answer);
        let reply = answer
            .clause_texts
            .get(playing.saturating_sub(1)..=playing)
            .unwrap_or_default()
            .join(" ");
        is_from_reply(text, &reply)
    }

    /// The person's words cut the answer. The recogniser goes on as the next request.
    async fn interrupt(&mut self) -> Flow {
        self.mark(TimelineStep::Interrupted);
        self.held_resume = false;
        match self.cancel_answer() {
            // The device has not sent its stop report yet: wait for it.
            Some(answer) if self.stop_report_owed => {
                // Others wait for the end of an announcement, so it does not wait for ever
                // for a device that reports nothing.
                if answer.announcement {
                    self.stop_report_wait = Some(futures_timer::Delay::new(STOP_REPORT_WAIT));
                }
                self.cut_pending = Some(answer);
            }
            Some(answer) => self.finish_cut(answer).await,
            None => {
                self.config
                    .assistant
                    .finish(AnswerOutcome::Interrupted {
                        heard_text: String::new(),
                    })
                    .await;
            }
        }
        let speech_started_ms = self.paused_speech_started_ms.take();
        self.end_request(false).await?;
        // The old timeline is out: the interrupting request starts its own.
        if let Some(at_ms) = speech_started_ms {
            self.timeline.push(TimelineStep::SpeechStarted, at_ms);
        }
        Ok(())
    }

    /// Stop the answer at once: its streams are dropped, which cancels it.
    fn cancel_answer(&mut self) -> Option<Answer> {
        self.pieces = None;
        self.chunks = None;
        let mut answer = self.answer.take()?;
        answer.clauses = None;
        Some(answer)
    }

    /// Tell the assistant what was heard of a cut answer.
    async fn finish_cut(&mut self, answer: Answer) {
        if answer.announcement {
            let end = if answer.samples_played > 0 {
                AnnouncementEnd::Cut
            } else {
                AnnouncementEnd::NotSpoken
            };
            drop(answer);
            self.config.assistant.finish_announcement(end).await;
            return;
        }
        let heard_text = answer.heard_text();
        drop(answer);
        self.config
            .assistant
            .finish(AnswerOutcome::Interrupted { heard_text })
            .await;
    }

    /// End a cut answer that waited for the device's last position, with the
    /// last position known. Only on close: otherwise the stop report ends it.
    async fn flush_cut_pending(&mut self) {
        if let Some(answer) = self.cut_pending.take() {
            self.finish_cut(answer).await;
        }
    }

    async fn start_answer(&mut self, request_text: String) -> Flow {
        self.show_request(&request_text).await?;
        self.think().await?;
        self.begin_when_free(request_text).await
    }

    /// Ask the assistant a request that was written down while the loop thought.
    async fn ask(&mut self, request_text: String) -> Flow {
        self.show_request(&request_text).await?;
        self.begin_when_free(request_text).await
    }

    /// The person sees what they said.
    async fn show_request(&mut self, request_text: &str) -> Flow {
        self.emit(LoopOutput::Heard {
            text: request_text.to_owned(),
            done: true,
        })
        .await
    }

    /// A request was heard: what is said from here on is the next one.
    async fn think(&mut self) -> Flow {
        self.set_phase(LoopState::Thinking).await?;
        // The recogniser stays open: it may hear the person already, who goes on talking.
        // One whose sound has ended is replaced at the next frame.
        self.hand_over_wait = None;
        if self.stt_audio.is_none() {
            self.stt_events = None;
        }
        self.utterance.clear();
        Ok(())
    }

    /// A cut answer is finished first: the next answer waits for it.
    async fn begin_when_free(&mut self, request_text: String) -> Flow {
        if self.cut_pending.is_some() {
            self.held_request = Some(request_text);
            return Ok(());
        }
        self.begin_answer(request_text).await
    }

    async fn begin_answer(&mut self, request_text: String) -> Flow {
        self.mark(TimelineStep::AssistantAsked);
        let Ok(start) = self.config.assistant.answer(request_text).await else {
            self.timeline.request_id = self.config.assistant.take_unanswered_request();
            return self.end_request(true).await;
        };
        // Before speech starts: the timeline can end right there.
        self.timeline.request_id = start.request_id.clone();
        if !self.speak_start(start, false).await {
            // The answer's text is dropped by now, which stops the work behind it. The
            // assistant hears of the end: it waits for the answer to be spoken.
            self.tell_of_next_words().await;
            self.config.assistant.finish(AnswerOutcome::NotSpoken).await;
            return self.end_request(true).await;
        }
        Ok(())
    }

    /// Give the text of an answer or an announcement to the voice. `false` when the voice
    /// does not start.
    async fn speak_start(&mut self, start: AnswerStart, announcement: bool) -> bool {
        let (clauses_tx, clauses_rx) = mpsc::unbounded();
        let Ok(chunks) = self.config.tts.speak(start.voice, boxed(clauses_rx)).await else {
            return false;
        };
        self.pieces = Some(start.pieces);
        self.chunks = Some(chunks);
        self.tracker = InterruptionTracker::new(self.config.interruption);
        self.buffer.clear();
        self.answer = Some(Answer::new(clauses_tx, announcement));
        true
    }

    async fn on_piece(&mut self, piece: Option<String>) -> Flow {
        let Some(answer) = &mut self.answer else {
            return Ok(());
        };
        let Some(piece) = piece else {
            self.pieces = None;
            let rest = answer.splitter.finish();
            self.send_clauses(rest.into_iter().collect());
            // No more clauses: the voice ends once it has spoken these.
            if let Some(answer) = &mut self.answer {
                answer.clauses = None;
            }
            if self.is_announcing() {
                return Ok(());
            }
            return self
                .emit(LoopOutput::AnswerText {
                    append: String::new(),
                    done: true,
                })
                .await;
        };
        answer.answer_text.push_str(&piece);
        let clauses = answer.splitter.push(&piece);
        self.mark_once(TimelineStep::AssistantFirstText);
        self.send_clauses(clauses);
        // An announcement is no line of the conversation: the device shows it itself.
        if self.is_announcing() {
            return Ok(());
        }
        self.emit(LoopOutput::AnswerText {
            append: piece,
            done: false,
        })
        .await
    }

    fn send_clauses(&mut self, clauses: Vec<Clause>) {
        if clauses.is_empty() {
            return;
        }
        self.mark_once(TimelineStep::VoiceAsked);
        let Some(answer) = &mut self.answer else {
            return;
        };
        for clause in clauses {
            answer.clause_texts.push(clause.text.clone());
            if let Some(sender) = &answer.clauses {
                // A closed voice stream has nothing more to speak.
                let _ = sender.unbounded_send(clause);
            }
        }
    }

    async fn on_chunk(&mut self, chunk: Option<SpeechChunk>) -> Flow {
        let Some(chunk) = chunk else {
            self.chunks = None;
            return Ok(());
        };
        let Some(answer) = &mut self.answer else {
            return Ok(());
        };
        let has_audio = !chunk.frames.is_empty();
        let start = answer.spoken.last().map_or(0, |clause| clause.end);
        let is_first_sound = has_audio && answer.frames.len() * SPEECH_FRAME_SAMPLES == start;
        let started = if !is_first_sound {
            None
        } else if answer.announcement {
            // It has no captions. One without words takes those of the answer before away.
            (start == 0).then(String::new)
        } else {
            answer.clause_texts.get(answer.spoken.len()).cloned()
        };
        answer.frames.extend(chunk.frames);
        if chunk.last {
            let end = answer.frames.len() * SPEECH_FRAME_SAMPLES;
            answer.spoken.push(SpokenClause {
                start,
                end,
                timings: chunk.timings,
            });
        }
        if has_audio {
            self.mark_once(TimelineStep::VoiceFirstAudio);
        }
        if let (Some(text), Some(answer)) = (started, &mut self.answer) {
            let start_sample = start as u64;
            answer
                .unsent_clauses
                .push(LoopOutput::SpeechClause { text, start_sample });
        }
        self.send_speech().await
    }

    /// The answer is done and all of it has been played.
    async fn finish_if_played(&mut self) -> Flow {
        let Some(answer) = &self.answer else {
            return Ok(());
        };
        let generated = self.pieces.is_none() && self.chunks.is_none();
        if self.tracker.is_paused() || self.stop_report_owed || !answer.is_played_out(generated) {
            return Ok(());
        }
        self.complete().await
    }

    async fn complete(&mut self) -> Flow {
        // The answer's streams are dropped before the assistant hears of it.
        let answer = self.cancel_answer();
        if answer.as_ref().is_some_and(|answer| answer.sent > 0) {
            self.expect_last_stop_report();
        }
        // A held key may still hear the end of this reply's sound.
        if let (Some(hold), Some(answer)) = (&mut self.held, &answer) {
            hold.ended_reply_text = answer
                .clause_texts
                .get(hold.first_clause..)
                .unwrap_or_default()
                .join(" ");
            hold.frames_since_reply = 0;
        }
        if let Some(answer) = answer.as_ref().filter(|answer| answer.announcement) {
            let end = if answer.frames.is_empty() {
                AnnouncementEnd::NotSpoken
            } else {
                AnnouncementEnd::Spoken
            };
            self.config.assistant.finish_announcement(end).await;
            return self.end_request(true).await;
        }
        let answer_text = answer
            .map(|answer| answer.completed_text())
            .unwrap_or_default();
        self.mark(TimelineStep::Finished);
        self.tell_of_next_words().await;
        self.config
            .assistant
            .finish(AnswerOutcome::Completed { answer_text })
            .await;
        self.end_request(true).await
    }

    /// The answer ends and more was said already: the device listens for it, with no wake
    /// word. Called before the assistant hears of the end.
    async fn tell_of_next_words(&mut self) {
        self.drop_old_kept_turns();
        if self.held.is_none() && self.has_next_words() {
            self.config.summon_check.on_next_words_waiting().await;
        }
    }

    /// Hand out the timeline and go back to listening.
    async fn end_request(&mut self, open_new_stt: bool) -> Flow {
        // Somebody is in the middle of a sentence: the recogniser that hears it goes on.
        let hears_person = self.phase == LoopState::Thinking
            && self.next_words.speaking_since_ms.is_some()
            && self.stt_events.is_some();
        self.answer = None;
        self.pieces = None;
        self.chunks = None;
        self.close_stop_listener();
        self.tracker = InterruptionTracker::new(self.config.interruption);
        self.buffer.clear();
        let timeline = std::mem::take(&mut self.timeline);
        // An announcement is no request: it leaves no timeline.
        if self.announcement_wait.take().is_none() {
            self.emit(LoopOutput::RequestFinished(timeline)).await?;
        }
        if self.held.is_some() {
            // The held key's recogniser goes on, and the device now listens for it. The
            // summoner knows first: the state that follows says where the device is.
            self.config
                .summon_check
                .on_push_to_talk_listening(self.cut_pending.is_some())
                .await;
            return self.set_phase(LoopState::Listening).await;
        }
        self.set_phase(LoopState::Listening).await?;
        if open_new_stt && !hears_person {
            self.next_words.speaking_since_ms = None;
            self.open_stt().await;
        }
        Ok(())
    }

    /// Whether the text is the reply's own sound, heard again through the microphone.
    /// Only a held key tells: while an answer speaks, against the clauses played since
    /// the press; with no answer, against the one that ended during the hold.
    fn is_own_sound(&self, text: &str) -> bool {
        let Some(hold) = &self.held else {
            return false;
        };
        match &self.answer {
            Some(answer) if self.phase == LoopState::Speaking => {
                let playing = playing_clause_index(answer);
                let reply = answer
                    .clause_texts
                    .get(hold.first_clause..=playing)
                    .unwrap_or_default()
                    .join(" ");
                is_from_reply(text, &reply)
            }
            Some(_) => false,
            None => is_from_reply(text, &hold.ended_reply_text),
        }
    }

    /// The key went down: the normal recogniser is opened afresh and hears every frame
    /// until the release. The press cuts nothing; the first words do.
    async fn on_pressed(&mut self) -> Flow {
        // What was said before the press is not the hold's, and is not lost.
        self.hear_ready_words().await?;
        self.send_speech().await?;
        if self.held.is_some() || !self.config.summon_check.on_push_to_talk_pressed().await {
            return Ok(());
        }
        self.close_stop_listener();
        // A reply that is already paused stays paused.
        if !self.tracker.is_paused() {
            self.buffer.clear();
            self.tracker = InterruptionTracker::new(self.config.interruption);
        }
        // Somebody may be in the middle of a sentence: while the assistant thinks, or over
        // an answer that is paused for them.
        let now = self.config.clock.monotonic_ms();
        let talks_over = self.phase == LoopState::Speaking
            && self.tracker.is_paused()
            && self.utterance.speech_started;
        let paused_since = self.paused_speech_started_ms.take();
        let mid_sentence_since = self
            .next_words
            .speaking_since_ms
            .take()
            .or(talks_over.then(|| paused_since.unwrap_or(now)));
        let paused_reply = match &self.answer {
            Some(answer) if talks_over => answer.clause_texts.join(" "),
            _ => String::new(),
        };
        if self.phase == LoopState::Listening {
            self.timeline = RequestTimeline::new();
        }
        let first_clause = match (&self.answer, self.phase) {
            (Some(answer), LoopState::Speaking) => playing_clause_index(answer),
            _ => 0,
        };
        self.held = Some(Hold {
            texts: Vec::new(),
            utterance: Vec::new(),
            turns: Vec::new(),
            first_clause,
            ended_reply_text: String::new(),
            frames_since_reply: 0,
            release_wait: None,
            before_press: None,
            is_heard: false,
        });
        self.interim_words = false;
        self.person_wait = None;
        // It need not be who presses: the sentence ends here, and the hold is heard by a
        // recogniser of its own.
        if let Some(began_ms) = mid_sentence_since
            && let Some(events) = self.stt_events.take()
        {
            self.stt_audio = None;
            if self.before_press.is_some() {
                // One of a cancelled hold still waits for its text, which gives way.
                self.mark(TimelineStep::KeptTurnDropped);
            }
            self.before_press = Some(BeforePress {
                events,
                wait: futures_timer::Delay::new(LAST_WORDS_WAIT),
                frames: self.utterance.take(),
                origin: self.speech_origin,
                began_ms,
                pressed_ms: now,
                paused_reply,
                hold_cancelled: false,
            });
        }
        self.open_stt().await;
        self.tell_listening().await?;
        // An answer that waited for somebody to finish speaking goes on.
        self.send_speech().await
    }

    /// Have the device told where it is after the key moved the summoner. It goes the way
    /// of the speech, so it never overtakes frames that are still on their way. A reply
    /// that plays, or is thought about, goes on: then nothing is said.
    async fn tell_listening(&mut self) -> Flow {
        if self.phase == LoopState::Listening {
            self.emit(LoopOutput::State(LoopState::Listening)).await?;
        }
        Ok(())
    }

    /// The key was let go: closing the recogniser's audio ends its turn, and the last
    /// text is awaited, for a while, before the request is checked.
    async fn on_released(&mut self) -> Flow {
        if self.held.is_none() {
            return Ok(());
        }
        self.stt_audio = None;
        if self.stt_events.is_none() {
            return self.conclude_hold().await;
        }
        if let Some(hold) = &mut self.held {
            hold.release_wait = Some(futures_timer::Delay::new(RELEASE_WAIT));
        }
        Ok(())
    }

    /// The microphone closed for another reason: what was said is dropped.
    async fn on_cancelled(&mut self) -> Flow {
        let Some(hold) = self.held.take() else {
            return Ok(());
        };
        if let Some(before) = hold.before_press {
            self.keep(before);
        }
        if let Some(before) = &mut self.before_press {
            before.hold_cancelled = true;
        }
        self.end_hold_without_request(true).await
    }

    /// An event of the recogniser while the key is held. The turns of the hold are
    /// kept, and nothing is checked until the release.
    async fn on_stt_held(&mut self, event: Option<SttEvent>) -> Flow {
        let Some(event) = event else {
            self.stt_events = None;
            // The released key waited for the last text.
            if self
                .held
                .as_ref()
                .is_some_and(|hold| hold.release_wait.is_some())
            {
                return self.conclude_hold().await;
            }
            return Ok(());
        };
        let words = match &event {
            SttEvent::Interim { text }
            | SttEvent::EarlyEndOfTurn { text }
            | SttEvent::EndOfTurn { text } => !text.trim().is_empty() && !self.is_own_sound(text),
            _ => false,
        };
        if words && self.phase != LoopState::Listening {
            self.cut_answer_for_hold().await?;
        }
        match event {
            SttEvent::SpeechStarted => {
                self.utterance.speech_started();
                // The key says that it is for the assistant. Over an answer it can also be
                // the loudspeaker that is heard.
                if self.phase == LoopState::Listening {
                    self.write_while_said();
                    if let Some(hold) = &mut self.held
                        && hold.frames_since_reply > REPLY_TAIL_FRAMES
                    {
                        hold.ended_reply_text.clear();
                    }
                    self.mark_once(TimelineStep::SpeechStarted);
                } else {
                    let now = self.config.clock.monotonic_ms();
                    self.paused_speech_started_ms.get_or_insert(now);
                }
            }
            SttEvent::EndOfTurn { text } if words => {
                let turn = self.utterance.take_turn(text.trim());
                if let Some(hold) = &mut self.held {
                    hold.texts.push(text.trim().to_owned());
                    let room = MAX_UTTERANCE_FRAMES.saturating_sub(hold.utterance.len());
                    let frames = turn.frames.iter().take(room).cloned();
                    hold.utterance.extend(frames);
                    hold.turns.push(turn);
                }
            }
            SttEvent::EndOfTurn { .. } => {
                self.utterance.clear();
                if self.phase != LoopState::Listening {
                    self.paused_speech_started_ms = None;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Words were heard over the answer or the thinking while the key is held: the
    /// answer is cut, or the request being worked on is replaced.
    async fn cut_answer_for_hold(&mut self) -> Flow {
        // Before the cut, so the summoner listens when the answer's end arrives.
        self.config
            .summon_check
            .on_push_to_talk_listening(true)
            .await;
        // The held request replaces what was said before it, and the timeline says so.
        while !self.next_words.turns.is_empty() {
            self.drop_oldest_kept_turn();
        }
        self.next_words = NextWords::default();
        let was_writing = self.writing.take().is_some();
        if self.held_request.take().is_some() || was_writing && self.cut_pending.is_some() {
            // The answer cut earlier still waits for its stop report, which ends it.
            return self.end_request(false).await;
        }
        if self.phase == LoopState::Speaking && !self.tracker.is_paused() && !self.stop_report_owed
        {
            self.emit(LoopOutput::StopSpeech).await?;
            self.stop_report_owed = true;
        }
        self.interrupt().await
    }

    /// The hold is over and its last text is in: what was said is the request.
    async fn conclude_hold(&mut self) -> Flow {
        // The sentence from before the press belongs to this hold: its text comes first, and
        // no other press is handled until then. It has a shorter wait of its own.
        let waits_for_it = self
            .before_press
            .as_ref()
            .is_some_and(|before| !before.hold_cancelled);
        if waits_for_it && let Some(hold) = &mut self.held {
            hold.is_heard = true;
            hold.release_wait = Some(futures_timer::Delay::new(RELEASE_WAIT));
            return Ok(());
        }
        let Some(mut hold) = self.held.take() else {
            return Ok(());
        };
        if hold.texts.is_empty() {
            if let Some(before) = hold.before_press {
                self.keep(before);
            }
            return self.end_hold_without_request(false).await;
        }
        // Turns that were kept before the hold can be another person's: they wait on.
        let mut request = hold.texts.join(" ");
        let summon_check = self.config.summon_check.clone();
        summon_check
            .on_push_to_talk_listening(self.cut_pending.is_some())
            .await;
        // So can the sentence at the press. When its voice is the hold's, the two are one
        // request, with the rights of that voice and not of the key.
        let mut one_voice = None;
        if let Some(mut before) = hold.before_press.take() {
            let of_hold = KeptSpeech {
                frames: &hold.utterance,
                origin: before.origin,
            };
            let both = [before.speech(), of_hold];
            let is_one_voice = summon_check.kept_turns_together(&both).await == both.len();
            if self.is_too_old(&before) {
                self.mark(TimelineStep::KeptTurnDropped);
            } else if is_one_voice {
                hold.turns.insert(0, before.spoken());
                request = format!("{} {request}", before.text);
                let room = MAX_UTTERANCE_FRAMES.saturating_sub(before.frames.len());
                let rest = std::mem::take(&mut hold.utterance);
                before.frames.extend(rest.into_iter().take(room));
                one_voice = Some(before);
            } else {
                self.keep(before);
            }
        }
        let verdict = match &one_voice {
            Some(turn) => summon_check.check_kept(&request, turn.speech()).await,
            None => summon_check.check(&request, &hold.utterance).await,
        };
        summon_check.on_push_to_talk_ended(false).await;
        if let Some(at_ms) = self.paused_speech_started_ms.take()
            && !self.timeline.contains(TimelineStep::SpeechStarted)
        {
            self.timeline.push(TimelineStep::SpeechStarted, at_ms);
        }
        match verdict {
            verdict @ SummonVerdict::ForAssistant { .. } => {
                self.follow_verdict(verdict, &request, hold.turns).await
            }
            SummonVerdict::NotForAssistant => {
                // A lone "stop": nothing is shown, and a fresh recogniser waits.
                self.timeline = RequestTimeline::new();
                self.open_stt().await;
                self.tell_listening().await
            }
        }
    }

    /// A hold that gave no request: the loop goes back to what it did before the press.
    async fn end_hold_without_request(&mut self, cancelled: bool) -> Flow {
        self.stt_audio = None;
        self.stt_events = None;
        self.utterance.clear();
        self.paused_speech_started_ms = None;
        self.config
            .summon_check
            .on_push_to_talk_ended(cancelled)
            .await;
        match self.phase {
            LoopState::Listening => {
                self.timeline = RequestTimeline::new();
                self.open_stt().await;
                self.tell_listening().await?;
            }
            LoopState::Thinking => {}
            LoopState::Speaking => {
                let was_paused = self.tracker.is_paused();
                self.tracker = InterruptionTracker::new(self.config.interruption);
                if was_paused {
                    self.resume().await?;
                } else if !self.held_resume {
                    // A held resume opens the stop listener when it is carried out.
                    self.open_stop_listener().await;
                }
            }
        }
        Ok(())
    }

    async fn on_closed(&mut self) -> Flow {
        // A held request never starts, nor one that is still being written down.
        self.held_request = None;
        self.writing = None;
        self.flush_cut_pending().await;
        let Some(answer) = &self.answer else {
            return Ok(());
        };
        let generated = self.pieces.is_none() && self.chunks.is_none();
        if answer.is_played_out(generated) {
            return self.complete().await;
        }
        // Closed before the end: only what was heard counts.
        self.mark(TimelineStep::Interrupted);
        if let Some(answer) = self.cancel_answer() {
            self.finish_cut(answer).await;
        }
        self.end_request(false).await
    }
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    #[test]
    fn utterance_capture_is_bounded_and_take_resets() {
        let mut capture = UtteranceCapture::default();
        for _ in 0..(crate::stt::PRE_ROLL_FRAMES * 3) {
            capture.push(AudioFrame::silence());
        }
        assert_eq!(capture.frames.len(), crate::stt::PRE_ROLL_FRAMES);

        capture.speech_started();
        for _ in 0..(MAX_UTTERANCE_FRAMES + 50) {
            capture.push(AudioFrame::silence());
        }
        assert_eq!(capture.frames.len(), MAX_UTTERANCE_FRAMES);

        let taken = capture.take();
        assert_eq!(taken.len(), MAX_UTTERANCE_FRAMES);
        assert!(capture.frames.is_empty());
        assert!(!capture.speech_started);
    }
}
