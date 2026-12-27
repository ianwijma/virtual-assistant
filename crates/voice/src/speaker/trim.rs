//! The part of a recording in which somebody speaks.
//!
//! The silence around a wake word is as long as the word itself, and the speaker model
//! hears the room in it instead of the voice.

use heem_protocol::audio::AudioFrame;

/// Fewer loud frames than this are no measure of a voice: the recording stays whole. Half a
/// second.
const FEWEST_SPEECH_FRAMES: usize = 25;

/// How many frames around the speech stay, for its soft first and last sounds.
const MARGIN_FRAMES: usize = 2;

/// Speech is at most this much softer than the loudest of the recording, in dB.
const SOFTEST_SPEECH_DB: f32 = 30.0;

/// Where speech begins between the level of the room and that of the voice.
const ABOVE_ROOM_SHARE: f32 = 0.35;

/// The frames from the first to the last speech. Pauses inside stay: without them the match
/// is worse in a noisy room.
pub fn without_silence_around(frames: &[AudioFrame]) -> &[AudioFrame] {
    if frames.is_empty() {
        return frames;
    }
    let levels: Vec<f32> = frames.iter().map(level_db).collect();
    let mut sorted = levels.clone();
    sorted.sort_by(f32::total_cmp);
    let at_share = |share: f32| sorted[((sorted.len() - 1) as f32 * share).round() as usize];
    let (room, voice) = (at_share(0.10), at_share(0.95));
    let limit = (room + ABOVE_ROOM_SHARE * (voice - room)).max(voice - SOFTEST_SPEECH_DB);
    let is_loud = |level: &f32| *level > limit;
    if levels.iter().filter(|level| is_loud(level)).count() < FEWEST_SPEECH_FRAMES {
        return frames;
    }
    let first = levels.iter().position(is_loud).unwrap_or(0);
    let last = levels.iter().rposition(is_loud).unwrap_or(levels.len() - 1);
    &frames[first.saturating_sub(MARGIN_FRAMES)..(last + 1 + MARGIN_FRAMES).min(frames.len())]
}

/// How loud a frame is, in dB. Digital silence is very low, not endless.
fn level_db(frame: &AudioFrame) -> f32 {
    let count = frame.samples.len().max(1) as f32;
    let power = frame
        .samples
        .iter()
        .map(|sample| (f32::from(*sample) / 32_768.0).powi(2))
        .sum::<f32>()
        / count;
    10.0 * (power + 1e-12).log10()
}

#[cfg(test)]
mod tests {
    use heem_protocol::audio::FRAME_SAMPLES;

    use super::*;

    fn frames(count: usize, level: i16) -> Vec<AudioFrame> {
        vec![
            AudioFrame {
                samples: vec![level; FRAME_SAMPLES],
            };
            count
        ]
    }

    #[test]
    fn the_silence_around_speech_goes_and_a_pause_inside_stays() {
        let recording = [
            frames(15, 20),
            frames(30, 4_000),
            frames(10, 20),
            frames(30, 4_000),
            frames(35, 20),
        ]
        .concat();
        let kept = without_silence_around(&recording);
        assert_eq!(kept.len(), 70 + 2 * MARGIN_FRAMES);
    }

    #[test]
    fn a_recording_with_too_little_speech_stays_whole() {
        let recording = [frames(15, 20), frames(10, 4_000), frames(35, 20)].concat();
        assert_eq!(without_silence_around(&recording).len(), recording.len());
        assert!(without_silence_around(&[]).is_empty());
    }
}
