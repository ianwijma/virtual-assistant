//! Between Kotlin, the page and the phone's own settings: when the phone
//! listens ([`crate::phone_listening`]) and what rings
//! ([`crate::phone_alarms`]). It belongs to the process, like the relay.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use heem_bridge::relay::{RelayCore, SessionSender};
use heem_core::timers::device::DeviceTimerStore;
use heem_core::timers::{SNOOZE_MS, TimerKind};
use heem_protocol::Envelope;
use heem_protocol::enrolment::EnrolmentState;
use heem_protocol::ids::Timestamp;
use heem_protocol::notifications::{NotificationActed, NotificationAction, NotificationId};
use serde::Serialize;

use crate::lock;
use crate::phone_alarms::{AlarmAct, AlarmsTold, PhoneAlarms};
use crate::phone_listening::{self, ListeningRule, PhoneSurroundings};
use crate::storage::DeviceStore;
use crate::storage::phone_settings::PhoneListeningSetting;
use crate::timers::now;

/// The store of the running relay. Apart from the relay's own lock, which is
/// held for as long as one starts: Kotlin asks on its main thread.
static STORE: OnceLock<Arc<DeviceStore>> = OnceLock::new();

/// A call is on: the person started it, so it has the microphone whatever the
/// switches say.
static CALL_ON: AtomicBool = AtomicBool::new(false);

static LISTENER: Mutex<Option<Arc<dyn PhoneListener>>> = Mutex::new(None);

/// What the person did with a ring, for the next step of the timers runner.
static ACTS: LazyLock<Arc<Mutex<Vec<AlarmAct>>>> = LazyLock::new(Arc::default);

/// What the person did with a ring the server sent, until it went out.
static SERVER_RING_ACTS: Mutex<Vec<NotificationActed>> = Mutex::new(Vec::new());

/// What Kotlin hears of. Called on threads of the relay and the timers: it must
/// return quickly.
#[uniffi::export(with_foreign)]
pub trait PhoneListener: Send + Sync {
    /// Whether the phone may listen may have changed: ask
    /// [`phone_listening_now`] again.
    fn listening_changed(&self);

    /// What rings on this phone and what waits to, all of it.
    fn alarms_changed(&self, alarms: PhoneAlarms);

    /// These need not be handed to [`phone_alarms_acted`] again.
    fn alarm_acts_settled(&self, acts: Vec<AlarmAct>);
}

/// Whether the phone may have its microphone open.
#[derive(uniffi::Record)]
pub struct PhoneListeningNow {
    /// It may be open now.
    pub microphone_open: bool,
    /// It may have to open while the app is not on the screen: do not give up
    /// the right to it.
    pub may_open_in_background: bool,
}

/// Whether the phone may listen, with the app on the screen or not and the
/// device locked or not. Before the store is open it listens as a new phone
/// does. Must not block.
#[uniffi::export]
pub fn phone_listening_now(app_open: bool, locked: bool) -> PhoneListeningNow {
    let call_on = CALL_ON.load(Ordering::SeqCst);
    let surroundings = PhoneSurroundings { app_open, locked };
    let Some(store) = STORE.get() else {
        return PhoneListeningNow {
            microphone_open: app_open && !locked,
            may_open_in_background: false,
        };
    };
    match ListeningRule::of(store) {
        Ok(rule) => PhoneListeningNow {
            microphone_open: call_on || rule.hears_wake_word(surroundings),
            may_open_in_background: call_on || rule.listens_in_background(),
        },
        Err(error) => {
            // Not known: a microphone that should be off stays off.
            eprintln!("heem: could not read when this phone listens: {error}");
            PhoneListeningNow {
                microphone_open: call_on,
                may_open_in_background: call_on,
            }
        }
    }
}

/// Register Kotlin's listener, at the start of the process and before the
/// relay. `acts` are the ones an earlier process did not see settled.
#[uniffi::export]
pub fn phone_listen(listener: Arc<dyn PhoneListener>, acts: Vec<AlarmAct>) {
    *lock(&LISTENER) = Some(listener);
    phone_alarms_acted(acts);
}

/// The person stopped or snoozed these. They are kept until the timers took
/// them in ([`PhoneListener::alarm_acts_settled`]). Must not block.
#[uniffi::export]
pub fn phone_alarms_acted(acts: Vec<AlarmAct>) {
    let mut waiting = lock(&ACTS);
    for act in acts {
        if !waiting.contains(&act) {
            waiting.push(act);
        }
    }
}

/// The person stopped or snoozed a ring that the server sent as a
/// notification. Without a connection it goes out with the next one.
#[uniffi::export]
pub fn phone_server_ring_acted(notification_id: String, snoozed: bool, acted_at: i64) {
    let action = if snoozed {
        NotificationAction::Snooze {
            until: Some(Timestamp(acted_at + SNOOZE_MS)),
        }
    } else {
        NotificationAction::Acknowledge
    };
    lock(&SERVER_RING_ACTS).push(NotificationActed {
        notification_id: NotificationId(notification_id),
        action,
    });
    if let Some(sender) = crate::phone_relay::session_sender() {
        send_server_ring_acts(sender);
    }
}

