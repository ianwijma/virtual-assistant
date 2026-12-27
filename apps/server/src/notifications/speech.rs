//! Speaking the notifications that arrive spoken (decision 1519).
//!
//! The device shows such a notification at once, without a sound, and the server speaks it
//! over the voice path. It never cuts in: while the device is in a conversation, a call or a
//! turn, it waits here, for ten minutes after it arrived at most. One that ends up not spoken
//! alerts with the normal sound, so nothing is missed.
//!
//! What waits to be spoken is kept in memory and forgotten on a restart. The notification
//! itself is stored, and the device has it.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, Weak};

use heem_core::notifications::{SPOKEN_WITHIN_MS, SpokenDetail, spoken_text, who_it_is_for};
use heem_core::notifications::{
    ToSpeak,
    spoken::{READ_IN_A_ROW, and_more, is_worth_speaking},
};
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{Notification, NotificationId, NotificationOwner};
use heem_voice::stream::AnnouncementEnd;
use tokio::sync::oneshot;

use super::service::NotificationService;

/// The way to a device's voice. Its first two methods are called with the hub locked: they
/// take neither the hub nor the connections.
pub trait SpeechPath: Send + Sync {
    /// Whether the device plays speech now: it has a speaker and a way to play it, its
    /// sounds are on, and the server has a voice.
    fn can_speak(&self, device: &DeviceId) -> bool;
    /// Whether the device is in no conversation, call or turn.
    fn is_free(&self, device: &DeviceId) -> bool;
    /// Speak it. How it ends is told through the notice itself.
    fn speak(&self, device: &DeviceId, notice: SpokenNotice);
}

/// How the speaking of one notification on one device ended.
struct EndedSpeech {
    device: DeviceId,
    notification_id: NotificationId,
    end: AnnouncementEnd,
}

type EndedSpeeches = Arc<Mutex<Vec<EndedSpeech>>>;

/// One notification, or the reply to a card's button, on its way to be spoken. Dropped
/// anywhere on the way, it counts as not spoken, so it is never lost.
pub struct SpokenNotice {
    /// What is said.
    pub text: String,
    /// The assistant that sent it, whose voice speaks it. `None`: the device's first one.
    pub sent_by_assistant: Option<AssistantId>,
    /// What the assistant is told was said, for a question about it. It never holds text
    /// that came from outside the house.
    pub said_for_follow_up: String,
    /// Another one follows: the device does not listen for a question yet.
    pub more_follows: bool,
    /// Set for the reply to a card's button, which belongs to an open conversation.
    pub card_reply: Option<CardReplyFor>,
    /// Where the end goes. Taken once it is told.
    ended: Option<EndGoesTo>,
}

/// Whose reply to a card's button it is, noted at the press. It is looked at again right
/// before the reply is said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardReplyFor {
    /// How many times End was pressed on the device before it. One more, and the conversation
    /// the reply belongs to is over.
    pub ends_before: u64,
    /// On a household device: the number of the conversation that was open. The reply is not
    /// said in another one.
    pub conversation_serial: Option<u64>,
    /// The person who was recognised by voice on a household device. The reply is said only
    /// while they still are, and is cut when that turns out to be wrong.
    pub recognised: Option<PersonId>,
}

/// Who is told how it ended.
enum EndGoesTo {
    Notifications(EndedSpeeches, DeviceId, NotificationId),
    CardReply(oneshot::Sender<AnnouncementEnd>),
}

impl SpokenNotice {
    /// The reply to a card's button, and what tells how it ended. The device does not listen
    /// for a question after it: the conversation goes on as it was.
    pub fn card_reply(
        text: String,
        assistant: AssistantId,
        reply_for: CardReplyFor,
    ) -> (Self, oneshot::Receiver<AnnouncementEnd>) {
        let (ended, end) = oneshot::channel();
        let notice = Self {
            text,
            sent_by_assistant: Some(assistant),
            said_for_follow_up: String::new(),
            more_follows: true,
            card_reply: Some(reply_for),
            ended: Some(EndGoesTo::CardReply(ended)),
        };
        (notice, end)
    }

    /// Say how it ended.
    pub fn end(mut self, end: AnnouncementEnd) {
        self.tell(end);
    }

    fn tell(&mut self, end: AnnouncementEnd) {
        match self.ended.take() {
            // Only noted: this may run anywhere, also with the notifications locked.
            Some(EndGoesTo::Notifications(ended, device, notification_id)) => {
                ended.lock().unwrap().push(EndedSpeech {
                    device,
                    notification_id,
                    end,
                });
            }
            Some(EndGoesTo::CardReply(ended)) => {
                let _ = ended.send(end);
            }
            None => {}
        }
    }
}

