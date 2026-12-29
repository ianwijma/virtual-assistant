//! What the core in the browser does with the speech of the server. The page's
//! speaker is an audio worklet, which plays what it gets and says how much was
//! heard. Plain logic, with no browser in it.

use heem_bridge::playback::{Command, PlaybackMachine};
use heem_bridge::spoken_loudness::SpokenLoudness;
use heem_protocol::audio::SPEECH_FRAME_SAMPLES;
use heem_protocol::voice::{DeviceState, Played, SpeechLoudness};

/// Counts what the speaker plays between two stops. What is heard of an older
/// round comes too late to count.
pub type Round = u32;

/// What has to be done, in this order.
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    /// Hand this frame to the speaker.
    Play(Vec<u8>),
    /// The speaker drops what it holds. It counts from zero again, in this round.
    StartRound(Round),
    /// Tell the page how loud the speech is, for the figure's mouth.
    Loudness(SpeechLoudness),
    /// Tell the server and the page how much was heard.
    Played(Played),
}

pub struct SpeechPlayer {
    machine: PlaybackMachine,
    loudness: SpokenLoudness,
    round: Round,
    has_speaker: bool,
    /// Samples heard since the last stop.
    heard: u64,
    /// The part of `heard` from before this round: the page got another speaker.
    heard_before_round: u64,
}

impl SpeechPlayer {
    pub fn new() -> Self {
        Self {
            machine: PlaybackMachine::new(),
            loudness: SpokenLoudness::default(),
            round: 0,
            has_speaker: false,
            heard: 0,
            heard_before_round: 0,
        }
    }

    /// The page has a speaker now, or it is gone. Speech without one counts as
    /// heard, so that the conversation goes on in words.
    pub fn set_speaker(&mut self, has_speaker: bool) -> Vec<Output> {
        self.has_speaker = has_speaker;
        // What the speaker before it still held is not played any more.
        let mut outputs = self.hear_all();
        if has_speaker {
            self.heard_before_round = self.heard;
            outputs.push(self.start_round());
        }
        outputs
    }

    /// A binary message of the server: one frame of speech.
    pub fn on_frame(&mut self, bytes: Vec<u8>) -> Vec<Output> {
        if bytes.len() != SPEECH_FRAME_SAMPLES * 2 {
            return Vec::new();
        }
        self.machine.on_audio(SPEECH_FRAME_SAMPLES);
        self.loudness.written(
            bytes
                .as_chunks()
                .0
                .iter()
                .map(|sample| i16::from_le_bytes(*sample)),
        );
        if self.has_speaker {
            return vec![Output::Play(bytes)];
        }
        self.hear_all()
    }

    /// The server told the state of this device.
    pub fn on_state(&mut self, state: DeviceState) -> Vec<Output> {
        let commands = self.machine.on_server_state(state);
        self.carry_out(commands)
    }

    /// The speaker played this many samples in this round.
    pub fn on_heard(&mut self, round: Round, samples: u64) -> Vec<Output> {
        if round != self.round || !self.has_speaker {
            return Vec::new();
        }
        self.heard = self.heard_before_round + samples;
        self.tick()
    }

    /// The connection ended, and the answer with it.
    pub fn on_session_ended(&mut self) -> Vec<Output> {
        let commands = self.machine.on_session_ended();
        self.carry_out(commands)
    }

    fn hear_all(&mut self) -> Vec<Output> {
        self.heard = self.loudness.written_samples();
        self.tick()
    }

    fn tick(&mut self) -> Vec<Output> {
        let commands = self.machine.on_tick(self.heard);
        self.carry_out(commands)
    }

    fn start_round(&mut self) -> Output {
        self.round = self.round.wrapping_add(1);
        Output::StartRound(self.round)
    }

    /// Gives how much was heard until now.
    fn stop_speaker(&mut self, outputs: &mut Vec<Output>) -> u64 {
        if self.has_speaker {
            outputs.push(self.start_round());
        }
        self.loudness.reset();
        self.heard_before_round = 0;
        std::mem::take(&mut self.heard)
    }

