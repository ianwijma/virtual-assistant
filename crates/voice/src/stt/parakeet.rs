//! `ParakeetWriter`: a larger model on this machine that writes down requests.
//!
//! It is too much work for all that is heard in a house. Moonshine goes on hearing that, and
//! only a request is read again by this model.

use std::path::Path;
use std::sync::Arc;

use futures::{FutureExt, StreamExt};
use heem_core::ports::PortError;
use heem_protocol::audio::{AudioFrame, SAMPLE_RATE};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};

use crate::audio::i16_to_f32;
use crate::stream::{RequestSound, RequestWriter, WrittenRequest};

/// How many processors it uses at most, while a request is read.
const MOST_THREADS: usize = 4;

/// Writes down requests with Parakeet-TDT 0.6B v3.
pub struct ParakeetWriter {
    recogniser: Arc<OfflineRecognizer>,
}

impl ParakeetWriter {
    /// Load the model from its folder. Blocks for a few seconds.
    pub fn new(folder: &Path) -> Result<Self, PortError> {
        let file = |name: &str| Some(folder.join(name).to_string_lossy().into_owned());
        let threads = std::thread::available_parallelism().map_or(2, |count| count.get() / 2);
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.transducer = OfflineTransducerModelConfig {
            encoder: file("encoder.int8.onnx"),
            decoder: file("decoder.int8.onnx"),
            joiner: file("joiner.int8.onnx"),
        };
        config.model_config.tokens = file("tokens.txt");
        config.model_config.model_type = Some("nemo_transducer".to_string());
        config.model_config.num_threads = threads.clamp(1, MOST_THREADS) as i32;
        let recogniser = OfflineRecognizer::create(&config).ok_or_else(|| {
            PortError::unavailable(format!(
                "cannot load the speech model in {}",
                folder.display()
            ))
        })?;
        Ok(Self {
            recogniser: Arc::new(recogniser),
        })
    }
}

fn read(recogniser: &OfflineRecognizer, frames: &[AudioFrame]) -> String {
    let samples: Vec<f32> = frames
        .iter()
        .flat_map(|frame| i16_to_f32(&frame.samples))
        .collect();
    let stream = recogniser.create_stream();
    stream.accept_waveform(SAMPLE_RATE as i32, &samples);
    recogniser.decode(&stream);
    stream
        .get_result()
        .map(|result| result.text.trim().to_string())
        .unwrap_or_default()
}

impl RequestWriter for ParakeetWriter {
    /// It reads a request as a whole, so sound that is still being said is kept until its end.
    fn write_down(&self, _language: String, sound: RequestSound) -> WrittenRequest {
        let recogniser = self.recogniser.clone();
        async move {
            let frames = match sound {
                RequestSound::Whole(frames) => frames,
                RequestSound::Live(frames) => frames.collect().await,
            };
            tokio::task::spawn_blocking(move || read(&recogniser, &frames))
                .await
                .map_err(|error| PortError::other(format!("the speech model stopped: {error}")))
        }
        .boxed()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::audio::{read_wav, to_frames};
    use crate::test_support::models_dir;

    #[tokio::test]
    #[ignore = "needs models: see crates/voice/README.md"]
    async fn a_request_is_written_down_with_its_punctuation() {
        let folder = models_dir().join("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8");
        let began = Instant::now();
        let writer = ParakeetWriter::new(&folder).unwrap();
        println!("loaded in {:?}", began.elapsed());
        let wav = models_dir().join("sherpa-onnx-moonshine-tiny-en-int8/test_wavs/0.wav");
        let recording = read_wav(&wav).unwrap();
        let frames = to_frames(&recording.samples);
        for seconds in [2, 6, 30] {
            let part: Vec<AudioFrame> = frames.iter().cycle().take(seconds * 50).cloned().collect();
            let began = Instant::now();
            let text = writer
                .write_down("en".into(), RequestSound::Whole(part))
                .await
                .unwrap();
            println!("{seconds} s of sound in {:?}: {text}", began.elapsed());
            assert!(text.starts_with("After early nightfall"), "{text}");
        }
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        println!(
            "{}",
            status.lines().find(|l| l.starts_with("VmHWM")).unwrap()
        );
    }
}
