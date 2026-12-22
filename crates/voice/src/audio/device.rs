//! The microphone and the speaker, through cpal. Behind the `device-sound` feature.
//!
//! A cpal stream cannot move between threads, so each one lives on a thread of
//! its own, which ends when the stream is no longer wanted.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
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

/// Where the chosen microphone's device id comes from. Asked each time the
/// microphone opens. `None` or an empty id means the system default.
pub type ChosenMicrophone = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// An input device the sound library lists. Its id is the library's own
/// (`host:device`, for example `alsa:hw:CARD=Mic,DEV=0`; the endpoint id on
/// Windows, the device UID on macOS), so two inputs with the same name differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputDevice {
    pub microphone_device_id: String,
    pub microphone_name: String,
}

/// The input devices, as the sound library lists them.
pub fn input_devices() -> Vec<InputDevice> {
    let Ok(devices) = cpal::default_host().input_devices() else {
        return Vec::new();
    };
    devices
        .filter_map(|device| {
            Some(InputDevice {
                microphone_device_id: device.id().ok()?.to_string(),
                microphone_name: device.description().ok()?.name().to_string(),
            })
        })
        .collect()
}

/// The microphone, as mono 16 kHz frames: the chosen input, or the default one.
#[derive(Clone, Default)]
pub struct DeviceSoundIn {
    chosen: Option<ChosenMicrophone>,
}

impl DeviceSoundIn {
    /// A microphone on the default input device.
    pub fn new() -> Self {
        Self { chosen: None }
    }

    /// Open the input with the device id `chosen` gives each time the
    /// microphone opens; the default input when it gives none or the input is
    /// gone.
    pub fn with_chosen_device(mut self, chosen: ChosenMicrophone) -> Self {
        self.chosen = Some(chosen);
        self
    }
}

#[async_trait::async_trait]
impl SoundIn for DeviceSoundIn {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        let (frames_tx, frames_rx) = unbounded::<AudioFrame>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), PortError>>();
        let chosen_id = self.chosen.as_ref().and_then(|chosen| chosen());
        std::thread::spawn(move || {
            // Set by the stream's error callback when the device is gone.
            let failed = Arc::new(AtomicBool::new(false));
            let stream = match build_input(frames_tx.clone(), chosen_id.as_deref(), failed.clone())
            {
                Ok(stream) => {
                    let _ = ready_tx.send(Ok(()));
                    stream
                }
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                    return;
                }
            };
            // A failed stream ends the frames, so the voice can open it again
            // (on the default input when the chosen one is gone).
            while !frames_tx.is_closed() && !failed.load(Ordering::Relaxed) {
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

fn build_input(
    frames_tx: UnboundedSender<AudioFrame>,
    chosen_id: Option<&str>,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, PortError> {
    let host = cpal::default_host();
    let chosen = chosen_id
        .filter(|id| !id.is_empty())
        .and_then(|id| id.parse::<cpal::DeviceId>().ok())
        .and_then(|id| host.device_by_id(&id));
    let device = chosen
        .or_else(|| host.default_input_device())
        .ok_or_else(|| PortError::not_found("no microphone"))?;
    let supported = device.default_input_config().map_err(device_error)?;
    match supported.sample_format() {
        SampleFormat::F32 => input_stream::<f32>(&device, &supported, frames_tx, failed),
        SampleFormat::I16 => input_stream::<i16>(&device, &supported, frames_tx, failed),
        other => Err(PortError::unavailable(format!(
            "microphone sample format {other:?} is not supported"
        ))),
    }
}

fn input_stream<T>(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    frames_tx: UnboundedSender<AudioFrame>,
    failed: Arc<AtomicBool>,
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
