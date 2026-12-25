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
use heem_core::notifications::{ToSpeak, spoken::is_worth_speaking};
use heem_protocol::ids::{AssistantId, DeviceId, Timestamp};
use heem_protocol::notifications::{Notification, NotificationId, NotificationOwner};
use heem_voice::stream::AnnouncementEnd;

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

/// One notification on its way to be spoken. Dropped anywhere on the way, it counts as not
/// spoken, so it is never lost.
pub struct SpokenNotice {
    /// What is said.
    pub text: String,
    /// The assistant that sent it, whose voice speaks it. `None`: the device's first one.
    pub sent_by_assistant: Option<AssistantId>,
    /// What the assistant is told was said, for a question about it. It never holds text
    /// that came from outside the house.
    pub said_for_follow_up: String,
    /// Where the end goes. Taken once it is told.
    ended: Option<(EndedSpeeches, DeviceId, NotificationId)>,
}

impl SpokenNotice {
    /// Say how it ended.
    pub fn end(mut self, end: AnnouncementEnd) {
        self.tell(end);
    }

    fn tell(&mut self, end: AnnouncementEnd) {
        if let Some((ended, device, notification_id)) = self.ended.take() {
            // Only noted: this may run anywhere, also with the notifications locked.
            ended.lock().unwrap().push(EndedSpeech {
                device,
                notification_id,
                end,
            });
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

/// What one device says now, and what waits.
#[derive(Default)]
struct DeviceSpeech {
    speaking: Option<NotificationId>,
    waiting: VecDeque<NotificationId>,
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
            ended: Some((
                self.ended.clone(),
                device.clone(),
                said.copy.notification_id,
            )),
        })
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
        let mut alerts = Vec::new();
        let mut notices = Vec::new();
        for ended in std::mem::take(&mut *self.speech.ended.lock().unwrap()) {
            let Some(speech) = devices
                .get_mut(&ended.device)
                .filter(|speech| speech.speaking.as_ref() == Some(&ended.notification_id))
            else {
                continue;
            };
            speech.speaking = None;
            match ended.end {
                AnnouncementEnd::Busy => speech.waiting.push_front(ended.notification_id),
                AnnouncementEnd::NotSpoken => {
                    alerts.push((ended.notification_id, ended.device));
                }
                AnnouncementEnd::Spoken | AnnouncementEnd::Cut => {}
            }
        }
        for (device, speech) in devices.iter_mut() {
            while speech.speaking.is_none()
                && let Some(id) = speech.waiting.pop_front()
            {
                // Settled, seen or in quiet hours by now: it is on the device's list.
                let Some(said) = hub.to_speak(&id, device, now, at) else {
                    continue;
                };
                let still_speaks =
                    hub.is_connected(device) && !is_late(&said.copy, now) && path.can_speak(device);
                if !still_speaks {
                    alerts.push((id, device.clone()));
                    continue;
                }
                if !path.is_free(device) {
                    speech.waiting.push_front(id);
                    break;
                }
                let name = match &said.copy.owner {
                    NotificationOwner::Person { person } => self.directory.person_name(person),
                    NotificationOwner::Household => None,
                };
                match self.speech.notice(device, said, name) {
                    Some(notice) => {
                        speech.speaking = Some(id);
                        notices.push((device.clone(), notice));
                    }
                    None => alerts.push((id, device.clone())),
                }
            }
        }
        devices.retain(|_, speech| speech.speaking.is_some() || !speech.waiting.is_empty());
        drop(devices);
        let mut out = Vec::new();
        for (id, device) in alerts {
            out.extend(hub.alert_with_sound(&id, &device, now, at));
        }
        let sends = self.envelopes(out);
        if !sends.is_empty() {
            self.save(&hub);
        }
        drop(hub);
        self.send_built(sends);
        for (device, notice) in notices {
            path.speak(&device, notice);
        }
    }
}
