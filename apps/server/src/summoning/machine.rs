//! The state machine. It is synchronous and clock driven: no timers of its own.

use std::collections::HashMap;
use std::sync::Arc;

use heem_core::ports::clock::Clock;
use heem_core::ports::speaker_match::SpeakerMatch;
use heem_core::ports::wake_word::WakeDetection;
use heem_protocol::ids::{AssistantId, DeviceId};

use super::log::{SummoningLog, SummoningLogEntry, SummoningReason};
use super::picker::{DevicePicker, WakeCandidate};
use super::state::{DeviceKind, FollowUpReason, GuestPolicy, RingKind, Speaker, SummoningState};

/// The times of summoning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SummoningSettings {
    /// How long the server waits for other devices that heard the wake word.
    pub choosing_window_ms: u64,
    /// How long a follow-up listens without the wake word.
    pub follow_up_ms: u64,
    /// How long a conversation on a household device stays open without speech.
    pub close_after_silence_ms: u64,
    /// How long before the close the device shows the character winding down.
    pub winding_down_before_ms: u64,
}

impl SummoningSettings {
    /// The decided values, with the winding-down lead time given by the caller.
    pub fn new(winding_down_before_ms: u64) -> Self {
        Self {
            // summoning.md: the choosing round waits 200 ms.
            choosing_window_ms: 200,
            // summoning.md: the follow-up window is 8 seconds.
            follow_up_ms: 8_000,
            // summoning.md, "How a conversation on a household device closes": 30 seconds.
            close_after_silence_ms: 30_000,
            // Not decided by the design: the caller chooses it.
            winding_down_before_ms,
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
    /// The answer came before the speaker was identified.
    answer_waiting: bool,
    /// What rings, while the device rings.
    ring_kind: Option<RingKind>,
    kind: DeviceKind,
    // The conversation outlives the turn: these are not cleared on Idle.
    conversation_open: bool,
    last_speech_ms: u64,
    winding_down: bool,
    close_after_ms: Option<u64>,
}

impl DeviceSlot {
    fn new() -> Self {
        Self {
            state: SummoningState::Idle,
            assistant: None,
            speaker: None,
            keep_speaker: false,
            follow_up_until_ms: 0,
            answer_waiting: false,
            ring_kind: None,
            kind: DeviceKind::Personal,
            conversation_open: false,
            last_speech_ms: 0,
            winding_down: false,
            close_after_ms: None,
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

    /// Register a device with its kind. Unknown devices count as personal.
    pub fn add_device(&mut self, device: &DeviceId, kind: DeviceKind) {
        self.slot(device).kind = kind;
    }

    /// A device's own time without speech before its conversation closes.
    /// `None` uses the server's value.
    pub fn set_close_after(&mut self, device: &DeviceId, close_after_ms: Option<u64>) {
        self.slot(device).close_after_ms = close_after_ms;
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

    /// A conversation is open on the device.
    pub fn conversation_open(&self, device: &DeviceId) -> bool {
        self.slots
            .get(device)
            .is_some_and(|slot| slot.conversation_open)
    }

    /// The device shows the character winding down.
    pub fn winding_down(&self, device: &DeviceId) -> bool {
        self.slots.get(device).is_some_and(|slot| slot.winding_down)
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
        self.touch(device);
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

    /// Close the rounds, follow-up windows and conversations that are due.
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

        self.tick_conversations(now);
    }

    /// Wind down and close the conversations on household devices.
    fn tick_conversations(&mut self, now: u64) {
        let server_close_after = self.settings.close_after_silence_ms;
        let lead = self.settings.winding_down_before_ms;
        let mut devices: Vec<DeviceId> = self
            .slots
            .iter()
            .filter(|(_, slot)| {
                slot.kind == DeviceKind::Household
                    && slot.conversation_open
                    && matches!(slot.state, SummoningState::Idle | SummoningState::FollowUp)
            })
            .map(|(device, _)| device.clone())
            .collect();
        devices.sort();
        for device in devices {
            let slot = self.slot(&device);
            let close_after = slot.close_after_ms.unwrap_or(server_close_after);
            let winding_at = slot
                .last_speech_ms
                .saturating_add(close_after.saturating_sub(lead));
            let closing_at = slot.last_speech_ms.saturating_add(close_after);
            let not_winding_yet = !slot.winding_down;
            let state = slot.state;
            if now >= winding_at && not_winding_yet {
                self.slot(&device).winding_down = true;
                self.stay(&device, SummoningReason::WindingDown);
            }
            if now >= closing_at {
                self.change(&device, state, SummoningReason::ConversationClosed);
                let slot = self.slot(&device);
                slot.conversation_open = false;
                slot.winding_down = false;
                slot.last_speech_ms = 0;
            }
        }
    }

    /// The speaker of the request was identified. It may arrive after the
    /// request ended, since identifying must not delay the answer.
    pub fn on_speaker(&mut self, device: &DeviceId, matched: SpeakerMatch, policy: &GuestPolicy) {
        let state = self.state(device);
        let slot = self.slot(device);
        let kept = slot.keep_speaker && slot.speaker.is_some();
        // A second result for a turn that already knows its speaker is not needed.
        let known_while_thinking = state == SummoningState::Thinking && slot.speaker.is_some();
        if !matches!(state, SummoningState::Listening | SummoningState::Thinking)
            || kept
            || known_while_thinking
        {
            self.ignore(device, SummoningReason::SpeakerResultIgnored);
            return;
        }
        let accepted = match matched {
            SpeakerMatch::Person(person) => {
                slot.speaker = Some(Speaker::Person(person));
                self.stay(device, SummoningReason::SpeakerRecognised);
                true
            }
            SpeakerMatch::Unrecognised if policy.allows_guest() => {
                slot.speaker = Some(Speaker::Guest);
                self.stay(device, SummoningReason::UnrecognisedAsGuest);
                true
            }
            SpeakerMatch::Unrecognised => {
                self.slot(device).answer_waiting = false;
                self.change(
                    device,
                    SummoningState::Refusing,
                    SummoningReason::UnrecognisedRefused,
                );
                false
            }
        };
        if accepted && state == SummoningState::Thinking && self.slot(device).answer_waiting {
            self.slot(device).answer_waiting = false;
            self.change(
                device,
                SummoningState::Speaking,
                SummoningReason::AnswerReady,
            );
        }
    }

    /// The person stopped talking, or said nothing.
    pub fn on_request_end(&mut self, device: &DeviceId, said_something: bool) {
        if self.state(device) != SummoningState::Listening {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "request_end",
                },
            );
            return;
        }
        if said_something {
            self.touch(device);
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
        } else {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "refusal_spoken",
                },
            );
        }
    }

    /// A request was typed. It skips the wake word and identifying.
    pub fn on_typed(&mut self, device: &DeviceId, assistant: AssistantId, speaker: Speaker) {
        if !matches!(
            self.state(device),
            SummoningState::Idle | SummoningState::FollowUp
        ) {
            self.ignore(device, SummoningReason::TypedIgnoredBusy);
            return;
        }
        let slot = self.slot(device);
        slot.assistant = Some(assistant);
        slot.speaker = Some(speaker);
        self.touch(device);
        self.change(device, SummoningState::Thinking, SummoningReason::Typed);
    }

    /// The answer is ready. Without a speaker yet it waits for one.
    pub fn on_answer_ready(&mut self, device: &DeviceId) {
        if self.state(device) != SummoningState::Thinking {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "answer_ready",
                },
            );
            return;
        }
        let slot = self.slot(device);
        if slot.speaker.is_none() {
            slot.answer_waiting = true;
            self.stay(device, SummoningReason::AnswerWaitsForSpeaker);
        } else {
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
        } else {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "answer_failed",
                },
            );
        }
    }

    /// The answer was spoken to the end.
    pub fn on_speaking_done(&mut self, device: &DeviceId, keep_listening: bool) {
        if self.state(device) != SummoningState::Speaking {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "speaking_done",
                },
            );
            return;
        }
        self.touch(device);
        if keep_listening {
            self.open_follow_up(device, FollowUpReason::KeepListening);
        } else {
            self.change(device, SummoningState::Idle, SummoningReason::SpeakingDone);
        }
    }

    /// A household device spoke a notification.
    pub fn on_notification_spoken(&mut self, device: &DeviceId, assistant: AssistantId) {
        if self.state(device) == SummoningState::Idle {
            self.slot(device).assistant = Some(assistant);
            self.touch(device);
            self.open_follow_up(device, FollowUpReason::NotificationSpoken);
        } else {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "notification_spoken",
                },
            );
        }
    }

    /// Someone spoke on the device.
    pub fn on_speech(&mut self, device: &DeviceId) {
        match self.state(device) {
            SummoningState::FollowUp => {}
            SummoningState::Idle => {
                self.ignore(device, SummoningReason::SpeechWithoutWakeWord);
                return;
            }
            // Speech mid-turn is the voice loop's business.
            _ => return,
        }
        let now = self.clock.monotonic_ms();
        let slot = self.slot(device);
        if now >= slot.follow_up_until_ms {
            self.ignore(device, SummoningReason::FollowUpSpeechTooLate);
            return;
        }
        slot.keep_speaker = true;
        self.touch(device);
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
    // Open question: the design does not state whose permissions hold after an
    // interruption. For now the starter's permissions are kept.
    pub fn on_talked_over(&mut self, device: &DeviceId) {
        if self.state(device) == SummoningState::Speaking {
            self.slot(device).keep_speaker = true;
            self.touch(device);
            self.change(
                device,
                SummoningState::Listening,
                SummoningReason::TalkedOver,
            );
        } else {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "talked_over",
                },
            );
        }
    }

    /// A timer or an alarm started to ring.
    pub fn on_ring(&mut self, device: &DeviceId, kind: RingKind) {
        self.slot(device).ring_kind = Some(kind);
        self.change(
            device,
            SummoningState::Ringing,
            SummoningReason::RingStarted(kind),
        );
    }

    /// "Snooze" was said. Only an alarm can be snoozed.
    pub fn on_snooze_word(&mut self, device: &DeviceId) {
        let alarm = self.state(device) == SummoningState::Ringing
            && self.slot(device).ring_kind == Some(RingKind::Alarm);
        if alarm {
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

    /// Speech or typing keeps the conversation alive.
    fn touch(&mut self, device: &DeviceId) {
        let now = self.clock.monotonic_ms();
        let slot = self.slot(device);
        slot.conversation_open = true;
        slot.last_speech_ms = now;
        slot.winding_down = false;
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
            slot.answer_waiting = false;
            slot.ring_kind = None;
        }
        self.log.record(entry);
    }
}
