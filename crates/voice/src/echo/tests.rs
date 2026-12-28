use futures::StreamExt;
use futures::executor::block_on;
use futures::stream;
use heem_core::ports::boxed;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SAMPLE_RATE, SPEECH_SAMPLE_RATE};

use super::EchoCanceller;
use crate::audio::{f32_to_i16, i16_to_f32, resample, to_frames, to_speech_frames};
use crate::stt::LocalSpeechToText;
use crate::test_support::models_dir;
use crate::tts::KokoroVoice;

const RATE: usize = SAMPLE_RATE as usize;

/// Speech-like sound: noise with a slow loudness envelope. A tiny LCG gives
/// the same noise on every run.
fn speech_like_noise(seconds: usize) -> Vec<i16> {
    let mut state: u32 = 12_345;
    (0..seconds * RATE)
        .map(|n| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (state >> 16) as f32 / 32_768.0 - 1.0;
            // Loud for 0.3 s, quieter for 0.2 s, like syllables.
            let phase = (n as f32 / RATE as f32) * 2.0 * std::f32::consts::PI * 2.0;
            let envelope = 0.55 + 0.45 * phase.sin();
            (noise * envelope * 9_000.0) as i16
        })
        .collect()
}

/// The sound delayed by `delay_samples` and scaled by `gain`.
fn echo_of(played: &[i16], delay_samples: usize, gain: f32) -> Vec<i16> {
    (0..played.len())
        .map(|n| {
            n.checked_sub(delay_samples)
                .map_or(0, |earlier| (f32::from(played[earlier]) * gain) as i16)
        })
        .collect()
}

fn energy(samples: &[i16]) -> f64 {
    samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum()
}

fn decibels(louder: f64, quieter: f64) -> f64 {
    10.0 * (louder / quieter.max(1.0)).log10()
}

/// Sound at the microphone's rate, as the frames of speech the speaker plays.
fn as_played(sound: &[i16]) -> Vec<AudioFrame> {
    let speech = resample(&i16_to_f32(sound), SAMPLE_RATE, SPEECH_SAMPLE_RATE);
    to_speech_frames(&f32_to_i16(&speech))
}

/// Run the played and heard sound through a canceller, frame by frame.
fn cancel(played: &[i16], heard: &[i16]) -> Vec<i16> {
    let mut canceller = EchoCanceller::new().unwrap();
    let mut cleaned = Vec::with_capacity(heard.len());
    for (played_frame, heard_frame) in as_played(played).iter().zip(to_frames(heard).iter()) {
        canceller.push_played(played_frame);
        cleaned.extend(canceller.clean(heard_frame).samples);
    }
    cleaned
}

#[test]
fn the_devices_own_sound_is_removed_and_a_nearby_voice_stays() {
    let seconds = 8;
    let played = speech_like_noise(seconds);
    let mut heard = echo_of(&played, RATE * 40 / 1000, 0.5);
    // In the last second a person speaks: here a 440 Hz tone.
    let tone_start = (seconds - 1) * RATE;
    let tone: Vec<i16> = (0..RATE)
        .map(|n| {
            let angle = 2.0 * std::f32::consts::PI * 440.0 * n as f32 / RATE as f32;
            (angle.sin() * 6_000.0) as i16
        })
        .collect();
    for (n, &sample) in tone.iter().enumerate() {
        heard[tone_start + n] = heard[tone_start + n].saturating_add(sample);
    }

    let cleaned = cancel(&played, &heard);

    // Skip the first two seconds: the canceller needs time to learn the echo.
    let echo_range = 2 * RATE..tone_start;
    let before = energy(&heard[echo_range.clone()]);
    let after = energy(&cleaned[echo_range]);
    let reduction_db = decibels(before, after);
    eprintln!("echo reduced by {reduction_db:.1} dB");
    assert!(
        reduction_db >= 10.0,
        "echo reduced by only {reduction_db:.1} dB"
    );

    // The tone is kept: well above the echo that is left, and mostly there.
    let tone_range = tone_start..tone_start + RATE;
    let tone_before = energy(&tone);
    let tone_after = energy(&cleaned[tone_range]);
    let echo_left_per_second = after / (tone_start - 2 * RATE) as f64 * RATE as f64;
    eprintln!(
        "tone kept {:.1} dB below the original, {:.1} dB above the echo left",
        decibels(tone_before, tone_after),
        decibels(tone_after, echo_left_per_second)
    );
    assert!(tone_after > tone_before * 0.25, "the tone was removed");
    assert!(
        tone_after > echo_left_per_second * 10.0,
        "the tone is not above the echo that is left"
    );
}

