use futures::StreamExt;
use futures::executor::block_on;
use futures::stream;
use heem_core::ports::boxed;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SAMPLE_RATE};

use super::EchoCanceller;
use crate::audio::{f32_to_i16, resample, to_frames};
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

/// Run the played and heard sound through a canceller, frame by frame.
fn cancel(played: &[i16], heard: &[i16]) -> Vec<i16> {
    let mut canceller = EchoCanceller::new().unwrap();
    let mut cleaned = Vec::with_capacity(heard.len());
    for (played_frame, heard_frame) in to_frames(played).iter().zip(to_frames(heard).iter()) {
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
    // Played sound is pushed only for the first half; the rest of the
    // microphone frames come without one. The canceller must keep working.
    let played = speech_like_noise(4);
    let heard = echo_of(&played, RATE * 40 / 1000, 0.5);
    let mut canceller = EchoCanceller::new().unwrap();
    let mut cleaned = Vec::new();
    for (index, heard_frame) in to_frames(&heard).iter().enumerate() {
        if index < 100 {
            canceller.push_played(&to_frames(&played)[index]);
        }
        cleaned.extend(canceller.clean(heard_frame).samples);
    }
    assert_eq!(cleaned.len(), heard.len());
}

/// Speak a text with a Kokoro voice, at the audio rate.
fn speak(voice: &str, text: &str) -> Vec<i16> {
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

#[test]
#[ignore = "needs models: see crates/voice/README.md"]
fn a_recorded_stop_is_heard_while_an_answer_plays() {
    let models = models_dir();
    let speech_to_text = LocalSpeechToText::new(
        &models.join("sherpa-onnx-moonshine-tiny-en-int8"),
        &models.join("silero_vad.onnx"),
    )
    .unwrap();

    let answer = speak(
        "af_bella",
        "The weather today is mostly cloudy with a light breeze from the west, \
         and the temperature will reach about eighteen degrees by the afternoon.",
    );
    // A second voice says "stop". It stands in for a recorded "stop",
    // because recordings are not kept in git.
    let stop = speak("am_adam", "Stop.");

    let mut heard = echo_of(&answer, RATE * 40 / 1000, 0.6);
    let stop_start = answer.len() / 2;
    heard.resize(heard.len().max(stop_start + stop.len()), 0);
    for (n, &sample) in stop.iter().enumerate() {
        // A person close to the microphone is louder than the speaker's echo.
        let louder = sample.saturating_mul(2);
        heard[stop_start + n] = heard[stop_start + n].saturating_add(louder);
    }
    let mut played = answer;
    // A second of silence at the end closes the last turn.
    let total = (heard.len() + RATE).div_ceil(FRAME_SAMPLES) * FRAME_SAMPLES;
    played.resize(total, 0);
    heard.resize(total, 0);

    let cleaned = cancel(&played, &heard);
    let with_canceller = transcribe(&speech_to_text, to_frames(&cleaned));
    let without_canceller = transcribe(&speech_to_text, to_frames(&heard));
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
