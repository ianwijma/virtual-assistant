//! One take of the enrolment recorder: wait for speech, end a little after
//! it stops, cut at a limit. Plain logic with no device and no model in it:
//! it is fed frames, so the desktop and the phone use the same one. Speech is
//! a frame louder than a fixed level (decisions 1941, 1945, 1946).

use heem_protocol::audio::{AudioFrame, FRAME_MS};

/// A frame louder than this is speech. Pending the owner's confirmation.
pub const SPEECH_START_DBFS: f32 = -50.0;
/// The take ends this long after speech stops (decision 1941).
pub const SPEECH_END_SILENCE_MS: u32 = 650;
/// A sentence take is cut at this length, counted from the first speech.
pub const SENTENCE_LIMIT_MS: u32 = 10_000;
/// A wake word take is cut at this length, counted from the first speech.
pub const WAKE_WORD_LIMIT_MS: u32 = 4_000;
/// A take is very quiet when its speech part is below this loudness.
pub const VERY_QUIET_DBFS: f32 = -40.0;
/// Frames kept from before the speech was found, so its start is not cut.
pub const PRE_ROLL_MS: u32 = 200;
/// A level is reported every this many frames (about 17 per second).
pub const LEVEL_EVERY_FRAMES: usize = 3;
/// The level of silence, so the number stays finite.
const FLOOR_DBFS: f32 = -120.0;

/// What a take records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeKind {
    /// A sentence the person reads out.
    Sentence,
    /// The wake word.
    WakeWord,
}

/// A finished take.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    pub frames: Vec<AudioFrame>,
    /// The loudness of the speech part is below `VERY_QUIET_DBFS`.
    pub very_quiet: bool,
    /// The take reached its limit instead of ending by itself.
    pub cut_at_limit: bool,
}

/// What one frame did.
#[derive(Debug, Default, PartialEq)]
pub struct TakeStep {
    /// The live level in dBFS, on every `LEVEL_EVERY_FRAMES`th frame.
    pub level_dbfs: Option<f32>,
    /// Set when this frame ended the take.
    pub take: Option<Take>,
}

/// The loudness of samples in dBFS (RMS), `-120` at silence.
pub fn level_dbfs(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return FLOOR_DBFS;
    }
    let sum: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    dbfs_of_square_sum(sum, samples.len())
}

fn dbfs_of_square_sum(sum: f64, count: usize) -> f32 {
    if count == 0 || sum <= 0.0 {
        return FLOOR_DBFS;
    }
    let rms = (sum / count as f64).sqrt() / 32768.0;
    ((20.0 * rms.log10()) as f32).max(FLOOR_DBFS)
}

fn frames_in(ms: u32) -> usize {
    ms.div_ceil(FRAME_MS) as usize
}

/// A take that is running.
pub struct TakeRecorder {
    limit_frames: usize,
    end_frames: usize,
    pre_roll_frames: usize,
    /// Frames before the speech, newest last.
    pre_roll: Vec<AudioFrame>,
    /// Set once speech was heard.
    frames: Option<Vec<AudioFrame>>,
    /// How many of `frames` came before the first speech.
    lead_frames: usize,
    silent_run: usize,
    /// Squares of the samples of the speech frames, and how many there are.
    speech_sum: f64,
    speech_samples: usize,
    seen: usize,
}

impl TakeRecorder {
    pub fn new(kind: TakeKind) -> Self {
        let limit_ms = match kind {
            TakeKind::Sentence => SENTENCE_LIMIT_MS,
            TakeKind::WakeWord => WAKE_WORD_LIMIT_MS,
        };
        Self {
            limit_frames: frames_in(limit_ms),
            end_frames: frames_in(SPEECH_END_SILENCE_MS),
            pre_roll_frames: frames_in(PRE_ROLL_MS),
            pre_roll: Vec::new(),
            frames: None,
            lead_frames: 0,
            silent_run: 0,
            speech_sum: 0.0,
            speech_samples: 0,
            seen: 0,
        }
    }

