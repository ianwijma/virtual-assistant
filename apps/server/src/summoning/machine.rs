//! The state machine. It is synchronous and clock driven: no timers of its own.

use std::collections::HashMap;
use std::sync::Arc;

use heem_core::ports::clock::Clock;
use heem_core::ports::speaker_match::SpeakerMatch;
use heem_core::ports::wake_word::WakeDetection;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_voice::stream::{LONGEST_SPEECH, SpeechOrigin};

use super::log::{DecisionScore, SummoningLog, SummoningLogEntry, SummoningReason};
use super::picker::{DevicePicker, WakeCandidate};
use super::state::{
    ConversationMode, ConversationRules, FollowUpReason, GuestPolicy, RingKind, Speaker,
    SummoningState,
};

/// The times of summoning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SummoningSettings {
    /// How long the server waits for other devices that heard the wake word.
    pub choosing_window_ms: u64,
    /// How long a follow-up listens without the wake word.
    pub follow_up_ms: u64,
    /// How long a ready answer waits for the speaker match before the voice
    /// counts as unrecognised.
    pub speaker_wait_ms: u64,
    /// The longest speech that keeps a conversation from closing, from when it began.
    pub longest_speech_ms: u64,
    /// After this many turns in a row from voices nobody recognises, a conversation that
    /// listens on ends.
    pub unknown_turns_end: u32,
}

impl Default for SummoningSettings {
    /// The decided values.
    fn default() -> Self {
        Self {
            // summoning.md: the choosing round waits 200 ms.
            choosing_window_ms: 200,
            // The 8 s follow-up comes from docs/design/technical/voice/assistants.md
            // ("Settings of an assistant"), not summoning.md.
            follow_up_ms: 8_000,
            // Decided by the owner, summoning.md: 2 seconds.
            speaker_wait_ms: 2_000,
            // The voice loop hands over longer speech, and needs a moment for its text.
            longest_speech_ms: LONGEST_SPEECH.as_millis() as u64 + 15_000,
            // Decided by the owner, summoning.md: 3 turns.
            unknown_turns_end: 3,
        }
    }
}

/// A question of the assistant that waits for its answer (`[[listen]]`).
struct OpenQuestion {
    assistant: Option<AssistantId>,
    /// The time that is left to answer.
    remaining_ms: u64,
}

struct DeviceSlot {
    state: SummoningState,
    assistant: Option<AssistantId>,
    speaker: Option<Speaker>,
    /// The turn carries on from an earlier one, so the starter's permissions stay.
    keep_speaker: bool,
    /// The voice of this very turn was matched to `speaker`. False in a turn that only
    /// keeps the speaker of an earlier one: somebody else may have spoken.
    speaker_heard: bool,
    follow_up_until_ms: u64,
    /// Why the device listens without the wake word, while it is in a follow-up.
    follow_up_reason: Option<FollowUpReason>,
    /// The turn was held with the push-to-talk key. The microphone closes with the key, so
    /// the device does not listen on after the answer, unless its rules say so.
    held_key: bool,
    /// The turn began in a follow-up or over an answer, with no wake word, key or call:
    /// anyone in the room can have spoken. It stays so, whatever the settings say later.
    without_wake: bool,
    /// The turn began with the wake word, which anyone in the room can say, or counts as
    /// such: an answer to a question after a refusal. Not so for a held key, a call, or
    /// any other answer to a question.
    by_wake_word: bool,
    /// The turn was said while an earlier one was thought about. The voices nobody
    /// recognises are counted then too: a television could keep a conversation going.
    kept_words: bool,
    /// The question that waited for its answer when the wake word was said. A refused voice
    /// does not end it.
    question_before_wake: Option<OpenQuestion>,
    /// A voice was refused while the question in this follow-up waited. Whoever answers it
    /// is matched as after the wake word, and does not speak for the person it was asked.
    question_is_matched: bool,
    /// The refusal that is spoken now asks the voice to say it once more.
    second_try_offered: bool,
    /// The voice was asked to say it once more: another miss is refused for good.
    is_second_try: bool,
    /// How close the next decision was, for the log.
    next_score: Option<DecisionScore>,
    /// When the speech began that the device hears in a follow-up, until it ends.
    speech_began_ms: Option<u64>,
    /// The answer came before the speaker was identified.
    answer_waiting: bool,
    /// When the answer started waiting.
    answer_waiting_since_ms: u64,
    /// The guest policy given with the answer, for the speaker time-out.
    answer_policy: Option<GuestPolicy>,
    /// What rings, while the device rings.
    ring_kind: Option<RingKind>,
    /// The device's own wait for the speaker match; `None` uses the home's.
    speaker_wait_ms: Option<u64>,
    // The conversation outlives the turn: these are not cleared on Idle.
    conversation_open: bool,
    /// The assistant of the conversation that opened last. It counts only while that
    /// conversation is open.
    conversation_assistant: Option<AssistantId>,
    /// The current turn's request opened the conversation. Cleared on Idle.
    conversation_opened_by_turn: bool,
    /// Counts the conversations opened on the device. Not cleared on Idle.
    conversation_serial: u64,
    /// The number of the conversation in which a wrong match was reported. Every voice in
    /// it counts as unrecognised. A later conversation has another number.
    wrong_match_serial: Option<u64>,
    /// Who started the open conversation: the first voice that was accepted in it.
    starter: Option<Speaker>,
    /// The person asked for this conversation to listen on, whatever the settings say.
    asked_to_listen_on: bool,
    /// The turns in a row from voices nobody recognised, in a conversation that listens on.
    unknown_turns: u32,
    /// When the long silence began: the last accepted turn, or the end of its answer.
    last_speech_ms: u64,
    /// How a conversation goes on and ends on this device.
    rules: ConversationRules,
    /// The device was shown a conversation, and was not told yet that it closed.
    close_to_tell: bool,
    /// The device's sound is not taken. It belongs to the conversation, and the
    /// silence of a muted conversation does not close it.
    muted: bool,
    /// The conversation is a call: it never closes for silence, only when the
    /// person ends it. Memory only.
    call: bool,
    /// The call began with a known person, on their own device: they speak all of it.
    /// `None` in any other call: each request is matched.
    call_speaker: Option<Speaker>,
    /// Counts the calls started on the device. Not cleared.
    call_serial: u64,
    /// Counts the voices refused on the device. Not cleared.
    refusals: u64,
    /// Counts the presses of End on the device. Not cleared.
    ends_pressed: u64,
    /// The assistant and the speaker of a call that started during an answer. The
    /// answer goes on as it was, and they count from the moment the device listens.
    call_after_answer: Option<(AssistantId, Option<Speaker>)>,
    /// The wake that started the turn and when it was heard. It marks that a
    /// wake was detected, so a wake with nothing said is logged as a false
    /// wake. Cleared once something is said after it.
    wake: Option<(WakeDetection, Timestamp)>,
}