/// Whether the timer of a ring the server sent is an alarm, by this phone's
/// copy, which holds those of the whole household. One it does not know is
/// taken for an alarm. Reads the store: not on the main thread.
#[uniffi::export]
pub fn phone_ring_is_alarm(timer_id: String) -> bool {
    let timers = STORE.get().and_then(|store| store.load_timers().ok());
    timers
        .into_iter()
        .flatten()
        .find(|timer| timer.timer_id.0 == timer_id)
        .is_none_or(|timer| timer.timer_kind == TimerKind::Alarm)
}

/// Whether the person wants alarms to ring through Do Not Disturb.
#[uniffi::export]
pub fn phone_rings_through_do_not_disturb() -> bool {
    STORE
        .get()
        .is_some_and(|store| store.rings_through_do_not_disturb().unwrap_or(false))
}

/// Send what waits. One that does not go out stays for the next connection.
pub fn send_server_ring_acts(sender: SessionSender) {
    if lock(&SERVER_RING_ACTS).is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let acts = std::mem::take(&mut *lock(&SERVER_RING_ACTS));
        for act in acts {
            if !sender.send_message(&act).await {
                lock(&SERVER_RING_ACTS).push(act);
            }
        }
    });
}

/// The relay started, on this store.
pub fn attach_store(store: &Arc<DeviceStore>) {
    let _ = STORE.set(store.clone());
    listening_changed();
}

/// A call has the microphone for as long as it lasts.
pub fn follow_calls(relay: &RelayCore) {
    relay.on_call(|on| {
        CALL_ON.store(on, Ordering::SeqCst);
        listening_changed();
    });
}

/// Take from a message of the server whether the owner's voice is recorded.
pub fn server_text(message: &str) {
    use heem_protocol::Message as _;
    if !message.contains(EnrolmentState::TYPE) {
        // The welcome may say that this is a household device now.
        if message.contains("session.welcome") || message.contains("signin.granted") {
            listening_changed();
        }
        return;
    }
    let state = Envelope::from_json(message)
        .ok()
        .and_then(|envelope| envelope.decode::<EnrolmentState>()?.ok());
    if let (Some(state), Some(store)) = (state, STORE.get()) {
        let recorded = state.recorded_since.is_some();
        if let Err(error) = store.keep_own_voice_recorded(recorded, now()) {
            eprintln!("heem: could not keep whether the voice is recorded: {error}");
        }
        listening_changed();
    }
}

/// Where the timers runner leaves what it has to tell.
pub fn alarm_acts() -> Arc<Mutex<Vec<AlarmAct>>> {
    ACTS.clone()
}

/// Tells Kotlin of the alarms.
pub struct ToKotlin;

impl AlarmsTold for ToKotlin {
    fn alarms(&self, alarms: PhoneAlarms) {
        if let Some(listener) = listener() {
            listener.alarms_changed(alarms);
        }
    }

    fn acts_settled(&self, acts: Vec<AlarmAct>) {
        if let Some(listener) = listener() {
            listener.alarm_acts_settled(acts);
        }
    }
}

fn listener() -> Option<Arc<dyn PhoneListener>> {
    lock(&LISTENER).clone()
}

fn listening_changed() {
    if let Some(listener) = listener() {
        listener.listening_changed();
    }
}

fn store() -> Result<&'static Arc<DeviceStore>, String> {
    STORE
        .get()
        .ok_or_else(|| "The app is still starting.".into())
}

/// The switches of the page Listening.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneListeningStatus {
    #[serde(flatten)]
    setting: PhoneListeningSetting,
}

#[tauri::command]
pub fn phone_listening_read() -> Result<PhoneListeningStatus, String> {
    let setting = store()?
        .phone_listening()
        .map_err(|error| error.to_string())?;
    Ok(PhoneListeningStatus { setting })
}

/// Keep the switches. Refused, with a text, when closed or locked is switched
/// on without a recorded voice.
#[tauri::command]
pub fn phone_listening_choose(setting: PhoneListeningSetting) -> Result<(), String> {
    phone_listening::choose(store()?, &setting).map_err(|error| error.to_string())?;
    listening_changed();
    Ok(())
}

#[tauri::command]
pub fn phone_alarm_rings_through_do_not_disturb() -> Result<bool, String> {
    store()?
        .rings_through_do_not_disturb()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn phone_alarm_ring_through_do_not_disturb(rings: bool) -> Result<(), String> {
    store()?
        .keep_rings_through_do_not_disturb(rings, now())
        .map_err(|error| error.to_string())
}
