//! The second speaker: an own sound does not touch the reply's reports or
//! stops, and is in the echo reference.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_bridge::relay::SessionId;
use heem_core::ports::sound::{PlaybackPosition, SoundIn, SoundOut};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::voice::{DeviceState, Played};
use tokio::time::MissedTickBehavior;

use super::own_sounds::{OwnSpeaker, mixed};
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
                let frame = AudioFrame {
                    samples: vec![0; FRAME_SAMPLES],
                };
                Some((frame, interval))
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
        .with_heard_watcher(move |played| watched.lock().unwrap().push(played.clone()));
    let task = tokio::spawn(voice.run(Arc::new(NoLink)));
    switch.set(true);
    let own_sounds = switch.own_sounds();
    for _ in 0..3 {
        inbox.on_server_binary(vec![7; FRAME_SAMPLES * 2]);
    }
    if with_tone {
        own_sounds.play(vec![1000; 500]);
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
        samples_played: 3 * FRAME_SAMPLES as u64,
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
    assert_eq!(with.reply.played().len(), 3 * FRAME_SAMPLES);
    assert_eq!(with.reply.stops(), 1);
    assert_eq!(with.own.played().len(), 2 * FRAME_SAMPLES);
    assert_eq!(with.own.stops(), 0);
    assert!(without.own.played().is_empty());
}

#[tokio::test]
async fn an_own_sound_is_in_the_far_end_and_clips_when_mixed() {
    let speaker = Arc::new(InstantSpeaker::default());
    let mut own = OwnSpeaker::new(speaker);
    own.play(vec![1000; 100]).await;
    let frame = own.far_end_frame();
    assert_eq!(frame.samples[..100], [1000; 100]);
    assert_eq!(frame.samples[100], 0);

    let loud = AudioFrame {
        samples: vec![i16::MAX; FRAME_SAMPLES],
    };
    assert_eq!(mixed(loud, &frame).samples[0], i16::MAX);
}
