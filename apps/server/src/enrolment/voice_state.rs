//! The state of a person's voice: which wake words they record, and what is
//! kept of each part. This is the one place the wake word list is worked out.

use std::collections::BTreeSet;
use std::sync::Mutex;

use tokio::sync::mpsc::UnboundedSender;

use heem_core::ports::PortError;
use heem_protocol::enrolment::{EnrolmentState, VoicePart, VoicePartState};
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use heem_protocol::signin::DeviceKind;
use heem_protocol::{Envelope, MessageId};

use super::{ENROLMENT_SENTENCES, EnrolmentRequirements, RecordingKind, VoiceStore};
use crate::assistants::AssistantStore;
use crate::connection::{Command, Registry};
use crate::identity::Identity;

/// The wake word phrases of one assistant that a person records.
pub struct AssistantWakeWords {
    /// The assistant.
    pub assistant: AssistantId,
    /// The name of the assistant.
    pub name: String,
    /// Its wake word phrases, as typed first, each once.
    pub phrases: Vec<String>,
}

/// The wake words a person records: those of the assistants on all their own
/// devices and on the household's shared devices, whichever device they
/// record on. Assistants oldest first.
pub fn wake_words_of_person(
    assistants: &AssistantStore,
    identity: &Identity,
    person: &PersonId,
) -> Result<Vec<AssistantWakeWords>, PortError> {
    let mut devices: Vec<DeviceId> = identity.devices_of_person(person)?;
    devices.extend(
        identity
            .list_devices()?
            .into_iter()
            .filter(|device| device.kind == DeviceKind::Household && !device.revoked)
            .map(|device| device.id),
    );
    let mut words = Vec::new();
    for assistant in assistants.list()? {
        if !devices
            .iter()
            .any(|device| assistant.devices.contains(device))
        {
            continue;
        }
        let mut phrases: Vec<String> = Vec::new();
        for wake_phrase in assistant.wake_phrases {
            if !phrases.contains(&wake_phrase.phrase) {
                phrases.push(wake_phrase.phrase);
            }
        }
        if phrases.is_empty() {
            continue;
        }
        words.push(AssistantWakeWords {
            assistant: assistant.id,
            name: assistant.name,
            phrases,
        });
    }
    Ok(words)
}

/// Every phrase to record, each once, in order.
pub fn phrases_to_record(list: &[AssistantWakeWords]) -> Vec<String> {
    let mut phrases: Vec<String> = Vec::new();
    for phrase in list.iter().flat_map(|words| &words.phrases) {
        if !phrases.contains(phrase) {
            phrases.push(phrase.clone());
        }
    }
    phrases
}

/// What is kept of each part of a person's voice, and what is still to record.
pub fn voice_state(
    assistants: &AssistantStore,
    identity: &Identity,
    store: &dyn VoiceStore,
    person: &PersonId,
    requirements: EnrolmentRequirements,
) -> Result<EnrolmentState, PortError> {
    let recorded = store.recorded_voice(person)?;
    let count_of =
        |wanted: &RecordingKind| recorded.kinds.iter().filter(|kind| *kind == wanted).count();
    let part_state = |part, kept: usize, needed: usize| VoicePartState {
        part,
        recordings_kept: kept as u32,
        recordings_needed: needed as u32,
        to_record: kept < needed,
    };
    let mut parts = Vec::new();
    for (index, text) in ENROLMENT_SENTENCES {
        parts.push(part_state(
            VoicePart::Sentence {
                index,
                text: text.to_string(),
            },
            count_of(&RecordingKind::Sentence(index)),
            1,
        ));
    }
    for words in wake_words_of_person(assistants, identity, person)? {
        for phrase in words.phrases {
            let kept = count_of(&RecordingKind::WakeWord(phrase.clone()));
            parts.push(part_state(
                VoicePart::WakeWord {
                    phrase,
                    assistant: words.assistant.clone(),
                    assistant_name: words.name.clone(),
                },
                kept,
                requirements.recordings_per_wake_word,
            ));
        }
    }
    Ok(EnrolmentState {
        recorded_since: recorded.recorded_since,
        parts,
    })
}

/// Serialises the read and send of a person's voice state.
static STATE_SEND: Mutex<()> = Mutex::new(());

/// Tell every connected device of a person the state of their voice, but not the
/// admin panel: the state names wake phrases. A failure is logged and nothing more.
///
/// Each message is a full snapshot, so a later one must never be sent before
/// an earlier one. Reading the state and queueing the messages is one step
/// under `STATE_SEND`, like the figure snapshots. Callers call this after
/// their change is committed, so the read sees it.
pub fn send_voice_state_to_person(
    registry: &Registry,
    assistants: &AssistantStore,
    identity: &Identity,
    store: &dyn VoiceStore,
    person: &PersonId,
) {
    // Held across the reads and the enqueues only. `send_to_device` queues on
    // an unbounded channel and does not wait, and nothing here awaits.
    let _serialised = STATE_SEND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let state = match voice_state(
        assistants,
        identity,
        store,
        person,
        EnrolmentRequirements::default(),
    ) {
        Ok(state) => state,
        Err(error) => {
            tracing::warn!("enrolment.state not sent: {error}");
            return;
        }
    };
    let devices = match identity.devices_of_person(person) {
        Ok(devices) => devices,
        Err(error) => {
            tracing::warn!("enrolment.state not sent: {error}");
            return;
        }
    };
    let connected = registry.connected_devices();
    for device in devices.iter().filter(|device| connected.contains(*device)) {
        // The connection renumbers every message it sends.
        match Envelope::new(MessageId(0), &state) {
            Ok(envelope) => registry.send_to_voice_device(device, envelope),
            Err(error) => tracing::warn!("enrolment.state not sent: {error}"),
        }
    }
}

/// Tell one connection the state of its person's voice, as it connects. The
/// read and the queueing are one step under the same lock as the broadcasts,
/// so an older broadcast still being built cannot arrive after this one.
pub fn send_voice_state_to_connection(
    commands: &UnboundedSender<Command>,
    assistants: &AssistantStore,
    identity: &Identity,
    store: &dyn VoiceStore,
    person: &PersonId,
) {
    let _serialised = STATE_SEND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let state = match voice_state(
        assistants,
        identity,
        store,
        person,
        EnrolmentRequirements::default(),
    ) {
        Ok(state) => state,
        Err(error) => {
            tracing::warn!("enrolment.state not sent: {error}");
            return;
        }
    };
    match Envelope::new(MessageId(0), &state) {
        Ok(envelope) => {
            let _ = commands.send(Command::Send(envelope));
        }
        Err(error) => tracing::warn!("enrolment.state not sent: {error}"),
    }
}

/// Tell every person with a connected device the state of their voice.
pub fn send_voice_state_to_connected_people(
    registry: &Registry,
    assistants: &AssistantStore,
    identity: &Identity,
    store: &dyn VoiceStore,
) {
    let mut people: BTreeSet<PersonId> = BTreeSet::new();
    for device in registry.connected_devices() {
        match identity.device_by_id(&device) {
            Ok(Some(found)) => people.extend(found.person),
            Ok(None) => {}
            Err(error) => tracing::warn!("a device could not be read: {error}"),
        }
    }
    for person in people {
        send_voice_state_to_person(registry, assistants, identity, store, &person);
    }
}
