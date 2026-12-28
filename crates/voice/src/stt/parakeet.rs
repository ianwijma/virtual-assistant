//! `ParakeetWriter`: a larger model on this machine that writes down requests.
//!
//! It is too much work for all that is heard in a house. Moonshine goes on hearing that, and
//! only a request is read again by this model.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::{FutureExt, StreamExt};
use heem_core::ports::PortError;
use heem_protocol::audio::{AudioFrame, SAMPLE_RATE};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};
use tokio::task::JoinSet;
use tokio::time::Instant;

use crate::audio::i16_to_f32;
use crate::stream::{RequestSound, RequestWriter, WrittenRequest, longest_wait};

/// How many processors it uses at most, while a request is read.
const MOST_THREADS: usize = 4;

/// How long it is left alone after it was too slow, so that not every request waits for it.
const REST_WHEN_SLOW: Duration = Duration::from_secs(60);

/// The shortest sound that the model is given: 0.1 seconds. Less than 0.01 ends the whole
/// server, and less than this holds no word.
///
/// No silence is added to a short sound, as Moonshine needs: of 14 pieces of speech of 0.4 to 3
/// seconds, Parakeet wrote nothing for 2, and for 8 with a second of silence after them.
const SHORTEST_SAMPLES: usize = SAMPLE_RATE as usize / 10;

/// Reads samples, of which there are at least [`SHORTEST_SAMPLES`]. Blocks.
type ReadSamples = Arc<dyn Fn(&[f32]) -> String + Send + Sync>;

/// Writes down requests with Parakeet-TDT 0.6B v3.
pub struct ParakeetWriter {
    read: ReadSamples,
    /// Held while a turn is read: two at once would each take twice as long.
    reading: Arc<tokio::sync::Mutex<()>>,
    /// When it was too slow last.
    too_slow_at: Arc<Mutex<Option<Instant>>>,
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
        Ok(Self::reading_with(Arc::new(move |samples| {
            let stream = recogniser.create_stream();
            stream.accept_waveform(SAMPLE_RATE as i32, samples);
            recogniser.decode(&stream);
            stream
                .get_result()
                .map(|result| result.text.trim().to_string())
                .unwrap_or_default()
        })))
    }

    fn reading_with(read: ReadSamples) -> Self {
        Self {
            read,
            reading: Arc::default(),
            too_slow_at: Arc::default(),
        }
    }
}

/// An error while it rests.
fn check_rest(too_slow_at: &Mutex<Option<Instant>>) -> Result<(), PortError> {
    let too_slow_at = *too_slow_at.lock().unwrap();
    match too_slow_at {
        Some(at) if at.elapsed() < REST_WHEN_SLOW => Err(PortError::unavailable(
            "Parakeet was too slow on this server a moment ago.",
        )),
        _ => Ok(()),
    }
}

