//! Reading and writing WAV files as mono `i16`.

use std::path::Path;

use heem_core::ports::PortError;
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};

/// A recording: mono 16-bit samples and their rate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WavAudio {
    /// The samples, one channel.
    pub samples: Vec<i16>,
    /// Samples per second.
    pub sample_rate: u32,
}

fn wav_error(error: hound::Error) -> PortError {
    PortError::other(format!("wav: {error}"))
}

/// Read a WAV file. Several channels are averaged to one.
pub fn read_wav(path: &Path) -> Result<WavAudio, PortError> {
    let mut reader = WavReader::open(path).map_err(wav_error)?;
    let spec = reader.spec();
    let channels = usize::from(spec.channels.max(1));
    let all_channels: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Float, _) => reader
            .samples::<f32>()
            .collect::<Result<_, _>>()
            .map_err(wav_error)?,
        (SampleFormat::Int, bits) if bits <= 16 => {
            let scale = f32::from(1u16 << (bits - 1));
            reader
                .samples::<i16>()
                .map(|s| s.map(|s| f32::from(s) / scale))
                .collect::<Result<_, _>>()
                .map_err(wav_error)?
        }
        (SampleFormat::Int, bits) => {
            let scale = (1u64 << (bits - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|s| s as f32 / scale))
                .collect::<Result<_, _>>()
                .map_err(wav_error)?
        }
    };
    let mono: Vec<f32> = all_channels
        .chunks(channels)
        .map(|group| group.iter().sum::<f32>() / group.len() as f32)
        .collect();
    Ok(WavAudio {
        samples: super::f32_to_i16(&mono),
        sample_rate: spec.sample_rate,
    })
}

/// Write mono 16-bit samples as a WAV file.
pub fn write_wav(path: &Path, samples: &[i16], sample_rate: u32) -> Result<(), PortError> {
    let spec = WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(path, spec).map_err(wav_error)?;
    for &sample in samples {
        writer.write_sample(sample).map_err(wav_error)?;
    }
    writer.finalize().map_err(wav_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trip() {
        let path = std::env::temp_dir().join(format!("heem-voice-wav-{}.wav", std::process::id()));
        let samples: Vec<i16> = (0..500).map(|n| (n * 50) as i16).collect();
        write_wav(&path, &samples, 22_050).unwrap();
        let read = read_wav(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(read.sample_rate, 22_050);
        assert_eq!(read.samples, samples);
    }
}
