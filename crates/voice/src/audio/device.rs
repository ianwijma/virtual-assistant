//! The microphone and the speaker, through cpal. Behind the `device-sound` feature.
//!
//! A cpal stream cannot move between threads, so each one lives on a thread of
//! its own, which ends when the stream is no longer wanted.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use heem_core::ports::sound::{PlaybackPosition, SoundIn, SoundOut};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SAMPLE_RATE};

use super::{LinearResampler, f32_to_i16};

/// A refused access is `Refused`, a missing device is `NotFound`, anything
/// else is `Unavailable`. The enrolment recorder tells the person which.
fn device_error(error: cpal::Error) -> PortError {
    let message = format!("sound device: {error}");
    match error.kind() {
        cpal::ErrorKind::PermissionDenied => PortError::refused(message),
        cpal::ErrorKind::DeviceNotAvailable => PortError::not_found(message),
        _ => PortError::unavailable(message),
    }
}

/// How often a stream thread looks whether it should end.
const POLL: Duration = Duration::from_millis(50);

/// The capture generation: a number its owner raises at every boundary after
/// which sound from before must not be used (the enrolment recorder's run
/// start and end). The microphone only reads it.
pub type CaptureGeneration = Arc<AtomicU64>;

/// A frame and the capture generation its samples arrived under.
type Stamped = (u64, AudioFrame);

/// The default microphone, as mono 16 kHz frames.
///
/// Each frame is stamped in the capture callback with the capture generation
/// its samples arrived under. At a change the callback drops the partial frame,
/// the resampler's carry and the buffer that spans the change, so no frame
/// holds sound from both sides of a boundary. The stream drops a frame whose
/// stamp is not the current generation when it is read, so a frame from before
/// a boundary never comes out after it.
#[derive(Clone, Debug, Default)]
pub struct DeviceSoundIn {
    capture_generation: CaptureGeneration,
}

impl DeviceSoundIn {
    /// A microphone on the default input device.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stamp the frames with `generation`, which its owner raises at each
    /// boundary.
    pub fn with_capture_generation(mut self, generation: CaptureGeneration) -> Self {
        self.capture_generation = generation;
        self
    }
}

#[async_trait::async_trait]
impl SoundIn for DeviceSoundIn {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        let (frames_tx, frames_rx) = unbounded::<Stamped>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), PortError>>();
        let stamp = self.capture_generation.clone();
        std::thread::spawn(move || {
            // Set by the stream's error callback when the device is gone.
            let failed = Arc::new(AtomicBool::new(false));
            let stream = match build_input(frames_tx.clone(), stamp, failed.clone()) {
                Ok(stream) => {
                    let _ = ready_tx.send(Ok(()));
                    stream
                }
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                    return;
                }
            };
            // A failed stream ends the frames, so the voice hears that the
            // microphone is gone (and a recording run fails).
            while !frames_tx.is_closed() && !failed.load(Ordering::Relaxed) {
                std::thread::sleep(POLL);
            }
            drop(stream);
        });
        // Device start-up takes milliseconds, so a plain blocking `recv` is fine.
        ready_rx
            .recv()
            .map_err(|_| PortError::unavailable("sound device thread ended"))??;
        let current = self.capture_generation.clone();
        Ok(boxed(frames_rx.filter_map(move |(captured_in, frame)| {
            let fresh = captured_in == current.load(Ordering::Acquire);
            std::future::ready(fresh.then_some(frame))
        })))
    }
}

fn build_input(
    frames_tx: UnboundedSender<Stamped>,
    capture_generation: CaptureGeneration,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, PortError> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or_else(|| PortError::not_found("no microphone"))?;
    let supported = device.default_input_config().map_err(device_error)?;
    match supported.sample_format() {
        SampleFormat::F32 => {
            input_stream::<f32>(&device, &supported, frames_tx, capture_generation, failed)
        }
        SampleFormat::I16 => {
            input_stream::<i16>(&device, &supported, frames_tx, capture_generation, failed)
        }
        other => Err(PortError::unavailable(format!(
            "microphone sample format {other:?} is not supported"
        ))),
    }
}

