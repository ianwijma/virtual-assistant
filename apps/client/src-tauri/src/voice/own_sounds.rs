//! The app's own sounds (a notification, a listening tone) on a second
//! speaker.
//!
//! They must not go through the reply's speaker: its position becomes the
//! `Played` reports, so a tone there would count as heard speech, and a stop
//! of the reply would cut the tone. Their samples still go into the echo
//! reference, or the microphone would hear them as the person.

use std::sync::Arc;
use std::time::{Duration, Instant};

use heem_core::ports::sound::SoundOut;
use heem_protocol::audio::{AudioFrame, SPEECH_FRAME_SAMPLES};

use super::far_end::FarEnd;

/// Longer than any sound of ours takes. When the speaker's position has not
/// moved for this long while samples wait, the speaker is taken to be dead.
const STUCK_AFTER: Duration = Duration::from_secs(2);

/// Which sound it is. The voice loop decides from it whether to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnSoundKind {
    /// A notification. One that comes while an earlier one is still heard
    /// is dropped.
    Notification,
    /// The tone of an assistant that starts to listen.
    Listening,
    /// The alarm of a ringing timer. It always plays.
    Alarm,
}

pub struct OwnSpeaker {
    out: Arc<dyn SoundOut>,
    far_end: FarEnd,
    /// Samples handed to the speaker since it was last stopped, which is how
    /// its position counts.
    queued: u64,
    /// The position at which the last notification is heard to its end.
    notification_ends_at: u64,
    /// The speaker's position when last looked at, and when it last moved.
    watched: (u64, Instant),
}

impl OwnSpeaker {
    pub fn new(out: Arc<dyn SoundOut>) -> Self {
        Self {
            out,
            far_end: FarEnd::default(),
            queued: 0,
            notification_ends_at: 0,
            watched: (0, Instant::now()),
        }
    }

    /// Play a sound after what already plays, at `now`. The last frame is
    /// padded with silence. A notification is dropped while the samples of an
    /// earlier one are not all heard yet. A speaker that has stopped moving
    /// with samples waiting is stopped and used anew.
    pub async fn play(&mut self, kind: OwnSoundKind, mut samples: Vec<i16>, now: Instant) {
        let position = self.recover_if_stuck(now).await;
        if kind == OwnSoundKind::Notification && position < self.notification_ends_at {
            return;
        }
        if self.queued <= position {
            // Idle until now: the speaker has a fresh start to show.
            self.watched = (position, now);
        }
        samples.resize(samples.len().next_multiple_of(SPEECH_FRAME_SAMPLES), 0);
        let frames = samples
            .chunks(SPEECH_FRAME_SAMPLES)
            .map(|chunk| AudioFrame {
                samples: chunk.to_vec(),
            })
            .collect();
        match self.out.play(frames).await {
            Ok(()) => {
                self.far_end.queued(&samples);
                self.queued += samples.len() as u64;
                if kind == OwnSoundKind::Notification {
                    self.notification_ends_at = self.queued;
                }
            }
            Err(error) => eprintln!("heem: could not play a sound: {error}"),
        }
    }

    /// [`OwnSpeaker::play`], for a voice loop that knows whether a capture is
    /// open. With none open nothing takes the echo reference, so what was
    /// already heard is dropped first: memory stays bounded by what is still
    /// unheard.
    pub async fn play_while(
        &mut self,
        capture_open: bool,
        kind: OwnSoundKind,
        samples: Vec<i16>,
        now: Instant,
    ) {
        if !capture_open {
            self.catch_up();
        }
        self.play(kind, samples, now).await;
    }

    /// Samples the echo reference holds, heard or not.
    #[cfg(test)]
    pub fn reference_len(&self) -> usize {
        self.far_end.len()
    }

    /// The speaker's position. When it has not moved for [`STUCK_AFTER`]
    /// while samples wait, the speaker is stopped (which clears its queue)
    /// and this side starts again from nothing. Returns the position then.
    async fn recover_if_stuck(&mut self, now: Instant) -> u64 {
        let position = self.out.position().samples_played;
        if position != self.watched.0 {
            self.watched = (position, now);
        }
        let waiting = self.queued > position;
        if waiting && now.saturating_duration_since(self.watched.1) > STUCK_AFTER {
            eprintln!("heem: the second speaker does not move; starting it again");
            self.out.stop().await;
            self.far_end.reset();
            self.queued = 0;
            self.notification_ends_at = 0;
            self.watched = (0, now);
            return 0;
        }
        position
    }

    /// A capture opens: drop what was heard while no microphone listened.
    pub fn catch_up(&mut self) {
        self.far_end.catch_up(self.out.position().samples_played);
    }

    /// One frame of what this speaker played, for a microphone frame. A tone
    /// that starts partway through the frame ends with it.
    pub fn far_end_frame(&mut self) -> AudioFrame {
        self.far_end
            .frame_ending_with_sound(self.out.position().samples_played)
    }
}

/// Two far-end frames as one, sample by sample, clipped.
pub fn mixed(reply: AudioFrame, own: &AudioFrame) -> AudioFrame {
    let samples = reply
        .samples
        .iter()
        .zip(&own.samples)
        .map(|(&reply, &own)| reply.saturating_add(own))
        .collect();
    AudioFrame { samples }
}