#[test]
fn a_missing_played_frame_is_fed_as_silence() {
    // Played sound is pushed only for the first half. Leaving the rest out
    // must give exactly what pushing silent frames gives.
    let played = as_played(&speech_like_noise(4));
    let heard = to_frames(&echo_of(&speech_like_noise(4), RATE * 40 / 1000, 0.5));
    let silent = AudioFrame::speech_silence();
    let mut left_out = EchoCanceller::new().unwrap();
    let mut pushed = EchoCanceller::new().unwrap();
    for (index, heard_frame) in heard.iter().enumerate() {
        if index < 100 {
            left_out.push_played(&played[index]);
            pushed.push_played(&played[index]);
        } else {
            pushed.push_played(&silent);
        }
        assert_eq!(
            left_out.clean(heard_frame).samples,
            pushed.clean(heard_frame).samples,
            "frame {index} differs"
        );
    }
}

#[test]
fn played_frames_pushed_in_pairs_add_no_silence() {
    // Playback that pushes two frames, then cleans two microphone frames.
    // No silence may be added: it would put the played side 20 ms further
    // ahead of the microphone with every pair.
    let played = as_played(&speech_like_noise(1));
    let heard = to_frames(&echo_of(&speech_like_noise(1), RATE * 40 / 1000, 0.5));
    let mut canceller = EchoCanceller::new().unwrap();
    for (played_pair, heard_pair) in played.chunks(2).zip(heard.chunks(2)) {
        for played_frame in played_pair {
            canceller.push_played(played_frame);
        }
        for heard_frame in heard_pair {
            canceller.clean(heard_frame);
        }
    }
    assert_eq!(canceller.played_frames_fed(), heard.len());
    assert_eq!(canceller.played_frames_waiting(), 0);
}

#[test]
fn a_long_stall_of_the_microphone_does_not_count_unbounded_played_frames() {
    // The microphone stalls while playback goes on. Sonora keeps only about
    // 0.67 s of played sound, so the count of waiting frames stops there.
    let mut canceller = EchoCanceller::new().unwrap();
    for _ in 0..150 {
        canceller.push_played(&AudioFrame::speech_silence());
    }
    assert_eq!(
        canceller.played_frames_waiting(),
        super::RENDER_BUFFER_FRAMES
    );
    // Once the microphone is back and playback has ended, the silent frames
    // are fed again after at most that many frames.
    let fed_before = canceller.played_frames_fed();
    for _ in 0..=super::RENDER_BUFFER_FRAMES {
        canceller.clean(&AudioFrame::silence());
    }
    assert_eq!(canceller.played_frames_fed(), fed_before + 1);
}

// Only Linux: the mangled name below spells `int64_t` as `long`, which is
// `long long` on macOS and Windows. Elsewhere the voice is not seeded.
#[cfg(target_os = "linux")]
unsafe extern "C" {
    /// ONNX Runtime's `onnxruntime::utils::SetRandomSeed(int64_t)`. It is a
    /// C++ function with no C name, so it is reached by its mangled name.
    /// sherpa-onnx, which runs Kokoro, has no seed setting of its own.
    #[link_name = "_ZN11onnxruntime5utils13SetRandomSeedEl"]
    fn set_onnx_runtime_random_seed(seed: i64);
}

