//! The state machine. It is synchronous and clock driven: no timers of its own.

use std::collections::HashMap;
use std::sync::Arc;

use heem_core::ports::clock::Clock;
use heem_core::ports::speaker_match::SpeakerMatch;
use heem_core::ports::wake_word::WakeDetection;
use heem_protocol::ids::{AssistantId, DeviceId};

use super::log::{SummoningLog, SummoningLogEntry, SummoningReason};
use super::picker::{DevicePicker, WakeCandidate};
use super::state::{FollowUpReason, GuestPolicy, Speaker, SummoningState};

/// The times of summoning. The defaults come from the design.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SummoningSettings {
    /// How long the server waits for other devices that heard the wake word.
    pub choosing_window_ms: u64,
    /// How long a follow-up listens without the wake word.
    pub follow_up_ms: u64,
}

impl Default for SummoningSettings {
    fn default() -> Self {
        Self {
            choosing_window_ms: 200,
            follow_up_ms: 8_000,
        }
    }
}

struct DeviceSlot {
    state: SummoningState,
    assistant: Option<AssistantId>,
    speaker: Option<Speaker>,
    /// The turn carries on from an earlier one, so the starter's permissions stay.
    keep_speaker: bool,
    follow_up_until_ms: u64,
}

impl DeviceSlot {
    fn new() -> Self {
        Self {
            state: SummoningState::Idle,
            assistant: None,
            speaker: None,
            keep_speaker: false,
            follow_up_until_ms: 0,
        }
    }
}

/// The devices that heard one assistant's wake word in one choosing round.
struct Round {
    started_ms: u64,
    candidates: Vec<WakeCandidate>,
}

/// The one place that decides whether and where an assistant answers.
pub struct Summoner {
    settings: SummoningSettings,
    clock: Arc<dyn Clock>,
    log: Arc<dyn SummoningLog>,
    picker: Box<dyn DevicePicker>,
    slots: HashMap<DeviceId, DeviceSlot>,
    rounds: HashMap<AssistantId, Round>,
}

impl Summoner {
    /// A summoner with no devices; a device starts Idle when first seen.
    pub fn new(
        settings: SummoningSettings,
        clock: Arc<dyn Clock>,
        log: Arc<dyn SummoningLog>,
        picker: Box<dyn DevicePicker>,
    ) -> Self {
        Self {
            settings,
            clock,
            log,
            picker,
            slots: HashMap::new(),
            rounds: HashMap::new(),
        }
    }

    /// The state of a device.
    pub fn state(&self, device: &DeviceId) -> SummoningState {
        self.slots
            .get(device)
            .map_or(SummoningState::Idle, |slot| slot.state)
    }

    /// Whose permissions the current turn on the device runs with.
    pub fn speaker(&self, device: &DeviceId) -> Option<&Speaker> {
        self.slots.get(device)?.speaker.as_ref()
    }

    /// A wake word was heard on a device.
    pub fn on_wake(&mut self, device: &DeviceId, detection: WakeDetection) {
        if self.state(device) != SummoningState::Idle {
            self.ignore(device, SummoningReason::WakeIgnoredBusy);
            return;
        }
        let now = self.clock.monotonic_ms();
        let assistant = detection.assistant.clone();
        let score = detection.score;
        self.slot(device).assistant = Some(assistant.clone());
        self.rounds
            .entry(assistant)
            .or_insert_with(|| Round {
                started_ms: now,
                candidates: Vec::new(),
            })
            .candidates
            .push(WakeCandidate {
                device: device.clone(),
                detection,
                heard_at_ms: now,
            });
        self.change(
            device,
            SummoningState::ChoosingDevice,
            SummoningReason::WakeWordHeard { score },
        );
    }