    fn carry_out(&mut self, commands: Vec<Command>) -> Vec<Output> {
        let mut outputs = Vec::new();
        for command in commands {
            match command {
                // `on_frame` hands the frame over.
                Command::Play => {}
                Command::StopSpeakerAndAck { held } => {
                    let heard = self.stop_speaker(&mut outputs);
                    let samples_played = self.machine.on_stopped(heard, held);
                    outputs.push(played(samples_played, true));
                }
                Command::StopSpeaker => {
                    self.stop_speaker(&mut outputs);
                }
                Command::Report { samples_played, .. } => {
                    let heard = samples_played.saturating_sub(self.machine.carried());
                    outputs.push(Output::Loudness(self.loudness.ahead(heard, samples_played)));
                    outputs.push(played(samples_played, false));
                }
            }
        }
        outputs
    }
}

fn played(samples_played: u64, playback_stopped: bool) -> Output {
    Output::Played(Played {
        samples_played,
        output_delay_ms: 0,
        playback_stopped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: u64 = SPEECH_FRAME_SAMPLES as u64;

    fn frame() -> Vec<u8> {
        vec![1; SPEECH_FRAME_SAMPLES * 2]
    }

    /// Without the loudness, which has tests of its own.
    fn without_loudness(outputs: Vec<Output>) -> Vec<Output> {
        outputs
            .into_iter()
            .filter(|output| !matches!(output, Output::Loudness(_)))
            .collect()
    }

    fn with_speaker() -> SpeechPlayer {
        let mut player = SpeechPlayer::new();
        assert_eq!(player.set_speaker(true), [Output::StartRound(1)]);
        player
    }

    #[test]
    fn an_answer_is_played_reported_and_heard_to_its_end() {
        let mut player = with_speaker();
        player.on_state(DeviceState::Speaking);
        for _ in 0..2 {
            assert_eq!(player.on_frame(frame()), [Output::Play(frame())]);
        }
        let reported = |outputs| without_loudness(outputs);
        assert_eq!(reported(player.on_heard(1, FRAME)), [played(FRAME, false)]);
        let end = 2 * FRAME;
        assert_eq!(reported(player.on_heard(1, end)), [played(end, false)]);
        assert_eq!(
            player.on_state(DeviceState::Idle),
            [Output::StartRound(2), played(end, true)]
        );
    }

    #[test]
    fn what_an_older_round_still_reports_does_not_count() {
        let mut player = with_speaker();
        player.on_frame(frame());
        player.on_frame(frame());
        player.on_heard(1, FRAME);
        // Talked over: the stop names what was heard, without asking the speaker.
        assert_eq!(
            player.on_state(DeviceState::Listening),
            [Output::StartRound(2), played(FRAME, true)]
        );
        assert!(player.on_heard(1, 2 * FRAME).is_empty());

        // It goes on where it was, and counts on.
        player.on_state(DeviceState::Speaking);
        player.on_frame(frame());
        assert_eq!(
            without_loudness(player.on_heard(2, FRAME)),
            [played(2 * FRAME, false)]
        );
    }

    #[test]
    fn without_a_speaker_the_speech_counts_as_heard() {
        let mut player = SpeechPlayer::new();
        assert_eq!(
            without_loudness(player.on_frame(frame())),
            [played(FRAME, false)]
        );
        assert_eq!(
            player.on_state(DeviceState::Idle),
            [played(FRAME, true)],
            "the server hears the end"
        );
    }

    #[test]
    fn a_speaker_that_goes_away_or_is_replaced_keeps_the_count() {
        let mut player = with_speaker();
        player.on_frame(frame());
        player.on_frame(frame());
        player.on_heard(1, FRAME);
        assert_eq!(
            without_loudness(player.set_speaker(false)),
            [played(2 * FRAME, false)]
        );
        assert_eq!(player.set_speaker(true), [Output::StartRound(2)]);
        player.on_frame(frame());
        assert_eq!(
            without_loudness(player.on_heard(2, FRAME)),
            [played(3 * FRAME, false)]
        );

        // Replaced while it still held a frame.
        player.on_frame(frame());
        assert_eq!(
            without_loudness(player.set_speaker(true)),
            [played(4 * FRAME, false), Output::StartRound(3)]
        );
    }

    #[test]
    fn the_end_of_the_connection_drops_the_speech_without_a_report() {
        let mut player = with_speaker();
        player.on_frame(frame());
        assert_eq!(player.on_session_ended(), [Output::StartRound(2)]);
        assert!(player.on_heard(2, 0).is_empty());
    }
}
