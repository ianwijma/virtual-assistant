//! Picking the one device that answers.

use heem_core::ports::wake_word::WakeDetection;
use heem_protocol::ids::DeviceId;

/// A device that heard the wake word.
#[derive(Clone, Debug, PartialEq)]
pub struct WakeCandidate {
    /// The device.
    pub device: DeviceId,
    /// What it heard.
    pub detection: WakeDetection,
    /// When the server heard of it, on the monotonic clock.
    pub heard_at_ms: u64,
}

/// The replaceable step that picks the answering device.
pub trait DevicePicker: Send + Sync {
    /// Pick one. `candidates` is never empty.
    fn pick<'a>(&self, candidates: &'a [WakeCandidate]) -> &'a WakeCandidate;
}

/// Picks the device that heard the wake word best. The port gives one score for
/// "how well it was heard", which stands for loudest and clearest.
pub struct HeardBest;

impl DevicePicker for HeardBest {
    fn pick<'a>(&self, candidates: &'a [WakeCandidate]) -> &'a WakeCandidate {
        let mut best = &candidates[0];
        for candidate in &candidates[1..] {
            let better = candidate.detection.score > best.detection.score
                || (candidate.detection.score == best.detection.score
                    && candidate.heard_at_ms < best.heard_at_ms);
            if better {
                best = candidate;
            }
        }
        best
    }
}