    /// Close the rounds and follow-up windows that are due.
    pub fn tick(&mut self) {
        let now = self.clock.monotonic_ms();
        let window = self.settings.choosing_window_ms;
        let mut due: Vec<AssistantId> = self
            .rounds
            .iter()
            .filter(|(_, round)| now.saturating_sub(round.started_ms) >= window)
            .map(|(assistant, _)| assistant.clone())
            .collect();
        due.sort();
        for assistant in due {
            let Some(round) = self.rounds.remove(&assistant) else {
                continue;
            };
            // A device that left the round meanwhile, for example to ring, is not picked.
            let candidates: Vec<WakeCandidate> = round
                .candidates
                .into_iter()
                .filter(|candidate| self.state(&candidate.device) == SummoningState::ChoosingDevice)
                .collect();
            if candidates.is_empty() {
                continue;
            }
            let winner = self.picker.pick(&candidates);
            let winner_device = winner.device.clone();
            let winner_score = winner.detection.score;
            for candidate in &candidates {
                if candidate.device == winner_device {
                    self.change(
                        &candidate.device,
                        SummoningState::Listening,
                        SummoningReason::PickedHeardBest {
                            score: winner_score,
                        },
                    );
                } else {
                    self.change(
                        &candidate.device,
                        SummoningState::Idle,
                        SummoningReason::AnotherDeviceAnswered {
                            answering_device: winner_device.clone(),
                        },
                    );
                }
            }
        }

        let mut expired: Vec<DeviceId> = self
            .slots
            .iter()
            .filter(|(_, slot)| {
                slot.state == SummoningState::FollowUp && now >= slot.follow_up_until_ms
            })
            .map(|(device, _)| device.clone())
            .collect();
        expired.sort();
        for device in expired {
            self.change(
                &device,
                SummoningState::Idle,
                SummoningReason::FollowUpTimedOut,
            );
        }
    }

    /// The speaker of the request was identified.
    pub fn on_speaker(&mut self, device: &DeviceId, matched: SpeakerMatch, policy: &GuestPolicy) {
        if self.state(device) != SummoningState::Listening {
            return;
        }
        let slot = self.slot(device);
        if slot.keep_speaker && slot.speaker.is_some() {
            return;
        }
        match matched {
            SpeakerMatch::Person(person) => {
                slot.speaker = Some(Speaker::Person(person));
                self.stay(device, SummoningReason::SpeakerRecognised);
            }
            SpeakerMatch::Unrecognised if policy.allows_guest() => {
                slot.speaker = Some(Speaker::Guest);
                self.stay(device, SummoningReason::UnrecognisedAsGuest);
            }
            SpeakerMatch::Unrecognised => {
                self.change(
                    device,
                    SummoningState::Refusing,
                    SummoningReason::UnrecognisedRefused,
                );
            }
        }
    }

    /// The person stopped talking, or said nothing.
    pub fn on_request_end(&mut self, device: &DeviceId, said_something: bool) {
        if self.state(device) != SummoningState::Listening {
            return;
        }
        if said_something {
            self.change(
                device,
                SummoningState::Thinking,
                SummoningReason::RequestHeard,
            );
        } else {
            self.change(device, SummoningState::Idle, SummoningReason::FalseWake);
        }
    }

    /// The refusal was spoken.
    pub fn on_refusal_spoken(&mut self, device: &DeviceId) {
        if self.state(device) == SummoningState::Refusing {
            self.change(device, SummoningState::Idle, SummoningReason::RefusalSpoken);
        }
    }

    /// A request was typed. It skips the wake word and identifying.
    pub fn on_typed(&mut self, device: &DeviceId, speaker: Speaker) {
        if !matches!(
            self.state(device),
            SummoningState::Idle | SummoningState::FollowUp
        ) {
            return;
        }
        self.slot(device).speaker = Some(speaker);
        self.change(device, SummoningState::Thinking, SummoningReason::Typed);
    }

    /// The answer is ready.
    pub fn on_answer_ready(&mut self, device: &DeviceId) {
        if self.state(device) == SummoningState::Thinking {
            self.change(
                device,
                SummoningState::Speaking,
                SummoningReason::AnswerReady,
            );
        }
    }

    /// The answer failed.
    pub fn on_answer_failed(&mut self, device: &DeviceId) {
        if self.state(device) == SummoningState::Thinking {
            self.change(device, SummoningState::Idle, SummoningReason::AnswerFailed);
        }
    }