impl DeviceSlot {
    fn new() -> Self {
        Self {
            state: SummoningState::Idle,
            assistant: None,
            speaker: None,
            keep_speaker: false,
            speaker_heard: false,
            follow_up_until_ms: 0,
            follow_up_reason: None,
            held_key: false,
            without_wake: false,
            by_wake_word: false,
            kept_words: false,
            question_before_wake: None,
            question_is_matched: false,
            second_try_offered: false,
            is_second_try: false,
            next_score: None,
            speech_began_ms: None,
            answer_waiting: false,
            answer_waiting_since_ms: 0,
            answer_policy: None,
            ring_kind: None,
            speaker_wait_ms: None,
            conversation_open: false,
            conversation_assistant: None,
            conversation_opened_by_turn: false,
            conversation_serial: 0,
            wrong_match_serial: None,
            starter: None,
            asked_to_listen_on: false,
            unknown_turns: 0,
            last_speech_ms: 0,
            rules: ConversationRules::default(),
            close_to_tell: false,
            muted: false,
            call: false,
            call_speaker: None,
            call_serial: 0,
            refusals: 0,
            ends_pressed: 0,
            call_after_answer: None,
            wake: None,
        }
    }

    /// The device listens on after this turn without the wake word, so anyone in the room
    /// can speak next. Not in a call, and after a held key only on a device that opens its
    /// microphone again.
    fn listens_on(&self) -> bool {
        (self.rules.mode == ConversationMode::Continuous || self.asked_to_listen_on)
            && self.rules.may_listen_on
            && !self.call
            && (!self.held_key || self.rules.is_own_computer)
    }

    /// No conversation is open: the next one starts with nothing of the last.
    fn forget_who_spoke(&mut self) {
        self.starter = None;
        self.asked_to_listen_on = false;
        self.unknown_turns = 0;
    }

    /// Whether whoever speaks next, without the wake word, speaks for the person of this
    /// turn. In a conversation that listens on, only for the one who started it.
    fn next_voice_keeps_speaker(&self) -> bool {
        !self.listens_on() || (self.speaker.is_some() && self.speaker == self.starter)
    }

    /// The question that waits for its answer now. Its time stands still from the moment
    /// somebody began to speak.
    fn open_question(&self, now: u64) -> Option<OpenQuestion> {
        let stopped_at = self.speech_began_ms.unwrap_or(now);
        (self.follow_up_reason == Some(FollowUpReason::KeepListening)).then(|| OpenQuestion {
            assistant: self.assistant.clone(),
            remaining_ms: self.follow_up_until_ms.saturating_sub(stopped_at),
        })
    }

