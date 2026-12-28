//! Changing the sample rate, whole or as a stream.
//!
//! What is heard goes through [`SincKernel`]. Drawing straight lines between the samples
//! instead makes speech dull and adds false tones above it: going from 16 to 48 kHz, a tone
//! of 7 kHz came out 5 dB too quiet with a false tone only 9 dB below it.

use std::f64::consts::PI;

/// Samples used on each side of a place in the sound.
pub const KERNEL_HALF: usize = 16;

/// Places between two samples that have weights of their own.
const PHASES: usize = 256;

type Weights = [f32; 2 * KERNEL_HALF];

/// The weights of the samples around a place between two samples: a windowed sinc.
pub struct SincKernel {
    /// The weights of each phase, and of the place of the next sample.
    phases: Vec<Weights>,
}

impl SincKernel {
    /// For a change from one rate to another. Going down, what the lower rate cannot hold
    /// is taken out.
    pub fn new(from_rate: f64, to_rate: f64) -> Self {
        let cutoff = (to_rate / from_rate).min(1.0) * 0.96;
        let phases = (0..=PHASES)
            .map(|phase| {
                let fraction = phase as f64 / PHASES as f64;
                let weights: [f64; 2 * KERNEL_HALF] = std::array::from_fn(|tap| {
                    let distance = tap as f64 - (KERNEL_HALF - 1) as f64 - fraction;
                    cutoff * sinc(cutoff * distance) * window(distance / KERNEL_HALF as f64)
                });
                let sum: f64 = weights.iter().sum();
                weights.map(|weight| (weight / sum) as f32)
            })
            .collect();
        Self { phases }
    }

    /// The sound at `fraction` (0 up to 1) past sample 0. `sample_at` gives the samples
    /// around it, from `1 - KERNEL_HALF` up to `KERNEL_HALF`.
    pub fn sound_at(&self, fraction: f64, sample_at: impl Fn(isize) -> f32) -> f32 {
        let place = fraction * PHASES as f64;
        let phase = (place as usize).min(PHASES - 1);
        let between = (place - phase as f64) as f32;
        let (low, high) = (&self.phases[phase], &self.phases[phase + 1]);
        low.iter()
            .zip(high)
            .enumerate()
            .map(|(tap, (low, high))| {
                let weight = low + (high - low) * between;
                weight * sample_at(tap as isize - (KERNEL_HALF as isize - 1))
            })
            .sum()
    }
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// A Blackman window over -1 to 1.
fn window(x: f64) -> f64 {
    if x.abs() >= 1.0 {
        0.0
    } else {
        0.42 + 0.5 * (PI * x).cos() + 0.08 * (2.0 * PI * x).cos()
    }
}

/// Resample a whole recording from one rate to another.
pub fn resample(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate || samples.is_empty() {
        return samples.to_vec();
    }
    let out_len = (samples.len() as u64 * u64::from(to_rate) / u64::from(from_rate)) as usize;
    let step = f64::from(from_rate) / f64::from(to_rate);
    let kernel = SincKernel::new(f64::from(from_rate), f64::from(to_rate));
    (0..out_len)
        .map(|n| {
            let position = n as f64 * step;
            let index = position as usize;
            kernel.sound_at(position - index as f64, |offset| {
                index
                    .checked_add_signed(offset)
                    .and_then(|at| samples.get(at))
                    .copied()
                    .unwrap_or(0.0)
            })
        })
        .collect()
}

/// Resamples a stream of chunks, keeping its place between them. It draws straight lines
/// between the samples: good enough for the microphone, not for what is heard.
pub struct LinearResampler {
    step: f64,
    /// Position of the next output sample, counted from the start of `pending`.
    position: f64,
    /// Samples not yet used up, starting at the sample before `position`.
    pending: Vec<f32>,
}

impl LinearResampler {
    /// A resampler from one rate to another.
    pub fn new(from_rate: u32, to_rate: u32) -> Self {
        Self {
            step: f64::from(from_rate) / f64::from(to_rate),
            position: 0.0,
            pending: Vec::new(),
        }
    }

    /// Feed one chunk, get the samples that are ready.
    pub fn push(&mut self, chunk: &[f32]) -> Vec<f32> {
        self.pending.extend_from_slice(chunk);
        let mut out = Vec::new();
        while self.position + 1.0 < self.pending.len() as f64 {
            let index = self.position as usize;
            let fraction = (self.position - index as f64) as f32;
            let current = self.pending[index];
            let next = self.pending[index + 1];
            out.push(current + (next - current) * fraction);
            self.position += self.step;
        }
        let used = (self.position as usize).min(self.pending.len());
        self.pending.drain(..used);
        self.position -= used as f64;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hertz: f64, rate: u32) -> Vec<f32> {
        (0..rate)
            .map(|n| (2.0 * PI * hertz * f64::from(n) / f64::from(rate)).sin() as f32)
            .collect()
    }

    /// How loud one tone is in the middle of the sound, where 1 is a full tone.
    fn loudness_of(samples: &[f32], hertz: f64, rate: u32) -> f64 {
        let middle = &samples[samples.len() / 4..samples.len() * 3 / 4];
        let (mut re, mut im) = (0.0, 0.0);
        for (n, sample) in middle.iter().enumerate() {
            let angle = 2.0 * PI * hertz * n as f64 / f64::from(rate);
            re += f64::from(*sample) * angle.cos();
            im += f64::from(*sample) * angle.sin();
        }
        2.0 * (re * re + im * im).sqrt() / middle.len() as f64
    }

    #[test]
    fn resample_length_22050_to_16000() {
        let input = vec![0.0f32; 22_050];
        assert_eq!(resample(&input, 22_050, 16_000).len(), 16_000);
    }

    #[test]
    fn a_high_tone_keeps_its_loudness_and_gets_no_false_tone() {
        let out = resample(&tone(8_000.0, 24_000), 24_000, 48_000);
        assert!((loudness_of(&out, 8_000.0, 48_000) - 1.0).abs() < 0.02);
        // Its mirror image around 12 kHz.
        assert!(loudness_of(&out, 16_000.0, 48_000) < 0.003);
    }

    #[test]
    fn going_down_takes_out_what_does_not_fit() {
        let out = resample(&tone(11_000.0, 24_000), 24_000, 16_000);
        // It would come back as a tone of 5 kHz.
        assert!(loudness_of(&out, 5_000.0, 16_000) < 0.01);
    }

    #[test]
    fn streaming_resampler_gives_about_the_same_length() {
        let mut resampler = LinearResampler::new(48_000, 16_000);
        let produced: usize = (0..100).map(|_| resampler.push(&[0.5; 480]).len()).sum();
        assert!((produced as i64 - 16_000).abs() <= 2);
    }
}