/// Speak a text with a Kokoro voice, at the microphone's rate.
///
/// Kokoro adds random noise to the voice. ONNX Runtime seeds that noise from
/// the clock when the voice is loaded, so each run would speak a little
/// differently. A fixed seed makes every run speak the same samples.
fn speak(voice: &str, text: &str) -> Vec<i16> {
    // SAFETY: the function only stores the seed in an atomic integer.
    #[cfg(target_os = "linux")]
    unsafe {
        set_onnx_runtime_random_seed(1);
    }
    let kokoro = KokoroVoice::load(&models_dir().join("kokoro-en-v0_19"), voice).unwrap();
    let spoken = kokoro.speak(text).unwrap();
    f32_to_i16(&resample(&spoken.samples, spoken.sample_rate, SAMPLE_RATE))
}

/// Everything the speech to text heard in these frames, lowercased.
fn transcribe(speech_to_text: &LocalSpeechToText, frames: Vec<AudioFrame>) -> String {
    let settings = SttSettings {
        language: "en".into(),
        early_end_ms: 300,
        end_ms: 600,
    };
    let events: Vec<SttEvent> = block_on(async {
        let output = speech_to_text
            .transcribe(settings, boxed(stream::iter(frames)))
            .await
            .unwrap();
        output.collect().await
    });
    events
        .iter()
        .filter_map(|event| match event {
            SttEvent::EndOfTurn { text } => Some(text.to_lowercase()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

const ANSWER: &str = "The weather today is mostly cloudy with a light breeze from the west, \
     and the temperature will reach about eighteen degrees by the afternoon. \
     Tomorrow morning brings some rain, so take an umbrella when you go out.";

/// The sound as a small room brings it from the speaker to the microphone:
/// 30 ms late, quieter, with a few early reflections.
fn room_echo(played: &[i16]) -> Vec<i16> {
    let ms = |m: usize| RATE * m / 1000;
    let taps = [
        (ms(30), 0.5),
        (ms(33), 0.25),
        (ms(37), -0.15),
        (ms(43), 0.1),
        (ms(51), 0.05),
    ];
    (0..played.len())
        .map(|n| {
            let sum: f32 = taps
                .iter()
                .filter_map(|&(delay, gain)| {
                    n.checked_sub(delay).map(|m| f32::from(played[m]) * gain)
                })
                .sum();
            sum.clamp(-32_768.0, 32_767.0) as i16
        })
        .collect()
}

/// The part of a sound between its first and last loud sample.
fn loud_span(samples: &[i16]) -> std::ops::Range<usize> {
    let loud = |s: &i16| s.unsigned_abs() > 1_000;
    let first = samples.iter().position(loud).unwrap_or(0);
    let last = samples.iter().rposition(loud).unwrap_or(samples.len());
    first..last + 1
}

/// A word that starts over the echo keeps its first 100 ms. The canceller's
/// suppressor must open fast: an "s" at the start of "stop" is lost otherwise.
#[test]
fn a_voice_that_starts_over_the_echo_keeps_its_start() {
    let played = speech_like_noise(10);
    let mut heard = room_echo(&played);
    // A fricative-like hiss (first difference of LCG noise, so it is bright),
    // then a vowel: 300 Hz tone.
    let ms = |m: usize| RATE * m / 1000;
    let mut state: u32 = 777;
    let mut previous = 0.0_f32;
    let mut voice: Vec<i16> = (0..ms(100))
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (state >> 16) as f32 / 32_768.0 - 1.0;
            let bright = noise - previous;
            previous = noise;
            (bright * 4_000.0) as i16
        })
        .collect();
    voice.extend((0..ms(300)).map(|n| {
        let angle = 2.0 * std::f32::consts::PI * 300.0 * n as f32 / RATE as f32;
        (angle.sin() * 12_000.0) as i16
    }));
    let start = 7 * RATE;
    for (n, &sample) in voice.iter().enumerate() {
        heard[start + n] = heard[start + n].saturating_add(sample);
    }

    // The same played sound without the voice. What the voice adds to the
    // output is the difference, so left-over echo cannot pass for the voice.
    let echo_only = room_echo(&played);
    let cleaned = cancel(&played, &heard);
    let cleaned_without_voice = cancel(&played, &echo_only);

    let first = ms(100);
    let added: Vec<i16> = (start..start + first)
        .map(|n| cleaned[n].saturating_sub(cleaned_without_voice[n]))
        .collect();
    let start_db = decibels(energy(&voice[..first]), energy(&added));
    eprintln!("the start of the voice came out {start_db:.1} dB down");
    assert!(
        start_db <= 24.0,
        "the start of the voice came out {start_db:.1} dB down"
    );
}

/// Mix the stop into the echo of the answer, `at_seconds` into the answer,
/// at `stop_db` against the echo during the word. Returns what the speech
/// to text heard with and without the canceller, and the level used.
fn stop_trial(
    speech_to_text: &LocalSpeechToText,
    answer: &[i16],
    stop: &[i16],
    at_seconds: f32,
    stop_db: f64,
) -> (String, String, f64) {
    let stop = &stop[loud_span(stop)];
    let mut heard = room_echo(answer);
    let start = (at_seconds * RATE as f32) as usize;
    let word = start..start + stop.len();
    let echo_level = energy(&heard[word.clone()]);
    let gain = (echo_level / energy(stop) * 10_f64.powf(stop_db / 10.0)).sqrt() as f32;
    for (n, &sample) in stop.iter().enumerate() {
        let mixed = f32::from(heard[start + n]) + f32::from(sample) * gain;
        heard[start + n] = mixed.clamp(-32_768.0, 32_767.0) as i16;
    }
    let scaled: Vec<i16> = stop.iter().map(|&s| (f32::from(s) * gain) as i16).collect();
    let level = decibels(energy(&scaled), echo_level);
    let mut played = answer.to_vec();
    // A second of silence at the end closes the last turn.
    let total = (heard.len() + RATE).div_ceil(FRAME_SAMPLES) * FRAME_SAMPLES;
    played.resize(total, 0);
    heard.resize(total, 0);
    let cleaned = cancel(&played, &heard);
    (
        transcribe(speech_to_text, to_frames(&cleaned)),
        transcribe(speech_to_text, to_frames(&heard)),
        level,
    )
}

#[test]
#[ignore = "needs models: see crates/voice/README.md"]
fn a_recorded_stop_is_heard_while_an_answer_plays() {
    let models = models_dir();
    let speech_to_text = LocalSpeechToText::new(
        &models.join("sherpa-onnx-moonshine-tiny-en-int8"),
        &models.join("silero_vad.onnx"),
    )
    .unwrap();

    let answer = speak("af_bella", ANSWER);
    // A second voice says "stop". It stands in for a recorded "stop",
    // because recordings are not kept in git.
    let stop = speak("am_adam", "Stop.");
    // The stop comes 8 s into the answer: sonora's default settings need
    // about 5 s of playback to learn the echo, and before that the stop is
    // lost. The echo is 1.5 dB louder than the stop during the word.
    let (with_canceller, without_canceller, level) =
        stop_trial(&speech_to_text, &answer, &stop, 8.0, -1.5);
    eprintln!("stop {level:.1} dB against the echo");
    eprintln!("heard with the canceller: {with_canceller:?}");
    eprintln!("heard without the canceller: {without_canceller:?}");
    assert!(
        has_word(&with_canceller, "stop"),
        "the cleaned sound lost the stop: {with_canceller}"
    );
    assert!(
        !has_word(&without_canceller, "stop"),
        "the stop is heard without the canceller too, so the test proves nothing: \
         {without_canceller}"
    );
}

/// Whether a transcript holds `word` as a whole word, ignoring punctuation.
fn has_word(transcript: &str, word: &str) -> bool {
    transcript
        .split(|c: char| !c.is_alphanumeric())
        .any(|candidate| candidate == word)
}