    /// Somebody is speaking in the follow-up. Endless sound counts for `longest_ms` only.
    fn hears_speech(&self, now: u64, longest_ms: u64) -> bool {
        self.speech_began_ms
            .is_some_and(|began| now < began.saturating_add(longest_ms))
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
    /// The devices whose conversation closed, until [`Summoner::take_closed`].
    closed: Vec<DeviceId>,
    /// The devices that stopped listening by themselves, until
    /// [`Summoner::take_timed_out`].
    timed_out: Vec<DeviceId>,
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
            closed: Vec::new(),
            timed_out: Vec::new(),
        }
    }

    /// A device's own time to wait for the speaker match. `None` uses the
    /// home's value.
    pub fn set_speaker_wait(&mut self, device: &DeviceId, speaker_wait_ms: Option<u64>) {
        self.slot(device).speaker_wait_ms = speaker_wait_ms;
    }

    /// How a conversation goes on and ends on the device, from the settings as they are
    /// now. It counts from here on, also for a conversation that is open: a device that
    /// listens on and may not any more goes Idle.
    pub fn set_conversation_rules(&mut self, device: &DeviceId, rules: ConversationRules) {
        let slot = self.slot(device);
        slot.rules = rules;
        if slot.follow_up_reason == Some(FollowUpReason::Continuous) && !slot.listens_on() {
            self.change(
                device,
                SummoningState::Idle,
                SummoningReason::FollowUpTimedOut,
            );
            self.timed_out.push(device.clone());
        }
    }

    /// The devices whose conversation closed since the last call, for the server to tell
    /// them and to end what the assistant remembers. A device that woke and heard nothing
    /// is among them. A call that ends is not: its end is told at once.
    pub fn take_closed(&mut self) -> Vec<DeviceId> {
        std::mem::take(&mut self.closed)
    }

    /// The devices that stopped listening since the last call, because the time to answer a
    /// question ran out or another device answers: nothing else tells them their new state.
    pub fn take_timed_out(&mut self) -> Vec<DeviceId> {
        std::mem::take(&mut self.timed_out)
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

    /// Whether the voice of the current turn itself was matched to [`Self::speaker`].
    pub fn speaker_heard(&self, device: &DeviceId) -> bool {
        self.slots
            .get(device)
            .is_some_and(|slot| slot.speaker_heard)
    }

    /// The assistant the device's current turn is with. `None` when the device is Idle.
    pub fn assistant(&self, device: &DeviceId) -> Option<&AssistantId> {
        self.slots.get(device)?.assistant.as_ref()
    }

    /// A conversation is open on the device.
    pub fn conversation_open(&self, device: &DeviceId) -> bool {
        self.slots
            .get(device)
            .is_some_and(|slot| slot.conversation_open)
    }

    /// The assistant of the device's open conversation, also between its turns, when the
    /// device is Idle. `None` when none is open.
    pub fn open_conversation_assistant(&self, device: &DeviceId) -> Option<&AssistantId> {
        let slot = self.slots.get(device)?;
        slot.conversation_assistant
            .as_ref()
            .filter(|_| slot.conversation_open)
    }

    /// The number of the device's open conversation: `None` when none is open. Each
    /// conversation that opens gets a new number.
    pub fn open_conversation_serial(&self, device: &DeviceId) -> Option<u64> {
        let slot = self.slots.get(device)?;
        slot.conversation_open.then_some(slot.conversation_serial)
    }

    /// Whether the voice of this turn is matched also on a device that belongs to one
    /// person: it said the wake word, or spoke without it in a conversation, so it can be
    /// anyone's. A voice that speaks for a known person is matched only to count the ones
    /// nobody recognises.
    pub fn voice_is_checked(&self, device: &DeviceId) -> bool {
        self.slots.get(device).is_some_and(|slot| {
            let kept = slot.keep_speaker && slot.speaker.is_some();
            slot.by_wake_word || (slot.without_wake && (!kept || slot.listens_on()))
        })
    }

    /// Whether the turn began with the wake word.
    pub fn began_by_wake_word(&self, device: &DeviceId) -> bool {
        self.slots.get(device).is_some_and(|slot| slot.by_wake_word)
    }

    /// Whether the device listens on after each turn of its conversation.
    pub fn listens_on(&self, device: &DeviceId) -> bool {
        self.slots.get(device).is_some_and(|slot| slot.listens_on())
    }

    /// Whether a person can ask for a conversation that listens on, on this device.
    pub fn may_listen_on(&self, device: &DeviceId) -> bool {
        self.slots
            .get(device)
            .is_some_and(|slot| slot.rules.may_listen_on)
    }

    /// How close the wake word or the voice of the device's next decision was. It is written
    /// with that decision.
    pub fn note_score(&mut self, device: &DeviceId, score: DecisionScore) {
        self.slot(device).next_score = Some(score);
    }

    /// Something was nearly the wake word of an assistant on an idle device. It is written
    /// down, so an admin can see why nothing happened, and the device stays idle.
    pub fn on_wake_word_nearly_heard(
        &mut self,
        device: &DeviceId,
        assistant: AssistantId,
        score: DecisionScore,
    ) {
        if self.state(device) != SummoningState::Idle {
            return;
        }
        self.note_score(device, score);
        self.slot(device).assistant = Some(assistant);
        self.stay(device, SummoningReason::WakeWordNearlyHeard);
    }

    /// Whether the voice that is refused now is asked to say it once more: it said the wake
    /// word, and was not asked before. Not in a call, and not while a question of the
    /// assistant waits: that stays open for another voice as it is.
    pub fn offer_second_try(&mut self, device: &DeviceId) -> bool {
        let too_many_unknown = self.only_unknown_voices(device);
        let slot = self.slot(device);
        slot.second_try_offered = slot.state == SummoningState::Refusing
            && slot.by_wake_word
            && !slot.is_second_try
            && !slot.call
            && slot.question_before_wake.is_none()
            && !too_many_unknown;
        slot.second_try_offered
    }

    /// A wake word was heard on a device. One that listens in a follow-up joins the choosing
    /// round as an Idle one does, so another device that heard it better can answer.
    pub fn on_wake(&mut self, device: &DeviceId, detection: WakeDetection) {
        if !matches!(
            self.state(device),
            SummoningState::Idle | SummoningState::FollowUp
        ) {
            self.ignore(device, SummoningReason::WakeIgnoredBusy);
            return;
        }
        // The voice after a wake word is matched afresh, whoever was asked something.
        let now = self.clock.monotonic_ms();
        let slot = self.slot(device);
        slot.question_before_wake = slot.open_question(now);
        // A conversation that is open was opened by an earlier turn: a refusal of this voice
        // does not close it.
        slot.conversation_opened_by_turn = false;
        slot.speaker = None;
        slot.keep_speaker = false;
        slot.without_wake = false;
        slot.by_wake_word = true;
        slot.kept_words = false;
        let assistant = detection.assistant.clone();
        let score = detection.score;
        self.slot(device).assistant = Some(assistant.clone());
        let woke_at = self.clock.now();
        self.slot(device).wake = Some((detection.clone(), woke_at));
        self.slot(device).held_key = false;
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
                    // It may have listened in a follow-up: it is told that this is over.
                    self.timed_out.push(candidate.device.clone());
                }
            }
        }

        let mut expired: Vec<DeviceId> = self
            .slots
            .iter()
            .filter(|(_, slot)| {
                slot.state == SummoningState::FollowUp
                    && now >= slot.follow_up_until_ms
                    && !slot.hears_speech(now, self.settings.longest_speech_ms)
            })
            .map(|(device, _)| device.clone())
            .collect();
        expired.sort();
        for device in expired {
            // Nobody spoke after a notification: that was no conversation yet.
            if self.slot(&device).follow_up_reason == Some(FollowUpReason::NotificationSpoken) {
                self.change(
                    &device,
                    SummoningState::Idle,
                    SummoningReason::FollowUpTimedOut,
                );
            } else {
                self.end_turn(&device, SummoningReason::FollowUpTimedOut);
            }
            self.timed_out.push(device);
        }

        self.tick_speaker_waits(now);
        self.tick_conversations(now);
    }

    /// An answer that waited too long for the speaker match: the voice counts
    /// as unrecognised (summoning.md).
    fn tick_speaker_waits(&mut self, now: u64) {
        let home_wait = self.settings.speaker_wait_ms;
        let mut waiting: Vec<(DeviceId, GuestPolicy)> = self
            .slots
            .iter()
            .filter(|(_, slot)| {
                let wait = slot.speaker_wait_ms.unwrap_or(home_wait);
                slot.state == SummoningState::Thinking
                    && slot.answer_waiting
                    && now >= slot.answer_waiting_since_ms.saturating_add(wait)
            })
            .filter_map(|(device, slot)| Some((device.clone(), slot.answer_policy?)))
            .collect();
        waiting.sort_by(|a, b| a.0.cmp(&b.0));
        for (device, policy) in waiting {
            self.stay(&device, SummoningReason::SpeakerMatchTimedOut);
            self.on_speaker(&device, SpeakerMatch::Unrecognised, &policy);
        }
    }

    /// Close the conversations that had their long silence, but never while somebody is
    /// speaking. A question that was asked with "keep listening" gets its own time first.
    fn tick_conversations(&mut self, now: u64) {
        let longest_speech_ms = self.settings.longest_speech_ms;
        let mut devices: Vec<DeviceId> = self
            .slots
            .iter()
            .filter(|(_, slot)| {
                slot.conversation_open
                    && !slot.call
                    && !slot.muted
                    && (slot.state == SummoningState::Idle
                        || slot.follow_up_reason == Some(FollowUpReason::Continuous))
                    && now >= slot.last_speech_ms.saturating_add(slot.rules.silence_ms)
                    && !slot.hears_speech(now, longest_speech_ms)
            })
            .map(|(device, _)| device.clone())
            .collect();
        devices.sort();
        for device in devices {
            self.close_conversation(&device, SummoningReason::ConversationClosed);
        }
    }

    /// The conversation is over and the device goes Idle: the wake word is needed again.
    fn close_conversation(&mut self, device: &DeviceId, reason: SummoningReason) {
        self.forget_conversation(device);
        self.change(device, SummoningState::Idle, reason);
    }

    /// No conversation is open any more, and its mute goes with it: a muted device would not
    /// hear the wake word. The caller changes the state.
    fn forget_conversation(&mut self, device: &DeviceId) {
        let slot = self.slot(device);
        slot.conversation_open = false;
        slot.last_speech_ms = 0;
        slot.muted = false;
    }

    /// The speaker of the request was identified. It may arrive after the
    /// request ended, since identifying must not delay the answer.
    pub fn on_speaker(&mut self, device: &DeviceId, matched: SpeakerMatch, policy: &GuestPolicy) {
        let state = self.state(device);
        let slot = self.slot(device);
        let kept = slot.keep_speaker && slot.speaker.is_some();
        // A second result for a turn that already knows its speaker is not needed.
        let known_while_thinking = state == SummoningState::Thinking && slot.speaker.is_some();
        let in_turn = matches!(state, SummoningState::Listening | SummoningState::Thinking);
        // After a reported wrong match nobody is recognised in the conversation again.
        let matched = if slot.conversation_open
            && slot.wrong_match_serial == Some(slot.conversation_serial)
        {
            SpeakerMatch::Unrecognised
        } else {
            matched
        };
        if in_turn && (kept || !known_while_thinking) {
            slot.speaker_heard = match &matched {
                SpeakerMatch::Person(person) => {
                    !kept || slot.speaker == Some(Speaker::Person(person.clone()))
                }
                SpeakerMatch::Unrecognised => false,
            };
        }
        // A voice that answers for somebody else counts as the voice it is: a television
        // that answers every question must not keep the conversation open.
        if in_turn && (kept || !known_while_thinking) && (slot.listens_on() || slot.kept_words) {
            slot.unknown_turns = match matched {
                SpeakerMatch::Person(_) => 0,
                SpeakerMatch::Unrecognised => slot.unknown_turns.saturating_add(1),
            };
        }
        if !in_turn || kept || known_while_thinking {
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
                let slot = self.slot(device);
                slot.answer_waiting = false;
                // A refused request does not leave its conversation open.
                if slot.conversation_opened_by_turn && !slot.call {
                    self.forget_conversation(device);
                }
                self.change(
                    device,
                    SummoningState::Refusing,
                    SummoningReason::UnrecognisedRefused,
                );
                false
            }
        };
        if accepted {
            let slot = self.slot(device);
            slot.is_second_try = false;
            if slot.starter.is_none() {
                slot.starter = slot.speaker.clone();
            }
            self.refresh_conversation(device);
        }
        if accepted && state == SummoningState::Thinking && self.slot(device).answer_waiting {
            self.slot(device).answer_waiting = false;
            self.change(
                device,
                SummoningState::Speaking,
                SummoningReason::AnswerReady,
            );
        }
    }

    /// Whoever speaks is taken as the owner of the device. `sounds_like_owner` is false when
    /// their voice was matched and is not the owner's: the turn is theirs all the same, but
    /// it counts as one of a voice nobody recognises. A television must not keep a
    /// conversation going that listens on.
    pub fn on_owner_speaks(
        &mut self,
        device: &DeviceId,
        owner: PersonId,
        policy: &GuestPolicy,
        sounds_like_owner: bool,
    ) {
        let unknown_before = self.slot(device).unknown_turns;
        self.on_speaker(device, SpeakerMatch::Person(owner), policy);
        if !sounds_like_owner {
            self.slot(device).unknown_turns = unknown_before.saturating_add(1);
        }
    }

    /// A card of the open conversation was pressed, or its answer is still worked on: the
    /// silence starts again.
    pub fn on_card_in_use(&mut self, device: &DeviceId) {
        self.refresh_conversation(device);
    }

    /// The person recognised on the device was reported as the wrong one. Their
    /// permissions end at once: a turn that runs with them is over, and every later voice
    /// in the open conversation counts as unrecognised, so it carries on as a guest or is
    /// refused. Nothing happens when no conversation is open.
    pub fn on_wrong_match(&mut self, device: &DeviceId) {
        if !self.conversation_open(device) {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "wrong_match",
                },
            );
            return;
        }
        // Logged while the slot still names the person.
        self.stay(device, SummoningReason::WrongMatchReported);
        let slot = self.slot(device);
        slot.wrong_match_serial = Some(slot.conversation_serial);
        slot.question_before_wake = None;
        slot.speaker = None;
        slot.starter = None;
        slot.call_speaker = None;
        slot.keep_speaker = false;
        // A refusal later in this turn must not close the conversation: a new one would
        // recognise the voice again.
        slot.conversation_opened_by_turn = false;
        if matches!(
            self.state(device),
            SummoningState::Thinking | SummoningState::Speaking
        ) {
            self.end_turn(device, SummoningReason::AnswerWithdrawn);
        }
    }

    /// A person was removed from the household: every conversation they speak in, or
    /// started, closes at once, and nothing of them is kept. Returns the devices, for the
    /// caller to close their connections: that ends an answer that still runs.
    pub fn on_person_removed(&mut self, person: &PersonId) -> Vec<DeviceId> {
        let removed = Some(Speaker::Person(person.clone()));
        let devices: Vec<DeviceId> = self
            .slots
            .iter()
            .filter(|(_, slot)| {
                slot.speaker == removed
                    || slot.starter == removed
                    || slot
                        .call_after_answer
                        .as_ref()
                        .is_some_and(|(_, speaker)| *speaker == removed)
            })
            .map(|(device, _)| device.clone())
            .collect();
        for device in &devices {
            self.close_for_removed_person(device);
        }
        devices
    }

    /// Close the device's conversation, as its person was removed from the household.
    pub fn close_for_removed_person(&mut self, device: &DeviceId) {
        // Ends the turn, the call and a choosing round.
        self.on_connection_closed(device);
        self.close_conversation(device, SummoningReason::PersonRemoved);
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
            // Only a wake after which nothing was said at all is a false wake.
            self.slot(device).wake = None;
            self.open_conversation(device);
            self.change(
                device,
                SummoningState::Thinking,
                SummoningReason::RequestHeard,
            );
        } else {
            // A wake that opened a follow-up has no detection, and is not a false wake.
            // The log entry is the record: false wakes are counted from the table.
            let reason = if self.slot(device).wake.take().is_some() {
                SummoningReason::FalseWake
            } else {
                SummoningReason::FollowUpTimedOut
            };
            self.end_turn(device, reason);
        }
    }

    /// The refusal was spoken.
    pub fn on_refusal_spoken(&mut self, device: &DeviceId) {
        if self.state(device) == SummoningState::Refusing {
            let second_try = std::mem::take(&mut self.slot(device).second_try_offered);
            if second_try && !self.in_call(device) {
                self.listen_for_second_try(device);
            } else if !self.ask_again_after_refusal(device) {
                self.end_turn(device, SummoningReason::RefusalSpoken);
            }
        } else {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "refusal_spoken",
                },
            );
        }
    }

    /// The voice may say it once more, with or without the wake word. Whoever speaks is
    /// matched as after the wake word, and nothing of the first try counts for them.
    fn listen_for_second_try(&mut self, device: &DeviceId) {
        let slot = self.slot(device);
        slot.speaker = None;
        slot.keep_speaker = false;
        self.open_follow_up(device, FollowUpReason::SecondTry);
        let slot = self.slot(device);
        slot.question_is_matched = true;
        slot.is_second_try = true;
    }

    /// A refused voice said the wake word while somebody was asked something: the question
    /// waits on, for the time it had left. False when there was none, when a call began
    /// meanwhile, or when nobody recognised spoke for too long.
    fn ask_again_after_refusal(&mut self, device: &DeviceId) -> bool {
        if self.in_call(device)
            || !self.conversation_open(device)
            || self.only_unknown_voices(device)
        {
            return false;
        }
        let slot = self.slot(device);
        let Some(question) = slot
            .question_before_wake
            .take()
            .filter(|question| slot.by_wake_word && question.remaining_ms > 0)
        else {
            return false;
        };
        self.stay(device, SummoningReason::RefusalSpoken);
        let slot = self.slot(device);
        slot.assistant = question.assistant;
        slot.conversation_assistant = slot.assistant.clone();
        slot.speaker = None;
        self.open_follow_up(device, FollowUpReason::KeepListening);
        let until = self.clock.monotonic_ms() + question.remaining_ms;
        let slot = self.slot(device);
        slot.follow_up_until_ms = until;
        slot.question_is_matched = true;
        true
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
        self.open_conversation(device);
        self.change(device, SummoningState::Thinking, SummoningReason::Typed);
    }

    /// A call was started from the device. As with a shortcut, the device listens
    /// at once and the next speech is the request, with no wake word. The speaker
    /// is the device's person, when it has one; otherwise the voice is identified
    /// as after a wake word. The call never closes for silence. A device that already
    /// listens, as for a held key, goes over to the call. An answer that is thought about
    /// or spoken goes on, and the call listens when it is done (decision 2201). Whether
    /// the device listens now.
    pub fn on_call_started(
        &mut self,
        device: &DeviceId,
        assistant: AssistantId,
        speaker: Option<Speaker>,
    ) -> bool {
        let answering = matches!(
            self.state(device),
            SummoningState::Thinking | SummoningState::Speaking | SummoningState::Refusing
        );
        let slot = self.slot(device);
        slot.call = true;
        slot.call_speaker = None;
        slot.call_serial = slot.call_serial.wrapping_add(1);
        slot.call_after_answer = Some((assistant, speaker));
        if answering {
            self.stay(device, SummoningReason::CallStartedDuringAnswer);
            return false;
        }
        slot.answer_waiting = false;
        slot.wake = None;
        self.change(
            device,
            SummoningState::Listening,
            SummoningReason::CallStarted,
        );
        true
    }

    /// The device listens for a call that was started: the call's own assistant and
    /// speaker count from now on.
    fn begin_call(&mut self, device: &DeviceId) {
        let slot = self.slot(device);
        let Some((assistant, speaker)) = slot.call_after_answer.take() else {
            return;
        };
        slot.assistant = Some(assistant);
        slot.without_wake = false;
        slot.by_wake_word = false;
        slot.is_second_try = false;
        // A preset person is the speaker of the whole call: a later match keeps it.
        slot.keep_speaker = speaker.is_some();
        slot.call_speaker = speaker.clone();
        slot.speaker = speaker;
        self.open_conversation(device);
    }

    /// The answer is ready. Without a speaker yet it waits for one. The policy
    /// is kept for the time-out of the speaker match.
    pub fn on_answer_ready(&mut self, device: &DeviceId, policy: &GuestPolicy) {
        if self.state(device) != SummoningState::Thinking {
            self.ignore(
                device,
                SummoningReason::EventIgnored {
                    event: "answer_ready",
                },
            );
            return;
        }
        let now = self.clock.monotonic_ms();
        let slot = self.slot(device);
        if slot.speaker.is_none() {
            slot.answer_waiting = true;
            slot.answer_waiting_since_ms = now;
            slot.answer_policy = Some(*policy);
            self.stay(device, SummoningReason::AnswerWaitsForSpeaker);
        } else {
            self.change(
                device,
                SummoningState::Speaking,
                SummoningReason::AnswerReady,
            );
        }
    }

    /// The answer failed, or no voice could speak it.
    pub fn on_answer_failed(&mut self, device: &DeviceId) {
        if matches!(
            self.state(device),
            SummoningState::Thinking | SummoningState::Speaking
        ) {
            self.end_turn(device, SummoningReason::AnswerFailed);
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
        self.refresh_conversation(device);
        // A call listens again whatever the tags said: it has no follow-up window. A
        // conversation with unknown voices only ends, also when it asked something.
        if keep_listening && !self.slot(device).call && !self.only_unknown_voices(device) {
            self.open_follow_up(device, FollowUpReason::KeepListening);
        } else {
            self.end_turn(device, SummoningReason::SpeakingDone);
        }
    }

    /// The person asked to have a conversation (`[[converse]]`): the open one listens on
    /// after every answer, as in the continuous mode, until it closes.
    pub fn on_conversation_asked(&mut self, device: &DeviceId) {
        let slot = self.slot(device);
        if slot.conversation_open {
            slot.asked_to_listen_on = true;
        }
    }

    /// The answer was spoken to the end, and it ends the conversation (`[[end]]`): the
    /// person said goodbye. A call goes on until the person ends it.
    pub fn on_conversation_ended(&mut self, device: &DeviceId) {
        if self.state(device) != SummoningState::Speaking || self.in_call(device) {
            self.on_speaking_done(device, false);
            return;
        }
        self.close_conversation(device, SummoningReason::ConversationEnded);
    }

    /// A household device spoke a notification.
    pub fn on_notification_spoken(&mut self, device: &DeviceId, assistant: AssistantId) {
        if self.state(device) == SummoningState::Idle {
            self.slot(device).assistant = Some(assistant);
            self.open_conversation(device);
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

    /// Someone spoke on the device. On an idle device nothing happens, and nothing is
    /// logged: speech without a wake word leaves no trace (decision 1659).
    pub fn on_speech(&mut self, device: &DeviceId) {
        // Speech mid-turn is the voice loop's business.
        if self.state(device) != SummoningState::FollowUp {
            return;
        }
        let now = self.clock.monotonic_ms();
        let longest_speech_ms = self.settings.longest_speech_ms;
        let slot = self.slot(device);
        if now >= slot.follow_up_until_ms && !slot.hears_speech(now, longest_speech_ms) {
            self.ignore(device, SummoningReason::FollowUpSpeechTooLate);
            return;
        }
        // Whoever answers a question speaks for the person it was asked. In a conversation
        // that listens on that holds only for the one who started it. Any other voice there
        // is matched again and speaks with its own permissions. The silence goes on until
        // the voice is accepted.
        slot.held_key = false;
        slot.kept_words = false;
        slot.keep_speaker = slot.follow_up_reason != Some(FollowUpReason::Continuous)
            && slot.next_voice_keeps_speaker();
        if !slot.keep_speaker {
            slot.speaker = None;
        }
        slot.without_wake = true;
        slot.by_wake_word = false;
        // After a refusal the stranger is still in the room: no answer counts as the
        // person's before the voice is matched (decision 2299).
        if slot.question_is_matched {
            slot.question_before_wake = slot.open_question(now);
            slot.speaker = None;
            slot.keep_speaker = false;
            slot.without_wake = false;
            slot.by_wake_word = true;
        }
        self.change(
            device,
            SummoningState::Listening,
            SummoningReason::FollowUpSpoken,
        );
    }

    /// Speech began on the device. In a follow-up nothing closes until it ends. It does not
    /// start the silence again: it may be nobody's request.
    pub fn on_speech_began(&mut self, device: &DeviceId) {
        let now = self.clock.monotonic_ms();
        if self.state(device) == SummoningState::FollowUp {
            self.slot(device).speech_began_ms = Some(now);
        }
    }

    /// The speech ended with no words in it.
    pub fn on_speech_without_words(&mut self, device: &DeviceId) {
        self.slot(device).speech_began_ms = None;
    }

    /// "Stop" was said. It cuts an answer or a ring. Said while the device listens for more,
    /// it ends the conversation. On a person's own computer that would listen on, it does so
    /// over an answer too: the microphone does not open again after "stop".
    pub fn on_stop_word(&mut self, device: &DeviceId) {
        let slot = self.slot(device);
        let ends_listening = slot.rules.is_own_computer && slot.listens_on();
        if ends_listening && self.state(device) == SummoningState::Speaking {
            self.close_conversation(device, SummoningReason::StopWord);
        } else if matches!(
            self.state(device),
            SummoningState::Speaking | SummoningState::Ringing
        ) {
            self.end_turn(device, SummoningReason::StopWord);
        } else if self.state(device) == SummoningState::FollowUp {
            self.close_conversation(device, SummoningReason::StopWord);
        } else if self.state(device) == SummoningState::Refusing {
            // "Can you say that again?" is cut: nothing is listened for after it.
            self.slot(device).second_try_offered = false;
            self.ignore_word(device);
        } else {
            self.ignore_word(device);
        }
    }

    /// The person talked over the answer.
    // Decided: the next turn keeps the permissions of the person who started,
    // as in a follow-up (summoning.md). The same limits hold as there: a television that
    // talks over every answer ends the conversation too.
    pub fn on_talked_over(&mut self, device: &DeviceId) {
        if self.state(device) == SummoningState::Speaking {
            // The key belonged to the turn that is cut.
            self.slot(device).held_key = false;
            if self.only_unknown_voices(device) {
                self.close_conversation(device, SummoningReason::UnknownVoicesOnly);
                return;
            }
            let slot = self.slot(device);
            slot.keep_speaker = slot.next_voice_keeps_speaker();
            if !slot.keep_speaker {
                slot.speaker = None;
            }
            slot.without_wake = true;
            slot.by_wake_word = false;
            self.refresh_conversation(device);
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

    /// What is asked now was said while the assistant thought about somebody's request, and
    /// kept. Nothing of the turn before it is taken over: `speaker` is whose it is known to
    /// be, and with `None` the voice is matched and speaks for itself only.
    pub fn on_kept_words(&mut self, device: &DeviceId, speaker: Option<Speaker>) {
        if self.state(device) != SummoningState::Listening {
            return;
        }
        let slot = self.slot(device);
        slot.kept_words = speaker.is_none();
        slot.without_wake = speaker.is_none();
        slot.by_wake_word = false;
        slot.keep_speaker = speaker.is_some();
        slot.speaker = speaker;
        // Nobody is heard in this turn yet: its own voice has to be matched.
        slot.speaker_heard = false;
        slot.question_before_wake = None;
        // They belong to a conversation that is open: a refusal does not close it.
        slot.conversation_opened_by_turn = false;
    }

    /// Where speech that begins now comes from. Its rights are decided from this alone,
    /// however much later it is asked.
    pub fn speech_origin(&self, device: &DeviceId) -> SpeechOrigin {
        self.slots
            .get(device)
            .map(|slot| SpeechOrigin {
                call: slot.call.then_some(slot.call_serial),
                refusals_before: slot.refusals,
                second_try: slot.is_second_try,
            })
            .unwrap_or_default()
    }

    /// Whether the voice of this turn was asked to say it once more: it is matched, also when
    /// nothing is recorded to match it with any more.
    pub fn is_second_try(&self, device: &DeviceId) -> bool {
        self.slots
            .get(device)
            .is_some_and(|slot| slot.is_second_try)
    }

    /// How many calls were started on the device. A request that was said before one is not
    /// the caller's.
    pub fn calls_started(&self, device: &DeviceId) -> u64 {
        self.slots.get(device).map_or(0, |slot| slot.call_serial)
    }

    /// End was pressed on the device, also when nothing was open.
    pub fn on_end_pressed(&mut self, device: &DeviceId) {
        let slot = self.slot(device);
        slot.ends_pressed = slot.ends_pressed.wrapping_add(1);
    }

    /// How many times End was pressed on the device.
    pub fn ends_pressed(&self, device: &DeviceId) -> u64 {
        self.slots.get(device).map_or(0, |slot| slot.ends_pressed)
    }

    /// The known person of the call this speech was said in, while that call goes on.
    pub fn caller_of(&self, device: &DeviceId, origin: &SpeechOrigin) -> Option<Speaker> {
        let slot = self.slots.get(device)?;
        let said_in_this_call = slot.call && origin.call == Some(slot.call_serial);
        slot.call_speaker.clone().filter(|_| said_in_this_call)
    }

    /// Whether a voice was refused on the device after this speech began.
    pub fn refused_since(&self, device: &DeviceId, origin: &SpeechOrigin) -> bool {
        self.slots
            .get(device)
            .is_some_and(|slot| slot.refusals != origin.refusals_before)
    }

    /// The words said over an answer hold the wake word: whoever says them is matched and
    /// speaks for themselves only. Nothing changes for a held key or in a call, where the
    /// wake word has no part.
    pub fn on_wake_word_over_answer(&mut self, device: &DeviceId, score: f32) {
        let listening = self.state(device) == SummoningState::Listening;
        let slot = self.slot(device);
        if !listening || !slot.without_wake || slot.call {
            return;
        }
        slot.without_wake = false;
        slot.by_wake_word = true;
        slot.keep_speaker = false;
        slot.speaker = None;
        slot.question_before_wake = None;
        // The answer that was talked over belongs to a conversation that is open: a refusal
        // does not close it.
        slot.conversation_opened_by_turn = false;
        self.stay(device, SummoningReason::WakeWordHeard { score });
    }

    /// The push-to-talk key went down. The device listens without the wake word, unless
    /// it is busy with a reply, a refusal or a ring: that goes on, and the state stays.
    /// A call already listens: the press is ignored. False then.
    pub fn on_push_to_talk_pressed(&mut self, device: &DeviceId, assistant: AssistantId) -> bool {
        if self.in_call(device) {
            self.ignore(device, SummoningReason::PushToTalkIgnoredInCall);
            return false;
        }
        match self.state(device) {
            SummoningState::Idle
            | SummoningState::FollowUp
            | SummoningState::ChoosingDevice
            | SummoningState::Listening => {
                self.listen_for_push_to_talk(device, assistant, SummoningReason::PushToTalkPressed);
            }
            SummoningState::Thinking
            | SummoningState::Speaking
            | SummoningState::Refusing
            | SummoningState::Ringing => self.stay(device, SummoningReason::PushToTalkPressed),
        }
        true
    }

    /// The device listens for the held key now: words were heard over a reply, a reply
    /// ended by itself during the hold, or the held request is about to be checked.
    /// Nothing changes, and nothing is logged, when it listens already or rings. In a call
    /// this is the end of a hold from before it: a press during a call starts none.
    pub fn on_push_to_talk_listening(&mut self, device: &DeviceId, assistant: AssistantId) {
        if matches!(
            self.state(device),
            SummoningState::Listening | SummoningState::Ringing
        ) {
            return;
        }
        self.listen_for_push_to_talk(device, assistant, SummoningReason::PushToTalkListening);
    }

    /// The hold is over without a request: a device that still listens stops. In any
    /// other state nothing changes, and nothing is logged: after a tap the reply speaks
    /// on, after a request the device thinks, and a call that took over the hold listens on.
    pub fn on_push_to_talk_ended(&mut self, device: &DeviceId, cancelled: bool) {
        if self.in_call(device) || self.state(device) != SummoningState::Listening {
            return;
        }
        let reason = if cancelled {
            SummoningReason::PushToTalkCancelled
        } else {
            SummoningReason::PushToTalkNothingSaid
        };
        self.change(device, SummoningState::Idle, reason);
    }

    /// The device's connection closed: whatever the state, the device goes
    /// Idle. A choosing round forgets the device, and its follow-up and
    /// listening end with the state. Nothing changes, and nothing is logged,
    /// when the device is already Idle.
    pub fn on_connection_closed(&mut self, device: &DeviceId) {
        // Mute and the call are memory only: a closed connection drops them.
        if let Some(slot) = self.slots.get_mut(device) {
            slot.muted = false;
            // A call's conversation closes with its connection, at once.
            if slot.call {
                slot.conversation_open = false;
                slot.last_speech_ms = 0;
                slot.close_to_tell = false;
            }
            slot.call = false;
            slot.call_after_answer = None;
        }
        if self.state(device) == SummoningState::Idle {
            return;
        }
        for round in self.rounds.values_mut() {
            round
                .candidates
                .retain(|candidate| &candidate.device != device);
        }
        self.rounds.retain(|_, round| !round.candidates.is_empty());
        self.change(
            device,
            SummoningState::Idle,
            SummoningReason::ConnectionClosed,
        );
    }

    /// Whether the device's conversation is muted.
    pub fn muted(&self, device: &DeviceId) -> bool {
        self.slots.get(device).is_some_and(|slot| slot.muted)
    }

    /// Mute or unmute the device's conversation. A turn in progress is not changed. The
    /// silence starts again at the unmute: nobody could be heard before it. A mute that
    /// comes when nothing is open any more is ignored: the wake word would not be heard.
    pub fn set_muted(&mut self, device: &DeviceId, muted: bool) {
        let slot = self.slot(device);
        if muted && slot.state == SummoningState::Idle && !slot.conversation_open {
            return;
        }
        if self.muted(device) && !muted {
            self.refresh_conversation(device);
        }
        self.slot(device).muted = muted;
    }

    /// The call, or another conversation with an End button, was ended: the device goes
    /// Idle, the conversation closes and mute is cleared. Nothing is logged when the device
    /// was already Idle. The caller tells the device.
    pub fn on_call_ended(&mut self, device: &DeviceId) {
        let slot = self.slot(device);
        slot.muted = false;
        slot.call = false;
        slot.call_after_answer = None;
        slot.conversation_open = false;
        slot.last_speech_ms = 0;
        slot.close_to_tell = false;
        slot.forget_who_spoke();
        if self.state(device) == SummoningState::Idle {
            return;
        }
        for round in self.rounds.values_mut() {
            round
                .candidates
                .retain(|candidate| &candidate.device != device);
        }
        self.rounds.retain(|_, round| !round.candidates.is_empty());
        self.change(device, SummoningState::Idle, SummoningReason::CallEnded);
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
            self.end_turn(device, SummoningReason::Snoozed);
        } else {
            self.ignore_word(device);
        }
    }

    /// A word was said outside its situation. On an idle device it is speech without a
    /// wake word, so nothing is logged (decision 1659).
    fn ignore_word(&mut self, device: &DeviceId) {
        if self.state(device) != SummoningState::Idle {
            self.ignore(device, SummoningReason::WordIgnored);
        }
    }

    /// The device listens for the push-to-talk key. An Idle device takes the given
    /// assistant, any other state keeps its own. A known speaker stays, as when the person
    /// talks over a reply; a refused voice and a guest are forgotten, since the one who
    /// holds the key can be somebody else.
    fn listen_for_push_to_talk(
        &mut self,
        device: &DeviceId,
        assistant: AssistantId,
        reason: SummoningReason,
    ) {
        let idle = self.state(device) == SummoningState::Idle;
        let refusing = self.state(device) == SummoningState::Refusing;
        let slot = self.slot(device);
        if idle || slot.assistant.is_none() {
            slot.assistant = Some(assistant);
        }
        if refusing || slot.speaker == Some(Speaker::Guest) {
            slot.speaker = None;
        }
        slot.without_wake = false;
        slot.by_wake_word = false;
        slot.keep_speaker = slot.speaker.is_some();
        slot.answer_waiting = false;
        slot.wake = None;
        slot.kept_words = false;
        slot.held_key = true;
        self.refresh_conversation(device);
        self.change(device, SummoningState::Listening, reason);
    }

    fn slot(&mut self, device: &DeviceId) -> &mut DeviceSlot {
        self.slots
            .entry(device.clone())
            .or_insert_with(DeviceSlot::new)
    }

    /// A request was heard: the conversation opens. In one that is open already the silence
    /// starts again only once the voice is accepted.
    fn open_conversation(&mut self, device: &DeviceId) {
        let now = self.clock.monotonic_ms();
        let slot = self.slot(device);
        if !slot.conversation_open {
            slot.conversation_opened_by_turn = true;
            slot.conversation_serial = slot.conversation_serial.wrapping_add(1);
            slot.last_speech_ms = now;
        }
        slot.conversation_open = true;
        slot.conversation_assistant = slot.assistant.clone();
    }

    /// Whether the last turns of a conversation that listens on all came from voices nobody
    /// recognised, so many that it ends.
    fn only_unknown_voices(&mut self, device: &DeviceId) -> bool {
        let unknown_turns_end = self.settings.unknown_turns_end;
        let slot = self.slot(device);
        // A call ends only when the person ends it.
        !slot.call
            && (slot.listens_on() || slot.kept_words)
            && slot.unknown_turns >= unknown_turns_end
    }

    /// An open conversation is in use: its silence starts again. It never opens one.
    fn refresh_conversation(&mut self, device: &DeviceId) {
        let now = self.clock.monotonic_ms();
        let slot = self.slot(device);
        if slot.conversation_open {
            slot.last_speech_ms = now;
        }
    }

    fn open_follow_up(&mut self, device: &DeviceId, reason: FollowUpReason) {
        let until = match reason {
            // The long silence ends it, not a window.
            FollowUpReason::Continuous => u64::MAX,
            FollowUpReason::KeepListening
            | FollowUpReason::NotificationSpoken
            | FollowUpReason::SecondTry => self.clock.monotonic_ms() + self.settings.follow_up_ms,
        };
        self.slot(device).follow_up_until_ms = until;
        self.change(
            device,
            SummoningState::FollowUp,
            SummoningReason::FollowUpOpened(reason),
        );
        let slot = self.slot(device);
        slot.follow_up_reason = Some(reason);
        slot.question_is_matched = false;
        slot.is_second_try = false;
    }

    /// A turn is over. The device goes Idle, and needs the wake word again; its
    /// conversation stays open until the long silence. In the continuous mode the device
    /// listens on, with no wake word, until the conversation closes. A call listens again
    /// until the call ends. The reason is the one the Idle entry would have had. The silence
    /// starts again, unless the voice was refused or nothing was said.
    fn end_turn(&mut self, device: &DeviceId, idle_reason: SummoningReason) {
        if !matches!(
            idle_reason,
            SummoningReason::RefusalSpoken
                | SummoningReason::FalseWake
                | SummoningReason::FollowUpTimedOut
        ) {
            self.refresh_conversation(device);
        }
        let slot = self.slot(device);
        if !slot.call {
            if !(slot.conversation_open && slot.listens_on()) {
                self.change(device, SummoningState::Idle, idle_reason);
                return;
            }
            self.stay(device, idle_reason);
            if self.only_unknown_voices(device) {
                self.close_conversation(device, SummoningReason::UnknownVoicesOnly);
                return;
            }
            // The next voice may be anyone's: nothing of this turn's speaker is kept.
            let slot = self.slot(device);
            slot.speaker = None;
            slot.keep_speaker = false;
            slot.answer_waiting = false;
            slot.wake = None;
            slot.ring_kind = None;
            slot.conversation_opened_by_turn = false;
            self.open_follow_up(device, FollowUpReason::Continuous);
            return;
        }
        // The next request is identified afresh, unless the call has one known speaker. A
        // speaker kept for one turn, after a talk-over, is not kept for the rest of the call.
        // Another voice may have spoken in between, in words kept from before the call.
        slot.speaker = slot.call_speaker.clone();
        slot.keep_speaker = slot.speaker.is_some();
        slot.kept_words = false;
        if slot.keep_speaker {
            slot.without_wake = false;
            slot.by_wake_word = false;
        }
        slot.answer_waiting = false;
        slot.wake = None;
        self.change(
            device,
            SummoningState::Listening,
            SummoningReason::CallListensAgain,
        );
    }

    /// Whether the device is in a call.
    pub fn in_call(&self, device: &DeviceId) -> bool {
        self.slots.get(device).is_some_and(|slot| slot.call)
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
        if to == SummoningState::Listening {
            let slot = self.slot(device);
            // A new turn begins. Staying in Listening, as when its voice is recognised,
            // is the same turn.
            if slot.state != SummoningState::Listening {
                slot.speaker_heard = false;
            }
            self.begin_call(device);
        }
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
            score: slot.next_score.take(),
        };
        slot.state = to;
        if to == SummoningState::Refusing && from_state != to {
            slot.refusals = slot.refusals.wrapping_add(1);
        }
        if to != SummoningState::FollowUp {
            slot.follow_up_reason = None;
            slot.speech_began_ms = None;
        }
        if to == SummoningState::Idle && !slot.conversation_open {
            slot.forget_who_spoke();
            // A device that is still muted would not hear the wake word.
            slot.muted = false;
        }
        match to {
            // Nothing of a conversation shows yet, or it is not about one.
            SummoningState::ChoosingDevice | SummoningState::Ringing => {}
            SummoningState::Idle => {
                if slot.close_to_tell && !slot.conversation_open {
                    slot.close_to_tell = false;
                    self.closed.push(device.clone());
                }
            }
            _ => slot.close_to_tell = true,
        }
        let slot = self.slot(device);
        if to == SummoningState::Idle {
            slot.assistant = None;
            slot.wake = None;
            slot.speaker = None;
            slot.keep_speaker = false;
            slot.question_before_wake = None;
            slot.second_try_offered = false;
            slot.is_second_try = false;
            slot.answer_waiting = false;
            slot.ring_kind = None;
            slot.conversation_opened_by_turn = false;
        }
        self.log.record(entry);
    }
}
