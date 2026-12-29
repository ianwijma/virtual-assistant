//! Which conversations go on at each device now, spoken and typed. Memory only: after a
//! restart no device is in a conversation.

use std::collections::HashMap;
use std::sync::Mutex;

use heem_protocol::ids::DeviceId;

use super::{CONVERSATION_STOPS_AFTER, Conversations, SpeakerKey};

/// The conversations of every device.
#[derive(Default)]
pub(super) struct DeviceConversations {
    devices: Mutex<HashMap<DeviceId, OnDevice>>,
}

/// What goes on at one device.
#[derive(Default)]
struct OnDevice {
    /// The conversations that were spoken in since the device's voice conversation
    /// opened: one for each person (or the guests) with an assistant.
    spoken: HashMap<SpeakerKey, SpokenConversation>,
    typed: Option<TypedConversation>,
    /// The conversation the device shows: the one a person's words went into last.
    shown_conversation_id: Option<String>,
}

struct SpokenConversation {
    conversation_id: String,
    /// The latest turn in it was typed. It then goes on as a typed one does.
    typed_last: bool,
}

/// The typed conversation of a device. It stops two minutes after its last turn.
struct TypedConversation {
    conversation_id: Option<String>,
    running_turns: usize,
    quiet_since_ms: u64,
}

impl TypedConversation {
    fn stopped(&self, now_ms: u64) -> bool {
        let stops_after = CONVERSATION_STOPS_AFTER.as_millis() as u64;
        self.running_turns == 0 && now_ms >= self.quiet_since_ms.saturating_add(stops_after)
    }
}

/// A turn that is not spoken and runs on a device. Its end is when this is dropped, also
/// when the turn is cancelled.
pub(super) struct TypedTurnGuard<'a> {
    conversations: &'a Conversations,
    device: DeviceId,
}

impl Drop for TypedTurnGuard<'_> {
    fn drop(&mut self) {
        let now = self.conversations.clock.monotonic_ms();
        let mut devices = self.conversations.on_devices.devices.lock().unwrap();
        if let Some(typed) = devices
            .get_mut(&self.device)
            .and_then(|on_device| on_device.typed.as_mut())
        {
            typed.running_turns = typed.running_turns.saturating_sub(1);
            typed.quiet_since_ms = now;
        }
    }
}

