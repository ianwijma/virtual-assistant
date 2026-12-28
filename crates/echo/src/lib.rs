//! Echo cancelling: the device's own voice is taken out of the microphone.
//!
//! The speaker plays the answer and the microphone hears it again. Without
//! this, the device cannot tell its own voice from the person, and a spoken
//! "stop" is lost under the answer. [`EchoCanceller`] is told exactly what the
//! speaker plays, and removes that from each microphone frame.
//!
//! It uses the `sonora` crate (a Rust port of WebRTC's AEC3). This crate has
//! no speech models, so it also builds for the phone.

use heem_core::ports::PortError;
use heem_protocol::audio::{
    AudioFrame, FRAME_SAMPLES, SAMPLE_RATE, SPEECH_FRAME_SAMPLES, SPEECH_SAMPLE_RATE,
};
use sonora::config::EchoCanceller as EchoCancellerSettings;
use sonora::config::EchoCanceller3Config;
use sonora::{AudioProcessing, Config, StreamConfig};

/// How much the suppressor may raise its gain in one 4 ms block (default 2).
///
/// While the device's echo plays, sonora holds its gain at the floor, 1e-5.
/// With the default it can only double per block, so a word that starts over
/// the echo loses its first 100 to 200 ms: the "s" and "t" of "stop" came
/// out 20 to 28 dB down, and the speech model heard nothing. Opening in one
/// or two blocks raised recognised "stop" clips from 211 to 346 of 768
/// (12 clips, 4 offsets, 2 levels, 4 simulated rooms, 2 answer voices; 728
/// with no echo at all), with no echo text and no false pause in any
/// echo-only run. See `get_max_gain` in sonora-aec3 `suppression_gain.rs`.
///
/// Trusting the echo filter more (`erle`) added about 2 % but once let the
/// echo cause a false pause, and sonora's output before its suppressor
/// (through `sonora-aec3`) leaks the answer as text, so neither is used.
const GAIN_RISE_PER_BLOCK: f32 = 30.0;

/// The gain the suppressor may jump to first, when it leaves the floor
/// (default 1e-5). Set with [`GAIN_RISE_PER_BLOCK`], for the same reason.
const GAIN_FIRST_RISE: f32 = 0.1;

/// How many bands above 2 kHz cap the gain of every higher band (default 1).
///
/// With the cap, the gain above 2 kHz can never be higher than at 2 kHz, so
/// the "s" of "stop" stays muted however fast the gain opens. Without it,
/// and with the high-band mask below, recognised "stop" clips rose from 338
/// to 445 of 768. The 338 is the faster gain rise alone, measured again in
/// the same round with a fixed answer (346 in the round before). The
/// echo-only runs gave no echo text, stop or wake. Both settings gave one
/// false pause there; sonora's defaults gave none. See
/// `limit_high_frequency_gains` in sonora-aec3 `suppression_gain.rs`.
const HIGH_BANDS_CAPPING_GAIN: i32 = 0;

/// How much echo, against the voice, the high bands let through untouched
/// and from where they suppress down to sonora's floor (defaults 0.07 and
/// 0.1).
const HIGH_BAND_TRANSPARENT: f32 = 0.1;
/// See [`HIGH_BAND_TRANSPARENT`].
const HIGH_BAND_SUPPRESS: f32 = 0.3;

/// Samples in the 10 ms chunk of the microphone that sonora works on.
const CHUNK_SAMPLES: usize = FRAME_SAMPLES / 2;

/// Samples in the 10 ms chunk of the speaker. Sonora brings it to the microphone's rate.
const PLAYED_CHUNK_SAMPLES: usize = SPEECH_FRAME_SAMPLES / 2;

/// Played frames that sonora keeps for the echo search: 167 blocks of 4 ms,
/// 668 ms, which is 33 frames of 20 ms. The number comes from sonora-aec3
/// 0.3.0, `get_render_delay_buffer_size` in `common.rs` with the default
/// config: (16 * (24 * 5 + 32 + 1) / 16) + 13 + 1 blocks. Played frames
/// waiting beyond this are overwritten, so they are not counted.
pub const RENDER_BUFFER_FRAMES: usize = 33;

/// Removes the sound the device plays from the sound the microphone hears.
pub struct EchoCanceller {
    processing: AudioProcessing,
    /// Played frames pushed that no microphone frame has used yet. When a
    /// microphone frame comes and this is zero, the played side is behind
    /// and a silent frame takes the missing frame's place.
    played_ahead: usize,
    /// Played frames handed to sonora, silence included.
    played_fed: usize,
}