impl Drop for SpokenNotice {
    fn drop(&mut self) {
        self.tell(AnnouncementEnd::NotSpoken);
    }
}

impl fmt::Debug for SpokenNotice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Not the text: it may be personal.
        f.debug_struct("SpokenNotice").finish_non_exhaustive()
    }
}

/// What one device says now, and what waits. It is forgotten once nothing is left.
#[derive(Default)]
struct DeviceSpeech {
    /// What is said now: one notification, or all those that "and 7 more" stands for.
    speaking: Vec<NotificationId>,
    waiting: VecDeque<NotificationId>,
    /// How many were read since the device last had nothing left to say.
    read_in_a_row: usize,
}

/// What waits to be spoken, for every device.
#[derive(Default)]
pub(super) struct SpeechQueues {
    path: std::sync::OnceLock<Weak<dyn SpeechPath>>,
    devices: Mutex<HashMap<DeviceId, DeviceSpeech>>,
    ended: EndedSpeeches,
}

impl SpeechQueues {
    fn path(&self) -> Option<Arc<dyn SpeechPath>> {
        self.path.get().and_then(Weak::upgrade)
    }

    /// Queue a notification that is delivered to a device now. `false` when it is not to be
    /// spoken there: then it alerts with a sound. Called with the hub locked.
    pub(super) fn queue(
        &self,
        device: &DeviceId,
        notification: &Notification,
        now: Timestamp,
    ) -> bool {
        let speaks = is_worth_speaking(notification)
            && !is_late(notification, now)
            && self.path().is_some_and(|path| path.can_speak(device));
        if speaks {
            self.devices
                .lock()
                .unwrap()
                .entry(device.clone())
                .or_default()
                .waiting
                .push_back(notification.notification_id.clone());
        }
        speaks
    }

    fn is_empty(&self) -> bool {
        self.devices.lock().unwrap().is_empty()
    }

    fn notice(
        &self,
        device: &DeviceId,
        said: ToSpeak,
        name: Option<String>,
    ) -> Option<SpokenNotice> {
        let detail = match (&said.copy.owner, said.on_household_device) {
            // Without a name the device cannot say who it is for: it says nothing.
            (NotificationOwner::Person { .. }, true) if said.owner_only => {
                SpokenDetail::OnlyWhoItIsFor(name.as_deref()?)
            }
            (NotificationOwner::Person { .. }, true) => {
                SpokenDetail::WhoItIsForAndContent(name.as_deref()?)
            }
            _ => SpokenDetail::Content,
        };
        let text = spoken_text(&said.copy, detail)?;
        let said_for_follow_up = if said.sent_by_assistant.is_some() {
            text.clone()
        } else {
            who_it_is_for(&said.copy, name.as_deref().unwrap_or("Everyone"))
        };
        Some(SpokenNotice {
            text,
            sent_by_assistant: said.sent_by_assistant,
            said_for_follow_up,
            more_follows: false,
            card_reply: None,
            ended: Some(EndGoesTo::Notifications(
                self.ended.clone(),
                device.clone(),
                said.copy.notification_id,
            )),
        })
    }

    /// The notice that stands for all of these: only how many there are.
    fn notice_of_the_rest(&self, device: &DeviceId, ids: &[NotificationId]) -> SpokenNotice {
        let text = and_more(ids.len());
        SpokenNotice {
            said_for_follow_up: text.clone(),
            text,
            sent_by_assistant: None,
            more_follows: false,
            card_reply: None,
            ended: Some(EndGoesTo::Notifications(
                self.ended.clone(),
                device.clone(),
                ids[0].clone(),
            )),
        }
    }
}

/// Whether a notification arrived too long ago to be spoken.
fn is_late(notification: &Notification, now: Timestamp) -> bool {
    now.0.saturating_sub(notification.arrived_at.0) > SPOKEN_WITHIN_MS
}

impl NotificationService {
    /// Say how the devices are spoken to. Set once.
    pub fn set_speech_path(&self, path: Weak<dyn SpeechPath>) {
        if self.speech.path.set(path).is_err() {
            tracing::warn!("the speech path was already set");
        }
    }

    /// Speak what waits on every device that is free, and alert with a sound for what was not
    /// spoken. The server calls this every second.
    pub fn speak_waiting(&self) {
        let _order = self.send_order.lock().unwrap();
        self.speak_waiting_in_order();
    }

