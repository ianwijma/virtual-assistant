//! The second speaker: an own sound does not touch the reply's reports or
//! stops, and is in the echo reference.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use heem_bridge::relay::SessionId;
use heem_core::ports::sound::{PlaybackPosition, SoundIn, SoundOut};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, SPEECH_FRAME_SAMPLES};
use heem_protocol::push_to_talk::PushToTalkChange;
use heem_protocol::voice::{DeviceState, Played};
use tokio::time::MissedTickBehavior;

use super::far_end::FarEnd;
use super::own_sounds::{OwnSoundKind, OwnSpeaker, mixed};
use super::{EchoCancelling, Incoming, VoiceLink, desktop_voice};

/// A speaker that has heard everything the moment it is given it.
#[derive(Default)]
struct InstantSpeaker {
    state: Mutex<SpeakerState>,
}

#[derive(Default)]
struct SpeakerState {
    played: Vec<i16>,
    since_stop: u64,
    stops: usize,
}

impl InstantSpeaker {
    fn played(&self) -> Vec<i16> {
        self.state.lock().unwrap().played.clone()
    }

    fn stops(&self) -> usize {
        self.state.lock().unwrap().stops
    }
}

#[async_trait::async_trait]
impl SoundOut for InstantSpeaker {
    async fn play(&self, frames: Vec<AudioFrame>) -> Result<(), PortError> {
        let mut state = self.state.lock().unwrap();
        for frame in frames {
            state.since_stop += frame.samples.len() as u64;
            state.played.extend(frame.samples);
        }
        Ok(())
    }

    async fn stop(&self) -> PlaybackPosition {
        let mut state = self.state.lock().unwrap();
        let samples_played = std::mem::take(&mut state.since_stop);
        state.stops += 1;
        PlaybackPosition {
            samples_played,
            output_delay_ms: 0,
        }
    }

    fn position(&self) -> PlaybackPosition {
        PlaybackPosition {
            samples_played: self.state.lock().unwrap().since_stop,
            output_delay_ms: 0,
        }
    }
}

struct SilentMicrophone;

#[async_trait::async_trait]
impl SoundIn for SilentMicrophone {
    async fn open(&self) -> Result<Stream<'static, AudioFrame>, PortError> {
        let mut interval = tokio::time::interval(Duration::from_millis(20));
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Ok(boxed(futures::stream::unfold(
            interval,
            |mut interval| async {
                interval.tick().await;
                Some((AudioFrame::silence(), interval))
            },
        )))
    }
}

struct NoLink;

#[async_trait::async_trait]
impl VoiceLink for NoLink {
    async fn send_binary(&self, _session: SessionId, _bytes: Vec<u8>) -> bool {
        true
    }

    async fn send_played(&self, _session: SessionId, _played: Played) -> bool {
        true
    }

    async fn send_push_to_talk(&self, _session: SessionId, _change: PushToTalkChange) -> bool {
        true
    }

    async fn end_conversation(&self, _session: SessionId) -> bool {
        true
    }
}

struct Outcome {
    reports: Vec<Played>,
    reply: Arc<InstantSpeaker>,
    own: Arc<InstantSpeaker>,
}

