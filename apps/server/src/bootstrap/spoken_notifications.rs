//! The way from a notification that arrives spoken to the voice of a device.

use std::sync::{Arc, Mutex};

use heem_core::character::without_tag_brackets;
use heem_core::settings::SettingOwner;
use heem_protocol::ids::{AssistantId, DeviceId};
use heem_protocol::signin::DeviceForm;
use heem_voice::stream::AnnouncementEnd;

use super::VoiceWiring;
use crate::assistants::AssistantStore;
use crate::connection::Registry;
use crate::identity::Identity;
use crate::notifications::{CardReplyFor, SpeechPath, SpokenNotice};
use crate::settings::SqliteSettingStore;

/// The device setting that holds whether its sounds are on, other than in a conversation.
const OTHER_SOUNDS_SETTING: &str = "other_sounds";

/// Speaks notifications through the voice loops of the connected devices.
pub struct VoiceSpeechPath {
    voice: Arc<VoiceWiring>,
    assistants: Arc<AssistantStore>,
    identity: Identity,
    settings: SqliteSettingStore,
    connections: Arc<Registry>,
}

impl VoiceSpeechPath {
    /// A path over the voice wiring and the live connections.
    pub fn new(
        voice: Arc<VoiceWiring>,
        assistants: Arc<AssistantStore>,
        identity: Identity,
        settings: SqliteSettingStore,
        connections: Arc<Registry>,
    ) -> Self {
        Self {
            voice,
            assistants,
            identity,
            settings,
            connections,
        }
    }

    fn sounds_are_on(&self, device: &DeviceId) -> bool {
        let owner = SettingOwner::Device(device.clone());
        match self.settings.value(&owner, OTHER_SOUNDS_SETTING) {
            Ok(value) => value.and_then(|value| value.as_bool()).unwrap_or(true),
            Err(error) => {
                tracing::warn!(%error, "cannot read whether a device's sounds are on");
                false
            }
        }
    }
}

impl SpeechPath for VoiceSpeechPath {
    fn can_speak(&self, device: &DeviceId) -> bool {
        let has_speaker = matches!(self.identity.device_record(device),
            Ok(Some(record)) if !record.revoked && record.capabilities.speaker);
        // A phone or a tablet plays speech only while its voice service runs, which streams
        // its microphone: then it has a voice loop. A desktop's app plays it at any time.
        let is_desktop = matches!(
            self.identity.device_form(device),
            Ok(Some(DeviceForm::Desktop))
        );
        has_speaker
            && self.voice.can_announce(device, is_desktop)
            && self.sounds_are_on(device)
            && self
                .assistants
                .assigned_to(device)
                .is_ok_and(|assigned| !assigned.is_empty())
    }

    fn is_free(&self, device: &DeviceId) -> bool {
        self.voice.is_free(device)
    }

    fn speak(&self, device: &DeviceId, notice: SpokenNotice) {
        self.connections.speak_notification(device, notice);
    }
}

/// The notification a voice session says, shared by the two sides of the session.
#[derive(Default)]
pub struct Announcing {
    /// Handed over, and not started.
    ready: Mutex<Option<SpokenNotice>>,
    /// Being said, with the assistant a question about it goes to.
    said_now: Mutex<Option<(SpokenNotice, AssistantId)>>,
    /// Whose card reply it is that is being said, until its first sound goes out.
    unheard_card_reply: Mutex<Option<CardReplyFor>>,
    /// What was said last, for the conversation with this number that it opened.
    said_last: Mutex<Option<(u64, String)>>,
}

impl Announcing {
    /// Hand over what is to be said next. One that still waited counts as not spoken.
    pub fn hand_over(&self, notice: SpokenNotice) {
        *self.ready.lock().unwrap() = Some(notice);
    }

    /// Take what is to be said next.
    pub fn take_ready(&self) -> Option<SpokenNotice> {
        self.ready.lock().unwrap().take()
    }

    /// It is being said. Gives its text.
    pub fn begin(&self, notice: SpokenNotice, follow_up_assistant: AssistantId) -> String {
        let text = notice.text.clone();
        *self.unheard_card_reply.lock().unwrap() = notice.card_reply.clone();
        *self.said_now.lock().unwrap() = Some((notice, follow_up_assistant));
        text
    }

    /// The first sound of a card reply is about to go out: whose it is, once.
    pub fn take_unheard_card_reply(&self) -> Option<CardReplyFor> {
        self.unheard_card_reply.lock().unwrap().take()
    }

    /// It ended. Gives what was said and the assistant for a question about it, when it was
    /// said to the end and no other one follows it.
    pub fn end(&self, end: AnnouncementEnd) -> Option<(String, AssistantId)> {
        // The loop is busy, maybe with what is said now: only the one that waits hears of it.
        if end == AnnouncementEnd::Busy {
            if let Some(notice) = self.take_ready() {
                notice.end(end);
            }
            return None;
        }
        let said_now = self.said_now.lock().unwrap().take();
        if let Some((notice, assistant)) = said_now {
            let said = notice.said_for_follow_up.clone();
            let listens = end == AnnouncementEnd::Spoken && !notice.more_follows;
            notice.end(end);
            return listens.then_some((said, assistant));
        }
        // The loop could not start it.
        if let Some(notice) = self.take_ready() {
            notice.end(end);
        }
        None
    }

    /// The device listens for a question about what was said, in this conversation.
    pub fn note_said(&self, conversation_serial: u64, said: String) {
        *self.said_last.lock().unwrap() = Some((conversation_serial, said));
    }

    /// What the assistant is told in the first turn after a notification was spoken.
    pub fn prompt_note(&self, conversation_serial: Option<u64>) -> Option<String> {
        let (serial, said) = self.said_last.lock().unwrap().take()?;
        (Some(serial) == conversation_serial).then(|| {
            // It can be an email's subject: what the model repeats of it is no tag of its own.
            let said = without_tag_brackets(&said);
            format!(
                "\nThis device just said a notification aloud: \"{said}\" \
                 The person may be talking about it.\n"
            )
        })
    }
}
