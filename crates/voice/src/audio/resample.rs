//! Linear resampling, whole or as a stream.

/// Resample a whole recording from one rate to another.
pub fn resample(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate || samples.is_empty() {
        return samples.to_vec();
    }
    let out_len = (samples.len() as u64 * u64::from(to_rate) / u64::from(from_rate)) as usize;
    let step = f64::from(from_rate) / f64::from(to_rate);
    let last = samples.len() - 1;
    (0..out_len)
        .map(|n| {
            let position = n as f64 * step;
            let index = position as usize;
            let fraction = (position - index as f64) as f32;
            let current = samples[index.min(last)];
            let next = samples[(index + 1).min(last)];
            current + (next - current) * fraction
        })
        .collect()
}

/// Resamples a stream of chunks, keeping its place between them.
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

    #[test]
    fn resample_length_22050_to_16000() {
        let input = vec![0.0f32; 22_050];
        assert_eq!(resample(&input, 22_050, 16_000).len(), 16_000);
    }

    #[test]
    fn streaming_resampler_gives_about_the_same_length() {
        let mut resampler = LinearResampler::new(48_000, 16_000);
        let produced: usize = (0..100).map(|_| resampler.push(&[0.5; 480]).len()).sum();
        assert!((produced as i64 - 16_000).abs() <= 2);
    }
}
