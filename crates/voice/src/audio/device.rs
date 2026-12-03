//! The microphone and the speaker, through cpal. Behind the `device-sound` feature.
//!
//! A cpal stream cannot move between threads, so each one lives on a thread of
//! its own, which ends when the stream is no longer wanted.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use futures::channel::mpsc::{UnboundedSender, unbounded};
use heem_core::ports::sound::{PlaybackPosition, SoundIn, SoundOut};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SAMPLE_RATE};

use super::{LinearResampler, f32_to_i16};

fn device_error(error: cpal::Error) -> PortError {
    PortError::unavailable(format!("sound device: {error}"))
}

/// How often a stream thread looks whether it should end.
const POLL: Duration = Duration::from_millis(50);

/// The default microphone, as mono 16 kHz frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct DeviceSoundIn;

impl DeviceSoundIn {
    /// A microphone on the default input device.
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl SoundIn for DeviceSoundIn {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        let (frames_tx, frames_rx) = unbounded::<AudioFrame>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), PortError>>();
        std::thread::spawn(move || {
            let stream = match build_input(frames_tx.clone()) {
                Ok(stream) => {
                    let _ = ready_tx.send(Ok(()));
                    stream
                }
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                    return;
                }
            };
            while !frames_tx.is_closed() {
                std::thread::sleep(POLL);
            }
            drop(stream);
        });
        // Device start-up takes milliseconds, so a plain blocking `recv` is fine.
        ready_rx
            .recv()
            .map_err(|_| PortError::unavailable("sound device thread ended"))??;
        Ok(boxed(frames_rx))
    }
}

fn build_input(frames_tx: UnboundedSender<AudioFrame>) -> Result<cpal::Stream, PortError> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or_else(|| PortError::unavailable("no microphone"))?;
    let supported = device.default_input_config().map_err(device_error)?;
    match supported.sample_format() {
        SampleFormat::F32 => input_stream::<f32>(&device, &supported, frames_tx),
        SampleFormat::I16 => input_stream::<i16>(&device, &supported, frames_tx),
        other => Err(PortError::unavailable(format!(
            "microphone sample format {other:?} is not supported"
        ))),
    }
}

fn input_stream<T>(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    frames_tx: UnboundedSender<AudioFrame>,
) -> Result<cpal::Stream, PortError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(supported.channels());
    let mut resampler = LinearResampler::new(supported.sample_rate(), SAMPLE_RATE);
    let mut pending: Vec<i16> = Vec::new();
    let stream = device
        .build_input_stream::<T, _, _>(
            supported.config(),
            move |interleaved: &[T], _| {
                let mono: Vec<f32> = interleaved
                    .chunks(channels)
                    .map(|group| {
                        group.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / group.len() as f32
                    })
                    .collect();
                pending.extend(f32_to_i16(&resampler.push(&mono)));
                while pending.len() >= FRAME_SAMPLES {
                    let samples: Vec<i16> = pending.drain(..FRAME_SAMPLES).collect();
                    let _ = frames_tx.unbounded_send(AudioFrame { samples });
                }
            },
            |error| eprintln!("microphone error: {error}"),
            None,
        )
        .map_err(device_error)?;
    stream.play().map_err(device_error)?;
    Ok(stream)
}

/// What the speaker thread and the callers share.
struct OutputShared {
    /// 16 kHz samples waiting to be played.
    queue: Mutex<VecDeque<i16>>,
    /// 16 kHz samples handed to the device since the last stop.
    samples_played: AtomicU64,
    /// The device's reported output delay.
    output_delay_ms: AtomicU32,
    /// Set when the speaker is dropped.
    finished: AtomicBool,
}

/// The default speaker.
pub struct DeviceSoundOut {
    shared: Arc<OutputShared>,
}