    /// The answer was spoken to the end.
    pub fn on_speaking_done(&mut self, device: &DeviceId, keep_listening: bool) {
        if self.state(device) != SummoningState::Speaking {
            return;
        }
        if keep_listening {
            self.open_follow_up(device, FollowUpReason::KeepListening);
        } else {
            self.change(device, SummoningState::Idle, SummoningReason::SpeakingDone);
        }
    }

    /// A household device spoke a notification.
    pub fn on_notification_spoken(&mut self, device: &DeviceId) {
        if self.state(device) == SummoningState::Idle {
            self.open_follow_up(device, FollowUpReason::NotificationSpoken);
        }
    }

    /// Someone spoke on the device.
    pub fn on_speech(&mut self, device: &DeviceId) {
        if self.state(device) != SummoningState::FollowUp {
            return;
        }
        let now = self.clock.monotonic_ms();
        let slot = self.slot(device);
        if now >= slot.follow_up_until_ms {
            return;
        }
        slot.keep_speaker = true;
        self.change(
            device,
            SummoningState::Listening,
            SummoningReason::FollowUpSpoken,
        );
    }

    /// "Stop" was said.
    pub fn on_stop_word(&mut self, device: &DeviceId) {
        if matches!(
            self.state(device),
            SummoningState::Speaking | SummoningState::Ringing
        ) {
            self.change(device, SummoningState::Idle, SummoningReason::StopWord);
        } else {
            self.ignore(device, SummoningReason::WordIgnored);
        }
    }

    /// The person talked over the answer.
    pub fn on_talked_over(&mut self, device: &DeviceId) {
        if self.state(device) == SummoningState::Speaking {
            self.slot(device).keep_speaker = true;
            self.change(
                device,
                SummoningState::Listening,
                SummoningReason::TalkedOver,
            );
        }
    }

    /// A timer or an alarm started to ring.
    pub fn on_ring(&mut self, device: &DeviceId) {
        self.change(
            device,
            SummoningState::Ringing,
            SummoningReason::RingStarted,
        );
    }

    /// "Snooze" was said.
    pub fn on_snooze_word(&mut self, device: &DeviceId) {
        if self.state(device) == SummoningState::Ringing {
            self.change(device, SummoningState::Idle, SummoningReason::Snoozed);
        } else {
            self.ignore(device, SummoningReason::WordIgnored);
        }
    }

    fn slot(&mut self, device: &DeviceId) -> &mut DeviceSlot {
        self.slots
            .entry(device.clone())
            .or_insert_with(DeviceSlot::new)
    }

    fn open_follow_up(&mut self, device: &DeviceId, reason: FollowUpReason) {
        let until = self.clock.monotonic_ms() + self.settings.follow_up_ms;
        self.slot(device).follow_up_until_ms = until;
        self.change(
            device,
            SummoningState::FollowUp,
            SummoningReason::FollowUpOpened(reason),
        );
    }

    /// Log an event that changed nothing.
    fn ignore(&mut self, device: &DeviceId, reason: SummoningReason) {
        self.stay(device, reason);
    }

    fn stay(&mut self, device: &DeviceId, reason: SummoningReason) {
        let state = self.state(device);
        self.change(device, state, reason);
    }

    /// The only place a state changes. It writes the log entry.
    fn change(&mut self, device: &DeviceId, to: SummoningState, reason: SummoningReason) {
        let at = self.clock.now();
        let slot = self.slot(device);
        let from_state = slot.state;
        let person = match &slot.speaker {
            Some(Speaker::Person(person)) => Some(person.clone()),
            _ => None,
        };
        let entry = SummoningLogEntry {
            at,
            device: device.clone(),
            assistant: slot.assistant.clone(),
            person,
            from_state,
            to_state: to,
            reason,
        };
        slot.state = to;
        if to == SummoningState::Idle {
            slot.assistant = None;
            slot.speaker = None;
            slot.keep_speaker = false;
        }
        self.log.record(entry);
    }
}