    /// Feed the next frame.
    pub fn push(&mut self, frame: &AudioFrame) -> TakeStep {
        let mut step = TakeStep::default();
        let level = level_dbfs(&frame.samples);
        if self.seen.is_multiple_of(LEVEL_EVERY_FRAMES) {
            step.level_dbfs = Some(level);
        }
        self.seen += 1;
        let speech = level > SPEECH_START_DBFS;
        if speech {
            self.speech_sum += frame
                .samples
                .iter()
                .map(|&s| f64::from(s) * f64::from(s))
                .sum::<f64>();
            self.speech_samples += frame.samples.len();
            self.silent_run = 0;
        }
        match &mut self.frames {
            None if !speech => {
                self.pre_roll.push(frame.clone());
                if self.pre_roll.len() > self.pre_roll_frames {
                    self.pre_roll.remove(0);
                }
            }
            None => {
                let mut frames = std::mem::take(&mut self.pre_roll);
                self.lead_frames = frames.len();
                frames.push(frame.clone());
                self.frames = Some(frames);
            }
            Some(frames) => {
                frames.push(frame.clone());
                if !speech {
                    self.silent_run += 1;
                }
            }
        }
        if let Some(frames) = &self.frames {
            // The limit counts from the first speech, not from the pre-roll.
            let cut_at_limit = frames.len() - self.lead_frames >= self.limit_frames;
            if cut_at_limit || self.silent_run >= self.end_frames {
                step.take = Some(self.finish(cut_at_limit));
            }
        }
        step
    }

    fn finish(&mut self, cut_at_limit: bool) -> Take {
        let frames = self.frames.take().unwrap_or_default();
        let loudness = dbfs_of_square_sum(self.speech_sum, self.speech_samples);
        Take {
            frames,
            very_quiet: loudness < VERY_QUIET_DBFS,
            cut_at_limit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(amplitude: i16) -> AudioFrame {
        AudioFrame {
            samples: vec![amplitude; 320],
        }
    }

    /// Feed frames until a take ends; the count of frames fed, and the take.
    fn run(recorder: &mut TakeRecorder, frames: &[AudioFrame]) -> Option<(usize, Take)> {
        frames
            .iter()
            .enumerate()
            .find_map(|(index, f)| recorder.push(f).take.map(|take| (index + 1, take)))
    }

    #[test]
    fn ends_650_ms_after_speech_stops() {
        let mut recorder = TakeRecorder::new(TakeKind::Sentence);
        let mut frames = vec![frame(0); 50];
        frames.extend(vec![frame(8000); 25]);
        frames.extend(vec![frame(0); 100]);
        let (fed, take) = run(&mut recorder, &frames).expect("the take ends");
        // 50 waiting + 25 speech + 33 silent frames (650 ms rounded up).
        assert_eq!(fed, 50 + 25 + 33);
        assert!(!take.cut_at_limit);
        assert!(!take.very_quiet);
        // 10 frames pre-roll + 25 speech + 33 silence.
        assert_eq!(take.frames.len(), 10 + 25 + 33);
    }

    #[test]
    fn waits_for_speech_without_ending() {
        let mut recorder = TakeRecorder::new(TakeKind::Sentence);
        assert!(run(&mut recorder, &vec![frame(0); 2000]).is_none());
    }

    #[test]
    fn is_cut_at_the_limit_counted_from_the_first_speech() {
        let mut recorder = TakeRecorder::new(TakeKind::WakeWord);
        // A long wait (60 s) does not cut. Then 200 speech frames (4 s) do.
        assert!(run(&mut recorder, &vec![frame(0); 3000]).is_none());
        let (fed, take) = run(&mut recorder, &vec![frame(8000); 1000]).expect("cut");
        assert_eq!(fed, 200);
        assert!(take.cut_at_limit);
        // The 10 frames of pre-roll are not counted against the limit.
        assert_eq!(take.frames.len(), 210);
    }

    #[test]
    fn a_quiet_burst_is_very_quiet() {
        let mut recorder = TakeRecorder::new(TakeKind::Sentence);
        // 300 is about -40.8 dBFS: speech (above -50), but very quiet.
        let mut frames = vec![frame(300); 25];
        frames.extend(vec![frame(0); 50]);
        let (_, take) = run(&mut recorder, &frames).expect("the take ends");
        assert!(take.very_quiet);
    }

    #[test]
    fn sound_below_the_speech_level_is_not_speech() {
        let mut recorder = TakeRecorder::new(TakeKind::Sentence);
        // 50 is about -56 dBFS.
        assert!(run(&mut recorder, &vec![frame(50); 2000]).is_none());
    }

    #[test]
    fn reports_a_level() {
        let mut recorder = TakeRecorder::new(TakeKind::Sentence);
        let step = recorder.push(&frame(16384));
        let level = step.level_dbfs.expect("the first frame has a level");
        assert!((level + 6.02).abs() < 0.1, "level {level}");
    }
}