impl Conversations {
    /// A turn that is not spoken starts on the device.
    pub(super) fn typed_turn(&self, device: &DeviceId) -> TypedTurnGuard<'_> {
        let mut devices = self.on_devices.devices.lock().unwrap();
        let typed = devices
            .entry(device.clone())
            .or_default()
            .typed
            .get_or_insert(TypedConversation {
                conversation_id: None,
                running_turns: 0,
                quiet_since_ms: 0,
            });
        typed.running_turns += 1;
        TypedTurnGuard {
            conversations: self,
            device: device.clone(),
        }
    }

    /// The conversation this speaker has in the device's open voice conversation. It goes
    /// on for as long as that is open, however long nobody spoke.
    pub(super) fn open_voice_conversation(
        &self,
        device: &DeviceId,
        speaker: &SpeakerKey,
    ) -> Option<String> {
        let devices = self.on_devices.devices.lock().unwrap();
        let spoken = devices.get(device)?.spoken.get(speaker)?;
        Some(spoken.conversation_id.clone())
    }

    /// Whether the conversation belongs to the device's open voice conversation. A card
    /// pressed in it is part of that one, and ends with it.
    pub(super) fn is_open_by_voice(&self, device: &DeviceId, conversation: &str) -> bool {
        let devices = self.on_devices.devices.lock().unwrap();
        devices.get(device).is_some_and(|on_device| {
            on_device
                .spoken
                .values()
                .any(|spoken| spoken.conversation_id == conversation)
        })
    }

    /// Whether text from outside the house was read in the device's open voice
    /// conversation. When it cannot be read, it counts as yes.
    pub fn voice_conversation_read_outside(&self, device: &DeviceId) -> bool {
        let conversations: Vec<String> = {
            let devices = self.on_devices.devices.lock().unwrap();
            let spoken = devices.get(device).map(|on_device| &on_device.spoken);
            spoken
                .into_iter()
                .flat_map(|spoken| spoken.values())
                .map(|spoken| spoken.conversation_id.clone())
                .collect()
        };
        conversations.iter().any(|conversation| {
            self.conversation_is_marked(conversation)
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "cannot read what a conversation holds");
                    true
                })
        })
    }

    /// A person's words went into this conversation on the device.
    pub(super) fn note_turn(
        &self,
        device: &DeviceId,
        speaker: SpeakerKey,
        conversation: &str,
        spoken: bool,
    ) {
        let mut devices = self.on_devices.devices.lock().unwrap();
        let on_device = devices.entry(device.clone()).or_default();
        on_device.shown_conversation_id = Some(conversation.to_string());
        if spoken {
            on_device.spoken.insert(
                speaker,
                SpokenConversation {
                    conversation_id: conversation.to_string(),
                    typed_last: false,
                },
            );
            return;
        }
        if let Some(open) = on_device.spoken.get_mut(&speaker) {
            open.conversation_id = conversation.to_string();
            open.typed_last = true;
        }
        if let Some(typed) = &mut on_device.typed {
            typed.conversation_id = Some(conversation.to_string());
        }
    }

    /// A person answered a card of this conversation on the device, which shows it now.
    pub(super) fn now_shown(&self, device: &DeviceId, conversation: &str) {
        let mut devices = self.on_devices.devices.lock().unwrap();
        let on_device = devices.entry(device.clone()).or_default();
        on_device.shown_conversation_id = Some(conversation.to_string());
    }

    /// An answer that no words on the device asked for comes in this conversation. The
    /// device shows it as its own only when nothing else goes on there.
    pub(super) fn shown_if_nothing_else(&self, device: &DeviceId, conversation: &str) {
        let mut devices = self.on_devices.devices.lock().unwrap();
        let on_device = devices.entry(device.clone()).or_default();
        on_device
            .shown_conversation_id
            .get_or_insert_with(|| conversation.to_string());
    }

    /// Whether this is the conversation the device shows.
    pub(super) fn is_shown(&self, device: &DeviceId, conversation: &str) -> bool {
        self.shown_conversation(device).as_deref() == Some(conversation)
    }

    /// The conversation the device shows, also when it is over.
    pub(super) fn shown_conversation(&self, device: &DeviceId) -> Option<String> {
        let devices = self.on_devices.devices.lock().unwrap();
        devices.get(device)?.shown_conversation_id.clone()
    }

    /// The device's voice conversation closed: what was spoken in it is over, and the next
    /// request starts a new conversation. One that went on by typing, or on another device,
    /// stays. Gives whether the device's conversation goes on by typing, so it is not told
    /// that it closed.
    pub fn voice_conversation_closed(&self, device: &DeviceId) -> bool {
        let (ended, goes_on) = {
            let now = self.clock.monotonic_ms();
            let mut devices = self.on_devices.devices.lock().unwrap();
            let Some(on_device) = devices.get_mut(device) else {
                return false;
            };
            let spoken = std::mem::take(&mut on_device.spoken);
            let typed_goes_on = on_device
                .typed
                .as_ref()
                .is_some_and(|typed| !typed.stopped(now));
            // Another speaker's words must not stay on the screen because somebody types.
            let goes_on = typed_goes_on && spoken.values().all(|one| one.typed_last);
            if !goes_on {
                devices.remove(device);
            }
            let ended: Vec<String> = spoken
                .into_values()
                .filter(|one| !one.typed_last)
                .map(|one| one.conversation_id)
                .collect();
            (ended, goes_on)
        };
        for conversation in ended {
            let elsewhere = match self.store.speaker_and_last_device(&conversation) {
                Ok(found) => found.is_some_and(|(_, last_device)| last_device != *device),
                Err(error) => {
                    tracing::warn!(%error, "cannot read where a conversation was last");
                    false
                }
            };
            if !elsewhere {
                self.end_conversation(&conversation);
            }
        }
        goes_on
    }

    /// The person ended the conversation on the device, with End: also a typed one.
    pub fn ended_on_device(&self, device: &DeviceId) {
        let Some(on_device) = self.on_devices.devices.lock().unwrap().remove(device) else {
            return;
        };
        let typed = on_device.typed.and_then(|typed| typed.conversation_id);
        for conversation in on_device
            .spoken
            .into_values()
            .map(|spoken| spoken.conversation_id)
            .chain(typed)
        {
            self.end_conversation(&conversation);
        }
    }

    /// The devices whose typed conversation stopped since the last call.
    pub fn take_stopped_typing(&self) -> Vec<DeviceId> {
        let now = self.clock.monotonic_ms();
        let mut devices = self.on_devices.devices.lock().unwrap();
        let mut stopped = Vec::new();
        for (device, on_device) in devices.iter_mut() {
            if on_device
                .typed
                .as_ref()
                .is_some_and(|typed| typed.stopped(now))
            {
                on_device.typed = None;
                stopped.push(device.clone());
            }
        }
        devices.retain(|_, on_device| on_device.typed.is_some() || !on_device.spoken.is_empty());
        stopped
    }

    fn end_conversation(&self, conversation: &str) {
        if let Err(error) = self.store.end(conversation) {
            tracing::warn!("the conversation was not ended: {error}");
        }
    }
}