    /// [`Self::speak_waiting`], for a caller that holds `send_order` and not the hub.
    pub(super) fn speak_waiting_in_order(&self) {
        if self.speech.is_empty() {
            return;
        }
        let Some(path) = self.speech.path() else {
            return;
        };
        let now = self.clock.now();
        let at = self.calendar.local_time(now);
        let mut hub = self.hub.lock().unwrap();
        let mut devices = self.speech.devices.lock().unwrap();
        // Those that are not spoken. The device shows them all already, so one sound is
        // enough: that of the newest.
        let mut unspoken: HashMap<DeviceId, NotificationId> = HashMap::new();
        // Quiet hours began: each waits for their end, like any other notification.
        let mut held = Vec::new();
        let mut notices = Vec::new();
        for ended in std::mem::take(&mut *self.speech.ended.lock().unwrap()) {
            let Some(speech) = devices
                .get_mut(&ended.device)
                .filter(|speech| speech.speaking.first() == Some(&ended.notification_id))
            else {
                continue;
            };
            let ids = std::mem::take(&mut speech.speaking);
            match ended.end {
                AnnouncementEnd::Busy => {
                    if ids.len() == 1 {
                        speech.read_in_a_row = speech.read_in_a_row.saturating_sub(1);
                    }
                    for id in ids.into_iter().rev() {
                        speech.waiting.push_front(id);
                    }
                }
                AnnouncementEnd::NotSpoken => {
                    // The newest that still needs an alert.
                    let newest = ids
                        .into_iter()
                        .rev()
                        .find(|id| hub.to_speak(id, &ended.device, now).is_some());
                    if let Some(newest) = newest {
                        unspoken.insert(ended.device, newest);
                    }
                }
                AnnouncementEnd::Spoken | AnnouncementEnd::Cut => {}
            }
        }
        for (device, speech) in devices.iter_mut() {
            if !speech.speaking.is_empty() || speech.waiting.is_empty() {
                continue;
            }
            let quiet = hub.hold_back(device, at);
            let speaks = hub.is_connected(device) && path.can_speak(device);
            for id in std::mem::take(&mut speech.waiting) {
                // Settled or seen by now: it needs no alert any more.
                let Some(said) = hub.to_speak(&id, device, now) else {
                    continue;
                };
                if quiet {
                    held.push((id, device.clone()));
                } else if !speaks || is_late(&said.copy, now) {
                    unspoken.insert(device.clone(), id);
                } else {
                    speech.waiting.push_back(id);
                }
            }
            if speech.waiting.is_empty() {
                continue;
            }
            if !path.is_free(device) {
                // Something else is said in between: what waits is a pile of its own.
                speech.read_in_a_row = 0;
                continue;
            }
            if speech.read_in_a_row >= READ_IN_A_ROW {
                speech.speaking = std::mem::take(&mut speech.waiting).into();
                let notice = self.speech.notice_of_the_rest(device, &speech.speaking);
                notices.push((device.clone(), notice));
                continue;
            }
            while let Some(id) = speech.waiting.pop_front() {
                let Some(said) = hub.to_speak(&id, device, now) else {
                    continue;
                };
                let name = match &said.copy.owner {
                    NotificationOwner::Person { person } => self.directory.person_name(person),
                    NotificationOwner::Household => None,
                };
                let Some(mut notice) = self.speech.notice(device, said, name) else {
                    unspoken.insert(device.clone(), id);
                    continue;
                };
                notice.more_follows = !speech.waiting.is_empty();
                speech.speaking = vec![id];
                speech.read_in_a_row += 1;
                notices.push((device.clone(), notice));
                break;
            }
        }
        devices.retain(|_, speech| !speech.speaking.is_empty() || !speech.waiting.is_empty());
        drop(devices);
        let mut out = Vec::new();
        let alerted = !held.is_empty() || !unspoken.is_empty();
        let unspoken = unspoken.into_iter().map(|(device, id)| (id, device));
        for (id, device) in held.into_iter().chain(unspoken) {
            out.extend(hub.alert_with_sound(&id, &device, now, at));
        }
        let sends = self.envelopes(out);
        // Also when nothing goes out now: one held for the morning is stored.
        if alerted {
            self.save(&hub);
        }
        drop(hub);
        self.send_built(sends);
        for (device, notice) in notices {
            path.speak(&device, notice);
        }
    }
}