impl DeviceSoundOut {
    /// A speaker on the default output device.
    pub fn new() -> Result<Self, PortError> {
        let shared = Arc::new(OutputShared {
            queue: Mutex::new(VecDeque::new()),
            samples_played: AtomicU64::new(0),
            output_delay_ms: AtomicU32::new(0),
            finished: AtomicBool::new(false),
        });
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), PortError>>();
        let thread_shared = Arc::clone(&shared);
        std::thread::spawn(move || {
            let stream = match build_output(&thread_shared) {
                Ok(stream) => {
                    let _ = ready_tx.send(Ok(()));
                    stream
                }
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                    return;
                }
            };
            while !thread_shared.finished.load(Ordering::Relaxed) {
                std::thread::sleep(POLL);
            }
            drop(stream);
        });
        ready_rx
            .recv()
            .map_err(|_| PortError::unavailable("sound device thread ended"))??;
        Ok(Self { shared })
    }
}

impl Drop for DeviceSoundOut {
    fn drop(&mut self) {
        self.shared.finished.store(true, Ordering::Relaxed);
    }
}

#[async_trait::async_trait]
impl SoundOut for DeviceSoundOut {
    async fn play(&self, frames: Vec<AudioFrame>) -> Result<(), PortError> {
        let mut queue = self.shared.queue.lock().expect("sound queue lock");
        for frame in frames {
            queue.extend(frame.samples);
        }
        Ok(())
    }

    async fn stop(&self) {
        self.shared.queue.lock().expect("sound queue lock").clear();
        self.shared.samples_played.store(0, Ordering::Relaxed);
    }

    fn position(&self) -> PlaybackPosition {
        PlaybackPosition {
            samples_played: self.shared.samples_played.load(Ordering::Relaxed),
            output_delay_ms: self.shared.output_delay_ms.load(Ordering::Relaxed),
        }
    }
}

fn build_output(shared: &Arc<OutputShared>) -> Result<cpal::Stream, PortError> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| PortError::unavailable("no speaker"))?;
    let supported = device.default_output_config().map_err(device_error)?;
    match supported.sample_format() {
        SampleFormat::F32 => output_stream::<f32>(&device, &supported, shared),
        SampleFormat::I16 => output_stream::<i16>(&device, &supported, shared),
        other => Err(PortError::unavailable(format!(
            "speaker sample format {other:?} is not supported"
        ))),
    }
}

fn output_stream<T>(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    shared: &Arc<OutputShared>,
) -> Result<cpal::Stream, PortError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(supported.channels());
    // How many 16 kHz samples one device sample uses up.
    let step = f64::from(SAMPLE_RATE) / f64::from(supported.sample_rate());
    let shared = Arc::clone(shared);
    let mut fraction = 0.0f64;
    let stream = device
        .build_output_stream::<T, _, _>(
            supported.config(),
            move |out: &mut [T], info| {
                let delay = info
                    .timestamp()
                    .playback
                    .saturating_duration_since(info.timestamp().callback);
                shared
                    .output_delay_ms
                    .store(delay.as_millis() as u32, Ordering::Relaxed);
                let mut queue = shared.queue.lock().expect("sound queue lock");
                let mut consumed = 0u64;
                for group in out.chunks_mut(channels) {
                    let current = queue
                        .front()
                        .copied()
                        .map_or(0.0, |s| f32::from(s) / 32768.0);
                    let next = queue
                        .get(1)
                        .copied()
                        .map_or(current, |s| f32::from(s) / 32768.0);
                    let value = T::from_sample(current + (next - current) * fraction as f32);
                    group.fill(value);
                    if queue.is_empty() {
                        fraction = 0.0;
                        continue;
                    }
                    fraction += step;
                    while fraction >= 1.0 && queue.pop_front().is_some() {
                        fraction -= 1.0;
                        consumed += 1;
                    }
                }
                shared.samples_played.fetch_add(consumed, Ordering::Relaxed);
            },
            |error| eprintln!("speaker error: {error}"),
            None,
        )
        .map_err(device_error)?;
    stream.play().map_err(device_error)?;
    Ok(stream)
}