/// Three frames of reply, then (when `with_tone`) an own sound, then the
/// server says `Listening`, which stops the reply and reports it.
async fn reply_with_tone(with_tone: bool) -> Outcome {
    let reply = Arc::new(InstantSpeaker::default());
    let own = Arc::new(InstantSpeaker::default());
    let reports = Arc::new(Mutex::new(Vec::new()));
    let (inbox, switch, voice) = desktop_voice(
        Arc::new(SilentMicrophone),
        reply.clone(),
        EchoCancelling::Off,
    );
    let watched = reports.clone();
    let voice = voice
        .with_own_sounds(own.clone())
        .with_heard_watcher(move |played, loudness| {
            watched.lock().unwrap().push(played.clone());
            // Every report but the stop comes with the loudness of the reply:
            // here all of it is heard, so its last 20 ms, never the own sound.
            assert_eq!(loudness.is_none(), played.playback_stopped);
            if let Some(loudness) = loudness {
                let last = loudness.from_sample + SPEECH_FRAME_SAMPLES as u64;
                assert_eq!(last, played.samples_played);
                assert_eq!(loudness.loudness, [0.055]);
            }
        });
    let task = tokio::spawn(voice.run(Arc::new(NoLink)));
    switch.set(true);
    let own_sounds = switch.own_sounds();
    for _ in 0..3 {
        inbox.on_server_binary(vec![7; SPEECH_FRAME_SAMPLES * 2]);
    }
    if with_tone {
        own_sounds.play(OwnSoundKind::Listening, vec![1000; 500]);
    }
    tokio::time::sleep(Duration::from_millis(150)).await;
    let _ = inbox
        .incoming
        .unbounded_send(Incoming::State(DeviceState::Listening));
    tokio::time::sleep(Duration::from_millis(150)).await;
    task.abort();
    let reports = reports.lock().unwrap().clone();
    Outcome {
        reports,
        reply,
        own,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_own_sound_leaves_the_replys_reports_and_stops_unchanged() {
    let without = reply_with_tone(false).await;
    let with = reply_with_tone(true).await;
    assert_eq!(with.reports, without.reports);
    let stop = Played {
        samples_played: 3 * SPEECH_FRAME_SAMPLES as u64,
        output_delay_ms: 0,
        playback_stopped: true,
    };
    assert_eq!(with.reports.last(), Some(&stop));
    assert!(
        with.reports
            .iter()
            .all(|report| report.samples_played <= stop.samples_played)
    );
    // The reply speaker got the reply only, and was stopped once; the own
    // speaker got the tone (padded to whole frames) and was never stopped.
    assert_eq!(with.reply.played().len(), 3 * SPEECH_FRAME_SAMPLES);
    assert_eq!(with.reply.stops(), 1);
    assert_eq!(with.own.played().len(), 2 * SPEECH_FRAME_SAMPLES);
    assert_eq!(with.own.stops(), 0);
    assert!(without.own.played().is_empty());
}

#[tokio::test]
async fn an_own_sound_is_in_the_far_end_and_clips_when_mixed() {
    let speaker = Arc::new(InstantSpeaker::default());
    let mut own = OwnSpeaker::new(speaker);
    own.play(OwnSoundKind::Listening, vec![1000; 100], Instant::now())
        .await;
    let frame = own.far_end_frame();
    assert_eq!(frame.samples[..100], [1000; 100]);
    assert_eq!(frame.samples[100], 0);

    let loud = AudioFrame {
        samples: vec![i16::MAX; SPEECH_FRAME_SAMPLES],
    };
    assert_eq!(mixed(loud, &frame).samples[0], i16::MAX);
}

/// A speaker whose position the test moves by hand.
#[derive(Default)]
struct ControlledSpeaker {
    state: Mutex<ControlledState>,
}

#[derive(Default)]
struct ControlledState {
    position: u64,
    handed: u64,
    stops: usize,
}

impl ControlledSpeaker {
    fn set_position(&self, position: u64) {
        self.state.lock().unwrap().position = position;
    }

    fn handed(&self) -> u64 {
        self.state.lock().unwrap().handed
    }

    fn stops(&self) -> usize {
        self.state.lock().unwrap().stops
    }
}

#[async_trait::async_trait]
impl SoundOut for ControlledSpeaker {
    async fn play(&self, frames: Vec<AudioFrame>) -> Result<(), PortError> {
        let mut state = self.state.lock().unwrap();
        state.handed += frames.iter().map(|f| f.samples.len() as u64).sum::<u64>();
        Ok(())
    }

    async fn stop(&self) -> PlaybackPosition {
        let mut state = self.state.lock().unwrap();
        let samples_played = std::mem::take(&mut state.position);
        state.handed = 0;
        state.stops += 1;
        PlaybackPosition {
            samples_played,
            output_delay_ms: 0,
        }
    }

    fn position(&self) -> PlaybackPosition {
        PlaybackPosition {
            samples_played: self.state.lock().unwrap().position,
            output_delay_ms: 0,
        }
    }
}

#[test]
fn what_was_heard_while_the_microphone_was_closed_is_not_fed_when_it_opens() {
    // The reply's far end.
    let mut far_end = FarEnd::default();
    far_end.queued(&[5; 3 * SPEECH_FRAME_SAMPLES]);
    let heard_while_closed = 2 * SPEECH_FRAME_SAMPLES as u64;
    far_end.catch_up(heard_while_closed);
    // Still queued, not heard: it stays and comes when it is heard.
    let frame = far_end.frame(heard_while_closed + 100);
    assert_eq!(frame.samples[..100], [5; 100]);
    assert_eq!(frame.samples[100], 0);
    let again = far_end.frame(heard_while_closed + 100);
    assert!(again.samples.iter().all(|&sample| sample == 0));
}

#[tokio::test]
async fn the_own_speaker_drops_a_sound_heard_while_the_microphone_was_closed() {
    let speaker = Arc::new(ControlledSpeaker::default());
    let mut own = OwnSpeaker::new(speaker.clone());
    let now = Instant::now();
    own.play(
        OwnSoundKind::Listening,
        vec![900; 2 * SPEECH_FRAME_SAMPLES],
        now,
    )
    .await;
    // All of it heard, no capture open.
    speaker.set_position(2 * SPEECH_FRAME_SAMPLES as u64);
    own.catch_up();
    assert!(own.far_end_frame().samples.iter().all(|&s| s == 0));
}

#[tokio::test]
async fn sounds_played_with_no_capture_open_do_not_pile_up_in_the_reference() {
    let speaker = Arc::new(ControlledSpeaker::default());
    let mut own = OwnSpeaker::new(speaker.clone());
    let now = Instant::now();
    for round in 1..=5u64 {
        own.play_while(
            false,
            OwnSoundKind::Listening,
            vec![900; SPEECH_FRAME_SAMPLES],
            now,
        )
        .await;
        // Heard in full before the next alert.
        speaker.set_position(round * SPEECH_FRAME_SAMPLES as u64);
    }
    own.play_while(
        false,
        OwnSoundKind::Listening,
        vec![900; SPEECH_FRAME_SAMPLES],
        now,
    )
    .await;
    // Only the last, still unheard, sound is held.
    assert_eq!(own.reference_len(), SPEECH_FRAME_SAMPLES);
}

#[test]
fn a_tone_that_starts_partway_through_a_frame_ends_with_it() {
    let mut far_end = FarEnd::default();
    far_end.queued(&[700; SPEECH_FRAME_SAMPLES]);
    // The tone has been heard for 80 samples when the frame comes.
    let frame = far_end.frame_ending_with_sound(80);
    assert!(
        frame.samples[..SPEECH_FRAME_SAMPLES - 80]
            .iter()
            .all(|&s| s == 0)
    );
    assert_eq!(frame.samples[SPEECH_FRAME_SAMPLES - 80..], [700; 80]);
    // The rest follows from the start of the next frame, and the tone
    // goes on without the silence moving it.
    let next = far_end.frame_ending_with_sound(SPEECH_FRAME_SAMPLES as u64);
    assert_eq!(
        next.samples[..SPEECH_FRAME_SAMPLES - 80],
        [700; SPEECH_FRAME_SAMPLES - 80]
    );
    assert!(
        next.samples[SPEECH_FRAME_SAMPLES - 80..]
            .iter()
            .all(|&s| s == 0)
    );
}

#[tokio::test]
async fn a_notification_is_dropped_until_the_earlier_one_is_all_heard() {
    let speaker = Arc::new(ControlledSpeaker::default());
    let mut own = OwnSpeaker::new(speaker.clone());
    let now = Instant::now();
    let notification = vec![800; 3 * SPEECH_FRAME_SAMPLES];
    own.play(OwnSoundKind::Notification, notification.clone(), now)
        .await;
    let one = speaker.handed();
    // Partly heard: a second notification is dropped, a tone is not.
    speaker.set_position(one - 1);
    own.play(OwnSoundKind::Notification, notification.clone(), now)
        .await;
    assert_eq!(speaker.handed(), one);
    own.play(OwnSoundKind::Listening, vec![1; SPEECH_FRAME_SAMPLES], now)
        .await;
    assert_eq!(speaker.handed(), one + SPEECH_FRAME_SAMPLES as u64);
    // All of the earlier notification heard: the next one plays.
    speaker.set_position(one);
    own.play(OwnSoundKind::Notification, notification, now)
        .await;
    assert_eq!(speaker.handed(), 2 * one + SPEECH_FRAME_SAMPLES as u64);
    assert_eq!(speaker.stops(), 0);
}

#[tokio::test]
async fn a_second_speaker_that_does_not_move_is_stopped_and_used_anew() {
    let speaker = Arc::new(ControlledSpeaker::default());
    let mut own = OwnSpeaker::new(speaker.clone());
    let start = Instant::now();
    let notification = vec![800; 3 * SPEECH_FRAME_SAMPLES];
    own.play(OwnSoundKind::Notification, notification.clone(), start)
        .await;
    // Nothing is heard: before 2 s it waits, the notification is dropped.
    own.play(
        OwnSoundKind::Notification,
        notification.clone(),
        start + Duration::from_secs(1),
    )
    .await;
    assert_eq!(speaker.stops(), 0);
    assert_eq!(speaker.handed(), 3 * SPEECH_FRAME_SAMPLES as u64);
    // Past 2 s the speaker is stopped, and the notification plays anew.
    own.play(
        OwnSoundKind::Notification,
        notification,
        start + Duration::from_secs(3),
    )
    .await;
    assert_eq!(speaker.stops(), 1);
    assert_eq!(speaker.handed(), 3 * SPEECH_FRAME_SAMPLES as u64);
}
