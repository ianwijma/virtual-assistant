//! Decides when the app's own sounds play, and plays them on the voice's
//! second speaker (`voice::OwnSoundSender`).

use std::io::Cursor;
use std::sync::{Arc, Mutex, mpsc};

use heem_protocol::Envelope;
use heem_protocol::notifications::Arrival;
use heem_protocol::voice::{DeviceState, VoiceState};
use heem_voice::audio::{f32_to_i16, i16_to_f32, resample};

use super::listening_edge::ListeningEdge;
use super::settings::AlertSettings;
use crate::voice::OwnSoundKind;

/// The rate the voice plays at.
const SPEAKER_RATE: u32 = 16_000;

static NOTIFICATION_WAV: &[u8] =
    include_bytes!("../../../../../packages/assets/sounds/notification.wav");
static LISTENING_WAV: &[u8] = include_bytes!("../../../../../packages/assets/sounds/listening.wav");
static ALARM_WAV: &[u8] = include_bytes!("../../../../../packages/assets/sounds/alarm.wav");

type Job = Box<dyn FnOnce() + Send>;

/// What the worker thread uses.
struct Player {
    notification: Vec<i16>,
    listening: Vec<i16>,
    alarm: Vec<i16>,
    /// Plays samples on the second speaker. The voice loop drops a
    /// notification while an earlier one is still heard.
    play: Box<dyn Fn(OwnSoundKind, Vec<i16>) + Send + Sync>,
    /// This device's settings, read each time a sound is due.
    settings: Box<dyn Fn() -> AlertSettings + Send + Sync>,
}

pub struct Sounds {
    player: Arc<Player>,
    edge: Mutex<ListeningEdge>,
    /// The settings are read in SQLite, which a sync transaction can hold up,
    /// so the read and the play run on one thread of their own: not on the
    /// relay's task, which carries the voice frames. One thread keeps the
    /// sounds in the order they came.
    jobs: mpsc::Sender<Job>,
}

impl Sounds {
    pub fn new(
        play: impl Fn(OwnSoundKind, Vec<i16>) + Send + Sync + 'static,
        settings: impl Fn() -> AlertSettings + Send + Sync + 'static,
    ) -> Result<Self, hound::Error> {
        let (jobs, queue) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("heem-own-sounds".into())
            .spawn(move || {
                for job in queue {
                    job();
                }
            })
            .expect("could not start the own sounds thread");
        Ok(Self {
            player: Arc::new(Player {
                notification: decode(NOTIFICATION_WAV)?,
                listening: decode(LISTENING_WAV)?,
                alarm: decode(ALARM_WAV)?,
                play: Box::new(play),
                settings: Box::new(settings),
            }),
            edge: Mutex::default(),
            jobs,
        })
    }

    fn later(&self, job: impl FnOnce(&Player) + Send + 'static) {
        let player = self.player.clone();
        // The thread ends only when this is dropped.
        let _ = self.jobs.send(Box::new(move || job(&player)));
    }

    /// A delivery is shown for the first time. `sound` plays when other sounds
    /// are on. `silent` plays nothing, and neither does `spoken`: the server
    /// speaks it (decision 1519). The voice drops one that arrives while the
    /// sound of an earlier one is still heard.
    pub fn notification(&self, arrival: Arrival) {
        if arrival != Arrival::Sound {
            return;
        }
        self.later(|player| {
            if (player.settings)().other_sounds {
                (player.play)(OwnSoundKind::Notification, player.notification.clone());
            }
        });
    }

    /// A `voice.state` from the server: the tone for an assistant that
    /// starts to listen, when conversation sounds are on. The edge is
    /// decided here, in order; the settings are read when the tone is due.
    pub fn voice_state(&self, state: DeviceState, muted: bool) {
        let starts = self
            .edge
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .on_state(state, muted);
        if starts {
            self.later(|player| {
                if (player.settings)().conversation_sounds {
                    (player.play)(OwnSoundKind::Listening, player.listening.clone());
                }
            });
        }
    }

    /// Another device sent a clipboard item here: the notification sound, when
    /// other sounds and the sound of a sent item are both on.
    pub fn clipboard_arrival(&self) {
        self.later(|player| {
            let settings = (player.settings)();
            if settings.other_sounds && settings.clipboard_arrival_sound {
                (player.play)(OwnSoundKind::Notification, player.notification.clone());
            }
        });
    }

    /// The alarm sound of a ringing timer, once. No setting turns it off
    /// (decision 558).
    pub fn alarm(&self) {
        self.later(|player| (player.play)(OwnSoundKind::Alarm, player.alarm.clone()));
    }

    /// Wait until what was handed over so far has been done.
    #[cfg(test)]
    fn wait_idle(&self) {
        let (done, wait) = mpsc::channel();
        let _ = self.jobs.send(Box::new(move || {
            let _ = done.send(());
        }));
        let _ = wait.recv();
    }

    /// Any text message of the server; only a `voice.state` is used.
    pub fn on_server_text(&self, text: &str) {
        if let Ok(envelope) = Envelope::from_json(text)
            && let Some(Ok(VoiceState { state, muted, .. })) = envelope.decode::<VoiceState>()
        {
            self.voice_state(state, muted);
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
pub fn notification_sound(arrival: Arrival, app: tauri::AppHandle) {
    // Without the state (the sounds could not be set up) nothing plays.
    if let Some(sounds) = tauri::Manager::try_state::<Arc<Sounds>>(&app) {
        sounds.notification(arrival);
    }
}

/// The page shows the card of a sent clipboard item and asks for its sound.
#[tauri::command]
pub fn clipboard_arrival_sound(app: tauri::AppHandle) {
    if let Some(sounds) = tauri::Manager::try_state::<Arc<Sounds>>(&app) {
        sounds.clipboard_arrival();
    }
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
            move |_, _| {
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
            (Arrival::Spoken, true, 0),
            (Arrival::Sound, false, 0),
            (Arrival::Spoken, false, 0),
        ] {
            let (sounds, played) = sounds(AlertSettings {
                other_sounds,
                ..AlertSettings::default()
            });
            sounds.notification(arrival);
            sounds.wait_idle();
            assert_eq!(played.load(Ordering::SeqCst), expected, "{arrival:?}");
        }
    }

    #[test]
    fn a_sent_item_needs_both_switches_and_the_alarm_needs_none() {
        for (other_sounds, clipboard_arrival_sound, expected) in
            [(true, true, 1), (true, false, 0), (false, true, 0)]
        {
            let (sounds, played) = sounds(AlertSettings {
                other_sounds,
                clipboard_arrival_sound,
                ..AlertSettings::default()
            });
            sounds.clipboard_arrival();
            sounds.wait_idle();
            assert_eq!(played.load(Ordering::SeqCst), expected);
            sounds.alarm();
            sounds.wait_idle();
            assert_eq!(played.load(Ordering::SeqCst), expected + 1);
        }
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
            sounds.wait_idle();
            assert_eq!(played.load(Ordering::SeqCst), expected);
        }
    }
}