fn input_stream<T>(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    frames_tx: UnboundedSender<Stamped>,
    capture_generation: CaptureGeneration,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, PortError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(supported.channels());
    let device_rate = supported.sample_rate();
    let mut resampler = LinearResampler::new(device_rate, SAMPLE_RATE);
    let mut pending: Vec<i16> = Vec::new();
    let mut stamped = capture_generation.load(Ordering::Acquire);
    // When the last boundary was seen: a buffer captured before it may still
    // come (the host queues some) and is dropped.
    let mut boundary: Option<cpal::StreamInstant> = None;
    let stream = device
        .build_input_stream::<T, _, _>(
            supported.config(),
            move |interleaved: &[T], info: &cpal::InputCallbackInfo| {
                let timestamp = info.timestamp();
                let generation = capture_generation.load(Ordering::Acquire);
                if generation != stamped {
                    // A boundary: nothing from before it goes into a frame
                    // after it, and this buffer may hold sound from both sides.
                    stamped = generation;
                    boundary = Some(timestamp.callback);
                    pending.clear();
                    resampler = LinearResampler::new(device_rate, SAMPLE_RATE);
                    return;
                }
                if boundary.is_some_and(|seen| timestamp.capture < seen) {
                    return;
                }
                let mono: Vec<f32> = interleaved
                    .chunks(channels)
                    .map(|group| {
                        group.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / group.len() as f32
                    })
                    .collect();
                pending.extend(f32_to_i16(&resampler.push(&mono)));
                while pending.len() >= FRAME_SAMPLES {
                    let samples: Vec<i16> = pending.drain(..FRAME_SAMPLES).collect();
                    let _ = frames_tx.unbounded_send((stamped, AudioFrame { samples }));
                }
            },
            move |error| {
                eprintln!("microphone error: {error}");
                // The device is gone or the stream must be rebuilt.
                if matches!(
                    error.kind(),
                    cpal::ErrorKind::DeviceNotAvailable
                        | cpal::ErrorKind::StreamInvalidated
                        | cpal::ErrorKind::HostUnavailable
                ) {
                    failed.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(device_error)?;
    stream.play().map_err(device_error)?;
    Ok(stream)
}

/// A stretch of samples handed to the device in one callback.
struct Handed {
    /// When the device starts to play the first of them.
    starts_at: Instant,
    /// How long the device takes to play them.
    length: Duration,
    /// How many 16 kHz samples of the queue they used up.
    samples: u64,
}

/// What has been handed to the device, and when it is really heard.
#[derive(Default)]
struct Timeline {
    /// Samples fully played already.
    heard_before: u64,
    /// What was handed over and may still be playing.
    handed: VecDeque<Handed>,
}

impl Timeline {
    /// Fold the stretches that are done at `now` into `heard_before`.
    fn settle(&mut self, now: Instant) {
        while let Some(front) = self.handed.front() {
            if front.starts_at + front.length > now {
                break;
            }
            self.heard_before += front.samples;
            self.handed.pop_front();
        }
    }

    /// The samples heard at `now`: a stretch counts for the part of its
    /// duration that has passed since it started to play.
    fn heard_at(&mut self, now: Instant) -> u64 {
        self.settle(now);
        let partial: f64 = self
            .handed
            .iter()
            .filter(|handed| handed.starts_at < now)
            .map(|handed| {
                let passed = now.duration_since(handed.starts_at).as_secs_f64();
                handed.samples as f64 * (passed / handed.length.as_secs_f64()).min(1.0)
            })
            .sum();
        self.heard_before + partial as u64
    }
}

/// What the speaker thread and the callers share.
struct OutputShared {
    /// 16 kHz samples waiting to be played.
    queue: Mutex<VecDeque<i16>>,
    /// The samples handed to the device since the last stop, with the time
    /// each is heard.
    timeline: Mutex<Timeline>,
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
            timeline: Mutex::new(Timeline::default()),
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

    async fn stop(&self) -> PlaybackPosition {
        let mut queue = self.shared.queue.lock().expect("sound queue lock");
        let mut timeline = self.shared.timeline.lock().expect("sound timeline lock");
        // Everything already handed to the device is still heard, so it counts.
        let now = Instant::now();
        timeline.settle(now);
        let handed: u64 = timeline.handed.iter().map(|handed| handed.samples).sum();
        let samples_played = (timeline.heard_before + handed).max(timeline.heard_at(now));
        queue.clear();
        *timeline = Timeline::default();
        PlaybackPosition {
            samples_played,
            output_delay_ms: 0,
        }
    }

    /// `samples_played` is what the person has really heard by now, so the
    /// output delay is already counted in it.
    fn position(&self) -> PlaybackPosition {
        PlaybackPosition {
            samples_played: self
                .shared
                .timeline
                .lock()
                .expect("sound timeline lock")
                .heard_at(Instant::now()),
            // `samples_played` already counts what was heard.
            output_delay_ms: 0,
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
    let device_rate = f64::from(supported.sample_rate());
    let step = f64::from(SAMPLE_RATE) / device_rate;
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
                // Frames that really took samples, not the silence after a dry queue.
                let mut played_frames = 0usize;
                for group in out.chunks_mut(channels) {
                    if !queue.is_empty() {
                        played_frames += 1;
                    }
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
                if consumed > 0 {
                    let now = Instant::now();
                    let mut timeline = shared.timeline.lock().expect("sound timeline lock");
                    timeline.settle(now);
                    // The buffer reaches the speaker after `delay`, and then
                    // takes as long to play as its frames at the device rate.
                    timeline.handed.push_back(Handed {
                        starts_at: now + delay,
                        length: Duration::from_secs_f64(played_frames as f64 / device_rate),
                        samples: consumed,
                    });
                }
            },
            |error| eprintln!("speaker error: {error}"),
            None,
        )
        .map_err(device_error)?;
    stream.play().map_err(device_error)?;
    Ok(stream)
}