impl RequestWriter for ParakeetWriter {
    /// It reads a request as a whole, so sound that is still being said is kept until its end.
    fn write_down(&self, _language: String, sound: RequestSound) -> WrittenRequest {
        let (read, reading) = (self.read.clone(), self.reading.clone());
        let too_slow_at = self.too_slow_at.clone();
        // It runs by itself, also when nobody waits for the text yet.
        let mut work = JoinSet::new();
        work.spawn(async move {
            check_rest(&too_slow_at)?;
            let frames: Vec<AudioFrame> = match sound {
                RequestSound::Whole(frames) => frames,
                RequestSound::Live(frames) => frames.collect().await,
            };
            let samples: Vec<f32> = frames
                .iter()
                .flat_map(|frame| i16_to_f32(&frame.samples))
                .collect();
            if samples.len() < SHORTEST_SAMPLES {
                return Ok(String::new());
            }
            let turn = reading.lock_owned().await;
            check_rest(&too_slow_at)?;
            let text = tokio::task::spawn_blocking(move || {
                // Until it is read, also when that takes longer than is waited for.
                let _turn = turn;
                read(&samples)
            });
            match tokio::time::timeout(longest_wait(frames.len()), text).await {
                Ok(text) => {
                    text.map_err(|error| PortError::other(format!("Parakeet stopped: {error}")))
                }
                Err(_) => {
                    tracing::warn!(
                        "Parakeet was too slow: the small model writes down the requests for a minute"
                    );
                    *too_slow_at.lock().unwrap() = Some(Instant::now());
                    Err(PortError::unavailable(
                        "Parakeet is too slow on this server.",
                    ))
                }
            }
        });
        // Dropping the request drops the set, which stops the work.
        async move {
            match work.join_next().await {
                Some(Ok(text)) => text,
                _ => Err(PortError::other("Parakeet stopped")),
            }
        }
        .boxed()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::audio::{read_wav, to_frames};
    use crate::test_support::models_dir;

    /// The fewest frames that are read.
    const FEWEST: usize = 5;

    fn sound(frame_count: usize) -> RequestSound {
        RequestSound::Whole(vec![AudioFrame::silence(); frame_count])
    }

    #[tokio::test]
    async fn sound_too_short_for_a_word_never_reaches_the_model() {
        let writer = ParakeetWriter::reading_with(Arc::new(|_| panic!("it is too short")));
        for frame_count in [0, 1, FEWEST - 1] {
            let text = writer.write_down("en".into(), sound(frame_count)).await;
            assert_eq!(text.unwrap(), "");
        }
    }

    #[tokio::test]
    async fn turns_are_read_one_at_a_time() {
        let now_reading = AtomicUsize::new(0);
        let writer = ParakeetWriter::reading_with(Arc::new(move |samples| {
            assert_eq!(now_reading.fetch_add(1, Ordering::SeqCst), 0);
            std::thread::sleep(Duration::from_millis(5));
            now_reading.fetch_sub(1, Ordering::SeqCst);
            samples.len().to_string()
        }));
        let texts = [5, 6, 7].map(|count| writer.write_down("en".into(), sound(count)));
        let texts = futures::future::try_join_all(texts).await.unwrap();
        assert_eq!(texts, ["1600", "1920", "2240"]);
    }

    #[tokio::test(start_paused = true)]
    async fn one_that_is_too_slow_rests_for_a_minute() {
        let (go_on, wait) = std::sync::mpsc::channel::<()>();
        let (started, mut has_started) = tokio::sync::mpsc::unbounded_channel();
        let wait = Mutex::new(wait);
        let writer = ParakeetWriter::reading_with(Arc::new(move |_| {
            started.send(()).unwrap();
            wait.lock().unwrap().recv().unwrap();
            "done".to_string()
        }));
        let slow = writer.write_down("en".into(), sound(FEWEST));
        has_started.recv().await.unwrap();
        tokio::time::advance(longest_wait(FEWEST)).await;
        assert!(slow.await.unwrap_err().message.contains("too slow"));
        go_on.send(()).unwrap();

        let resting = writer.write_down("en".into(), sound(FEWEST)).await;
        assert!(resting.unwrap_err().message.contains("a moment ago"));
        tokio::time::advance(REST_WHEN_SLOW).await;
        go_on.send(()).unwrap();
        let again = writer.write_down("en".into(), sound(FEWEST)).await;
        assert_eq!(again.unwrap(), "done");
    }

    #[tokio::test]
    #[ignore = "needs models: see crates/voice/README.md"]
    async fn a_request_is_written_down_with_its_punctuation() {
        let folder = models_dir().join("sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8");
        let began = std::time::Instant::now();
        let writer = ParakeetWriter::new(&folder).unwrap();
        println!("loaded in {:?}", began.elapsed());
        let wav = models_dir().join("sherpa-onnx-moonshine-tiny-en-int8/test_wavs/0.wav");
        let recording = read_wav(&wav).unwrap();
        let frames = to_frames(&recording.samples);
        // Longer sound can take a small machine, such as that of CI, more than its limit.
        for seconds in [2, 6] {
            let part: Vec<AudioFrame> = frames.iter().cycle().take(seconds * 50).cloned().collect();
            let began = std::time::Instant::now();
            let text = writer
                .write_down("en".into(), RequestSound::Whole(part))
                .await
                .unwrap();
            println!("{seconds} s of sound in {:?}: {text}", began.elapsed());
            assert!(text.starts_with("After early nightfall"), "{text}");
        }
        // The shortest sound it is given is no error, which would end this process.
        let shortest = writer.write_down("en".into(), sound(FEWEST)).await;
        println!("the shortest: {:?}", shortest.unwrap());
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        println!(
            "{}",
            status.lines().find(|l| l.starts_with("VmHWM")).unwrap()
        );
    }
}
