//! The mute of the microphone, checked where sound is taken in.
//!
//! The messages that close the microphone wait in the voice's queue, behind
//! what the voice is busy with. The gate does not wait: once it is closed no
//! frame is passed on, and an opening of the microphone that is under way is
//! given up. Each mute has a number. After an unmute, frames pass only once the
//! voice has handled the last mute, and so let go of the capture that ran
//! during it.
//!
//! The mute is in effect when the voice has let go of the microphone and what
//! was recorded before it has gone out. Only then is the person told "muted".

use std::sync::{Arc, Mutex};

use tokio::sync::watch;

#[derive(Clone, Copy, Default)]
struct Mute {
    muted: bool,
    /// The number of the last mute.
    number: u64,
}

/// Told that the mute with this number is in effect.
type InEffect = Arc<dyn Fn(u64) + Send + Sync>;

/// Clones share one state.
#[derive(Clone, Default)]
pub struct MuteGate {
    now: watch::Sender<Mute>,
    in_effect: Arc<Mutex<Option<InEffect>>>,
}

impl MuteGate {
    /// Pass nothing on from now. Gives the number of this mute.
    pub fn close(&self) -> u64 {
        let mut number = 0;
        self.now.send_modify(|mute| {
            mute.muted = true;
            mute.number += 1;
            number = mute.number;
        });
        number
    }

    pub fn open(&self) {
        self.now.send_modify(|mute| mute.muted = false);
    }

    /// Whether a frame may be passed on by a voice that handled the mutes up to
    /// `handled`.
    pub fn passes(&self, handled: u64) -> bool {
        let mute = *self.now.borrow();
        !mute.muted && mute.number == handled
    }

    /// Wait until no frame may be passed on (see [`Self::passes`]).
    pub async fn closed(&self, handled: u64) {
        let mut now = self.now.subscribe();
        let _ = now
            .wait_for(|mute| mute.muted || mute.number != handled)
            .await;
    }

    pub fn on_in_effect(&self, in_effect: InEffect) {
        *self.in_effect.lock().unwrap_or_else(|e| e.into_inner()) = Some(in_effect);
    }

    /// The mute `number` is in effect.
    pub fn tell_in_effect(&self, number: u64) {
        let in_effect = self
            .in_effect
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(in_effect) = in_effect {
            in_effect(number);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::FutureExt;

    #[test]
    fn after_an_unmute_frames_wait_until_the_mute_was_handled() {
        let gate = MuteGate::default();
        assert!(gate.passes(0));
        assert!(gate.closed(0).now_or_never().is_none());

        let number = gate.close();
        assert!(!gate.passes(0) && !gate.passes(number));
        assert!(gate.closed(number).now_or_never().is_some());

        gate.open();
        assert!(!gate.passes(0), "the capture that ran while muted");
        assert!(gate.passes(number));
    }
}
