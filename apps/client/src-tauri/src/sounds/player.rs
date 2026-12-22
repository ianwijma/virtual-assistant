//! Decides when the app's own sounds play, and plays them on the voice's
//! second speaker (`voice::OwnSoundSender`).

use std::io::Cursor;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use heem_protocol::notifications::Arrival;
use heem_protocol::voice::DeviceState;
use heem_voice::audio::{f32_to_i16, i16_to_f32, resample};

use super::listening_edge::ListeningEdge;
use super::settings::AlertSettings;

/// The rate the voice plays at.
const SPEAKER_RATE: u32 = 16_000;

static NOTIFICATION_WAV: &[u8] =
    include_bytes!("../../../../../packages/assets/sounds/notification.wav");
static LISTENING_WAV: &[u8] = include_bytes!("../../../../../packages/assets/sounds/listening.wav");

pub struct Sounds {
    notification: Vec<i16>,
    listening: Vec<i16>,
    /// Plays samples on the second speaker.
    play: Box<dyn Fn(Vec<i16>) + Send + Sync>,
    /// This device's settings, read each time a sound is due.
    settings: Box<dyn Fn() -> AlertSettings + Send + Sync>,
    edge: Mutex<ListeningEdge>,
    /// The notification sound plays until then.
    notification_ends: Mutex<Instant>,
}

impl Sounds {
    pub fn new(
        play: impl Fn(Vec<i16>) + Send + Sync + 'static,
        settings: impl Fn() -> AlertSettings + Send + Sync + 'static,
    ) -> Result<Self, hound::Error> {
        Ok(Self {
            notification: decode(NOTIFICATION_WAV)?,
            listening: decode(LISTENING_WAV)?,
            play: Box::new(play),
            settings: Box::new(settings),
            edge: Mutex::default(),
            notification_ends: Mutex::new(Instant::now()),
        })
    }

    /// A delivery is shown for the first time. `silent` plays nothing;
    /// `sound` and `spoken` play when other sounds are on (the desktop
    /// speaks nothing yet). One that arrives while the sound plays is
    /// dropped.
    pub fn notification(&self, arrival: Arrival) {
        if arrival == Arrival::Silent || !(self.settings)().other_sounds {
            return;
        }
        let now = Instant::now();
        let mut ends = self
            .notification_ends
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if now < *ends {
            return;
        }
        *ends = now + Duration::from_secs_f64(self.notification.len() as f64 / 16_000.0);
        drop(ends);
        (self.play)(self.notification.clone());
    }

    /// A `voice.state` from the server: the tone for an assistant that
    /// starts to listen, when conversation sounds are on.
    pub fn voice_state(&self, state: DeviceState, muted: bool) {
        let starts = self
            .edge
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .on_state(state, muted);
        if starts && (self.settings)().conversation_sounds {
            (self.play)(self.listening.clone());
        }
    }

    /// The connection's session ended.
    pub fn session_ended(&self) {
        self.edge
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .on_session_ended();
    }
}

/// The page's first delivery of a notification asks for its sound.
#[tauri::command]
pub fn notification_sound(arrival: Arrival, sounds: tauri::State<'_, Sounds>) {
    sounds.notification(arrival);
}

/// A 16-bit WAV as mono samples at the speaker's rate.
fn decode(bytes: &'static [u8]) -> Result<Vec<i16>, hound::Error> {
    let mut reader = hound::WavReader::new(Cursor::new(bytes))?;
    let spec = reader.spec();
    let channels = usize::from(spec.channels.max(1));
    let all = reader.samples::<i16>().collect::<Result<Vec<_>, _>>()?;
    let mono: Vec<i16> = all
        .chunks(channels)
        .map(|frame| {
            let sum: i32 = frame.iter().map(|&sample| i32::from(sample)).sum();
            (sum / frame.len() as i32) as i16
        })
        .collect();
    let resampled = resample(&i16_to_f32(&mono), spec.sample_rate, SPEAKER_RATE);
    Ok(f32_to_i16(&resampled))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn sounds(settings: AlertSettings) -> (Sounds, Arc<AtomicUsize>) {
        let played = Arc::new(AtomicUsize::new(0));
        let counted = played.clone();
        let sounds = Sounds::new(
            move |_| {
                counted.fetch_add(1, Ordering::SeqCst);
            },
            move || settings.clone(),
        )
        .unwrap();
        (sounds, played)
    }

    #[test]
    fn the_arrival_and_the_setting_decide_whether_a_notification_sounds() {
        for (arrival, other_sounds, expected) in [
            (Arrival::Silent, true, 0),
            (Arrival::Sound, true, 1),
            (Arrival::Spoken, true, 1),
            (Arrival::Sound, false, 0),
            (Arrival::Spoken, false, 0),
        ] {
            let (sounds, played) = sounds(AlertSettings {
                other_sounds,
                ..AlertSettings::default()
            });
            sounds.notification(arrival);
            assert_eq!(played.load(Ordering::SeqCst), expected, "{arrival:?}");
        }
    }

    #[test]
    fn a_notification_that_arrives_while_the_sound_plays_is_dropped() {
        let (sounds, played) = sounds(AlertSettings::default());
        sounds.notification(Arrival::Sound);
        sounds.notification(Arrival::Sound);
        assert_eq!(played.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_listening_tone_follows_the_edge_and_the_setting() {
        for (conversation_sounds, expected) in [(false, 0), (true, 1)] {
            let (sounds, played) = sounds(AlertSettings {
                conversation_sounds,
                ..AlertSettings::default()
            });
            sounds.voice_state(DeviceState::Listening, false);
            sounds.voice_state(DeviceState::Listening, false);
            assert_eq!(played.load(Ordering::SeqCst), expected);
        }
    }
}