impl EchoCanceller {
    /// A canceller for mono sound: the microphone's and the speech's, each at its own rate.
    pub fn new() -> Result<Self, PortError> {
        // Only the echo canceller is on. Noise suppression and gain control
        // stay off: they change the sound the speech model hears, and sonora
        // does not need them to cancel echo. Its suppressor opens faster than
        // the default, see `GAIN_RISE_PER_BLOCK`.
        let mut settings = EchoCanceller3Config::default();
        settings.suppressor.normal_tuning.max_inc_factor = GAIN_RISE_PER_BLOCK;
        settings.suppressor.nearend_tuning.max_inc_factor = GAIN_RISE_PER_BLOCK;
        settings.suppressor.floor_first_increase = GAIN_FIRST_RISE;
        settings
            .suppressor
            .high_frequency_suppression
            .bands_in_limiting_gain = HIGH_BANDS_CAPPING_GAIN;
        settings.suppressor.normal_tuning.mask_hf.enr_transparent = HIGH_BAND_TRANSPARENT;
        settings.suppressor.normal_tuning.mask_hf.enr_suppress = HIGH_BAND_SUPPRESS;
        let config = Config {
            echo_canceller: Some(EchoCancellerSettings::default()),
            ..Config::default()
        };
        let processing = AudioProcessing::builder()
            .config(config)
            .echo_canceller3_config(settings)
            .capture_config(StreamConfig::new(SAMPLE_RATE, 1))
            .render_config(StreamConfig::new(SPEECH_SAMPLE_RATE, 1))
            .build();
        Ok(Self {
            processing,
            played_ahead: 0,
            played_fed: 0,
        })
    }

    /// Tell the canceller what the speaker plays now: the 20 ms frame of
    /// speech that goes to the speaker.
    ///
    /// The feed must be continuous at the capture cadence: one frame for
    /// every microphone frame, silence included. Call this for every frame
    /// the speaker plays, before [`clean`] gets the microphone frame of the
    /// same moment. Skipping the pauses between replies starves the
    /// canceller and resets its delay estimate, so echo leaks at the start of
    /// the next reply. As a safety net, [`clean`] feeds a silent frame when
    /// nothing was pushed for its microphone frame. A frame of the wrong
    /// length is ignored.
    ///
    /// [`clean`]: EchoCanceller::clean
    pub fn push_played(&mut self, frame: &AudioFrame) {
        if frame.samples.len() != SPEECH_FRAME_SAMPLES {
            return;
        }
        self.played_ahead = (self.played_ahead + 1).min(RENDER_BUFFER_FRAMES);
        self.feed_played(&frame.samples);
    }

    fn feed_played(&mut self, samples: &[i16]) {
        self.played_fed += 1;
        let mut unused = [0_i16; PLAYED_CHUNK_SAMPLES];
        let (chunks, _) = samples.as_chunks::<PLAYED_CHUNK_SAMPLES>();
        for chunk in chunks {
            // The played sound is not changed, and the only errors are for a
            // wrong format, which the length check above rules out.
            let _ = self.processing.process_render_i16(chunk, &mut unused);
        }
    }

    /// The 20 ms microphone frame with the device's own voice removed.
    ///
    /// A frame of the wrong length comes back unchanged. Each microphone frame
    /// uses up one pushed played frame. When none is left over, a silent one
    /// is fed in its place, so the played side never falls behind.
    pub fn clean(&mut self, frame: &AudioFrame) -> AudioFrame {
        if frame.samples.len() != FRAME_SAMPLES {
            return frame.clone();
        }
        if self.played_ahead == 0 {
            self.feed_played(&[0_i16; SPEECH_FRAME_SAMPLES]);
        } else {
            self.played_ahead -= 1;
        }
        let mut samples = vec![0_i16; FRAME_SAMPLES];
        let (heard_chunks, _) = frame.samples.as_chunks::<CHUNK_SAMPLES>();
        let (cleaned_chunks, _) = samples.as_chunks_mut::<CHUNK_SAMPLES>();
        for (heard, cleaned) in heard_chunks.iter().zip(cleaned_chunks) {
            if self.processing.process_capture_i16(heard, cleaned).is_err() {
                cleaned.copy_from_slice(heard);
            }
        }
        AudioFrame { samples }
    }

    /// Played frames handed to sonora so far, silence included. For tests.
    #[doc(hidden)]
    pub fn played_frames_fed(&self) -> usize {
        self.played_fed
    }

    /// Played frames pushed that no microphone frame has used yet. For tests.
    #[doc(hidden)]
    pub fn played_frames_waiting(&self) -> usize {
        self.played_ahead
    }
}
