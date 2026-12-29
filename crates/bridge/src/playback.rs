//! What the device does with the speech it is sent, as one state machine. The
//! desktop client and the web app both use it.
//!
//! The machine has no IO, no clock and no speaker. It takes events and gives
//! back commands; the voice loop carries the commands out. It knows how much
//! of the current answer was heard, so the server can be told where an
//! interrupted answer stopped.
//!
//! ```text
//!  Idle --audio--> Playing --all heard (tick)--> Drained --audio--> Playing
//!  Playing/Drained --state other than Speaking--> (stop, ack) --> Held or Idle
//!  Held --Speaking--> Drained        Held --other state--> Idle
//! ```
//!
//! * `Idle`: no answer.
//! * `Playing`: an answer whose received audio is not all heard yet.
//! * `Drained`: an answer whose received audio is all heard. The server may
//!   still send more of it. Its stop is not yet acknowledged.
//! * `Held`: the answer's stop was acknowledged while the server said
//!   `Listening`. A talk-over pause, a stop and the natural end of an answer
//!   look the same from here. A `Speaking` resumes it.
//!
//! A `Listening` while `Drained` is either the natural end of the answer or a
//! stop asked for in a gap between clauses. The protocol does not tell them
//! apart (the server sends `Listening` for a stop, in `session.rs`). Skipping
//! the acknowledgement would hang the server: it owes one stop report for
//! every stop and starts nothing until it gets it. So it is acknowledged
//! once. That cannot reach the next answer: a next answer needs a whole new
//! request, heard from microphone frames recorded after this `Listening`
//! arrived, and those are sent after the acknowledgement. The server's own
//! guard (an unasked report is ignored while the answer has sent nothing)
//! covers the time before the next answer's first frame. A second
//! acknowledgement (`Held` and `Listening`) is never sent.

use heem_protocol::audio::SPEECH_FRAME_SAMPLES;
use heem_protocol::voice::DeviceState;

/// Ticks between two progress reports while playing: 100 ms.
const TICKS_PER_REPORT: u32 = 5;

/// Where the answer stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Playing,
    Drained,
    Held,
}

/// What the voice loop must do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Hand the frame that just arrived to the speaker.
    Play,
    /// Stop the speaker, then send the stop report built from the position
    /// the stop returned (`on_stopped`). `held`: the answer may resume.
    StopSpeakerAndAck { held: bool },
    /// Stop the speaker. Nothing is reported.
    StopSpeaker,
    /// Report how far the speech was heard. A report that must be kept is
    /// never dropped or merged away; the others may be merged.
    Report {
        samples_played: u64,
        must_keep: bool,
    },
}

/// The state machine of the speech being played.
pub struct PlaybackMachine {
    phase: Phase,
    /// Samples of this answer heard before the speaker was last stopped.
    carried: u64,
    /// Samples handed to the speaker since it was last stopped.
    received: u64,
    ticks_since_report: u32,
    /// Speech came after silence, and nothing of it is reported yet. The first
    /// report does not wait: the figure's mouth starts with it.
    sound_starts: bool,
    /// The speaker's position in the last report.
    reported: u64,
}

impl Default for PlaybackMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaybackMachine {
    pub fn new() -> Self {
        Self {
            phase: Phase::Idle,
            carried: 0,
            received: 0,
            ticks_since_report: 0,
            sound_starts: false,
            reported: 0,
        }
    }

    /// Samples of this answer heard before the speaker was last stopped: the
    /// place in the answer where the speaker's own count is zero.
    pub fn carried(&self) -> u64 {
        self.carried
    }

    /// A frame of speech arrived: play it.
    pub fn on_audio(&mut self, samples: usize) -> Vec<Command> {
        if self.phase == Phase::Idle {
            self.carried = 0;
        }
        if self.phase != Phase::Playing {
            self.sound_starts = true;
        }
        self.received += samples as u64;
        self.phase = Phase::Playing;
        vec![Command::Play]
    }

    /// The speaker could not play a frame that `on_audio` counted.
    pub fn on_play_failed(&mut self, samples: usize) {
        self.received = self.received.saturating_sub(samples as u64);
    }

    /// The server told the device its state.
    pub fn on_server_state(&mut self, state: DeviceState) -> Vec<Command> {
        match (self.phase, state) {
            (Phase::Held, DeviceState::Speaking) => {
                // Resumed: nothing is played yet. Active again, so a later
                // stop is acknowledged.
                self.phase = Phase::Drained;
                self.ticks_since_report = 0;
                Vec::new()
            }
            (_, DeviceState::Speaking) => Vec::new(),
            (Phase::Playing | Phase::Drained, state) => {
                vec![Command::StopSpeakerAndAck {
                    held: state == DeviceState::Listening,
                }]
            }
            (Phase::Held, DeviceState::Listening) => Vec::new(),
            (Phase::Held, _) => {
                self.carried = 0;
                self.phase = Phase::Idle;
                Vec::new()
            }
            (Phase::Idle, _) => Vec::new(),
        }
    }

    /// The speaker was stopped for `StopSpeakerAndAck` and `final_heard` is
    /// the position the stop returned. Gives the samples the stop report
    /// names.
    pub fn on_stopped(&mut self, final_heard: u64, held: bool) -> u64 {
        let total = self.carried + final_heard;
        self.received = 0;
        self.ticks_since_report = 0;
        self.reported = 0;
        if held {
            let frame = SPEECH_FRAME_SAMPLES as u64;
            self.carried = total / frame * frame;
            self.phase = Phase::Held;
        } else {
            self.carried = 0;
            self.phase = Phase::Idle;
        }
        total
    }

    /// Every 20 ms. `heard` is the speaker's position since it was last
    /// stopped.
    pub fn on_tick(&mut self, heard: u64) -> Vec<Command> {
        if self.phase != Phase::Playing {
            return Vec::new();
        }
        if heard >= self.received {
            // All that was received is heard. The answer may go on, so the
            // speaker is not stopped: this is progress, not a stop.
            self.phase = Phase::Drained;
            self.ticks_since_report = 0;
            self.reported = heard;
            return vec![Command::Report {
                samples_played: self.carried + heard,
                must_keep: true,
            }];
        }
        self.ticks_since_report += 1;
        let first_heard = self.sound_starts && heard > self.reported;
        if first_heard || self.ticks_since_report >= TICKS_PER_REPORT {
            if first_heard {
                self.sound_starts = false;
            }
            self.ticks_since_report = 0;
            self.reported = heard;
            return vec![Command::Report {
                samples_played: self.carried + heard,
                must_keep: false,
            }];
        }
        Vec::new()
    }

    /// The connection ended. The server cuts the answer on close, so nothing
    /// is reported.
    pub fn on_session_ended(&mut self) -> Vec<Command> {
        self.phase = Phase::Idle;
        self.carried = 0;
        self.received = 0;
        self.ticks_since_report = 0;
        self.reported = 0;
        vec![Command::StopSpeaker]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: usize = SPEECH_FRAME_SAMPLES;

    fn ack(held: bool) -> Vec<Command> {
        vec![Command::StopSpeakerAndAck { held }]
    }

    fn drain(samples_played: u64) -> Vec<Command> {
        vec![Command::Report {
            samples_played,
            must_keep: true,
        }]
    }

    // Finding 3: a resumed answer is acknowledged again when it is stopped.
    #[test]
    fn a_resumed_answer_is_acknowledged_at_its_next_stop() {
        let mut machine = PlaybackMachine::new();
        machine.on_server_state(DeviceState::Speaking);
        machine.on_audio(FRAME);
        assert_eq!(machine.on_server_state(DeviceState::Listening), ack(true));
        assert_eq!(machine.on_stopped(FRAME as u64, true), FRAME as u64);

        // The server resumes, then pauses again with nothing played.
        assert!(machine.on_server_state(DeviceState::Speaking).is_empty());
        assert_eq!(machine.on_server_state(DeviceState::Listening), ack(true));
        assert_eq!(machine.on_stopped(0, true), FRAME as u64);
    }

    // Finding 4: a Listening in a gap is acknowledged once, and only once.
    #[test]
    fn a_listening_in_a_gap_is_acknowledged_once() {
        let mut machine = PlaybackMachine::new();
        machine.on_audio(FRAME);
        assert_eq!(machine.on_tick(FRAME as u64), drain(FRAME as u64));
        assert_eq!(machine.on_server_state(DeviceState::Listening), ack(true));
        machine.on_stopped(FRAME as u64, true);
        assert!(machine.on_server_state(DeviceState::Listening).is_empty());
        assert!(machine.on_server_state(DeviceState::Thinking).is_empty());

        // The next answer counts from 0.
        machine.on_audio(FRAME);
        assert_eq!(machine.on_tick(FRAME as u64), drain(FRAME as u64));
    }

    // Finding 5: the machine has no listening event. Ticks alone report
    // progress and the drain.
    #[test]
    fn ticks_report_progress_and_the_drain_without_a_microphone() {
        let mut machine = PlaybackMachine::new();
        for _ in 0..10 {
            machine.on_audio(FRAME);
        }
        let mut reports = Vec::new();
        for tick in 1..=10u64 {
            reports.extend(machine.on_tick(tick * FRAME as u64 / 2));
        }
        // At once when the sound is first heard, then every five ticks.
        let progress = |samples_played| Command::Report {
            samples_played,
            must_keep: false,
        };
        assert_eq!(
            reports,
            [progress(FRAME as u64 / 2), progress(6 * FRAME as u64 / 2)]
        );
        let end = 10 * FRAME as u64;
        assert_eq!(machine.on_tick(end), drain(end));
        assert!(machine.on_tick(end).is_empty());

        // After a gap too, once the new sound is heard and not before.
        for _ in 0..10 {
            machine.on_audio(FRAME);
        }
        assert!(machine.on_tick(end).is_empty());
        assert_eq!(machine.on_tick(end + 100), [progress(end + 100)]);
        assert!(machine.on_tick(end + 200).is_empty());
    }
}
