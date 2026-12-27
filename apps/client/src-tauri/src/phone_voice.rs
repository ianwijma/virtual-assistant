//! Between Kotlin, the page and the phone's own settings: when the phone
//! listens ([`crate::phone_listening`]) and what rings
//! ([`crate::phone_alarms`]). It belongs to the process, like the relay.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use heem_bridge::relay::{RelayCore, SessionSender};
use heem_core::ports::storage::OutboxStore;
use heem_core::timers::device::DeviceTimerStore;
use heem_core::timers::{SNOOZE_MS, TimerKind};
use heem_protocol::Envelope;
use heem_protocol::enrolment::EnrolmentState;
use heem_protocol::ids::Timestamp;
use heem_protocol::notifications::{NotificationActed, NotificationAction, NotificationId};
use serde::Serialize;

use crate::lock;
use crate::phone_alarms::{AlarmAct, AlarmsTold, FromKotlin, PhoneAlarms, SoundingRing};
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

/// What Kotlin said of the rings, for the next step of the timers runner.
static FROM_KOTLIN: LazyLock<Arc<FromKotlin>> = LazyLock::new(Arc::default);

/// What the person did with rings the server sent. Kotlin keeps them over a
/// restart; each goes out on every connection until the server settled or
/// snoozed the ring.
static SERVER_RING_ACTS: Mutex<Vec<ServerRingAct>> = Mutex::new(Vec::new());

/// Whether Android lets the app show a ring over the lock screen, as Kotlin
/// last said.
static CAN_SHOW_RINGS: AtomicBool = AtomicBool::new(true);

/// What the person did with a ring that the server sent as a notification.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ServerRingAct {
    pub notification_id: String,
    /// Snoozed; stopped otherwise.
    pub snoozed: bool,
    /// When, in milliseconds since 1970. A snooze counts from here.
    pub acted_at: i64,
}

/// What Kotlin hears of. Called on threads of the relay and the timers: it must
/// return quickly.
#[uniffi::export(with_foreign)]
pub trait PhoneListener: Send + Sync {
    /// Whether the phone may listen may have changed: ask
    /// [`phone_listening_rule`] again.
    fn listening_changed(&self);

    /// What rings on this phone and what waits to, all of it.
    fn alarms_changed(&self, alarms: PhoneAlarms);

    /// Home signed this phone in: a welcome that names it, or a grant that was
    /// let through. Only this ends a [`PhoneAlarms`] without a sign-in; the
    /// alarms are told anew after it.
    fn signed_in(&self);

    /// These need not be handed to [`phone_alarms_acted`] again.
    fn alarm_acts_settled(&self, acts: Vec<AlarmAct>);
}

/// When the phone may have its microphone open. Kotlin holds it against where
/// the phone is, for every frame it sends.
#[derive(uniffi::Record)]
pub struct PhoneListeningRule {
    /// With the app on the screen of an unlocked phone.
    pub app_open: bool,
    /// With the app not on the screen of an unlocked phone.
    pub app_closed: bool,
    /// On a locked phone, whatever the app does.
    pub locked: bool,
    /// It may have to open while the app is not on the screen: do not give up
    /// the right to it.
    pub in_background: bool,
}

/// When the phone may listen, now. A call has the microphone everywhere.
/// Before the store is open the phone listens as a new one does. Must not
/// block.
#[uniffi::export]
pub fn phone_listening_rule() -> PhoneListeningRule {
    let call_on = CALL_ON.load(Ordering::SeqCst);
    let rule = match STORE.get().map(|store| ListeningRule::of(store)) {
        Some(Ok(rule)) => rule,
        None => ListeningRule {
            setting: PhoneListeningSetting::default(),
            voice_recorded: false,
            household: false,
        },
        Some(Err(error)) => {
            // Not known: a microphone that should be off stays off.
            eprintln!("heem: could not read when this phone listens: {error}");
            return PhoneListeningRule {
                app_open: call_on,
                app_closed: call_on,
                locked: call_on,
                in_background: call_on,
            };
        }
    };
    let hears =
        |app_open, locked| call_on || rule.hears_wake_word(PhoneSurroundings { app_open, locked });
    PhoneListeningRule {
        app_open: hears(true, false),
        app_closed: hears(false, false),
        locked: hears(false, true),
        in_background: call_on || rule.listens_in_background(),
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
    let mut waiting = lock(&FROM_KOTLIN.acts);
    for act in acts {
        if !waiting.contains(&act) {
            waiting.push(act);
        }
    }
}

/// Everything that is really heard now, of this phone's own rings. Only then a
/// ring counts as rung, and is the server told. Must not block.
#[uniffi::export]
pub fn phone_alarms_sounding(rings: Vec<SoundingRing>) {
    *lock(&FROM_KOTLIN.sounding) = rings;
}

/// All that the person did with rings the server sent, and that it has not
/// settled or snoozed yet. They go out now, and again with each connection.
#[uniffi::export]
pub fn phone_server_rings_acted(acts: Vec<ServerRingAct>) {
    let news = {
        let mut held = lock(&SERVER_RING_ACTS);
        let news = acts.iter().any(|act| !held.contains(act));
        *held = acts;
        news
    };
    if news && let Some(sender) = crate::phone_relay::session_sender() {
        send_server_ring_acts(sender);
    }
}

/// Whether something of this phone still has to reach the server: a stop, a
/// snooze or a ring, or any other change. Reads the store: not on the main
/// thread.
#[uniffi::export]
pub fn phone_has_unsent() -> bool {
    // The server may never answer an act on a ring that is long gone.
    let day_ago = now().0 - 86_400_000;
    let acts = lock(&SERVER_RING_ACTS)
        .iter()
        .any(|act| act.acted_at > day_ago);
    let changes = STORE.get().is_some_and(|store| {
        futures::executor::block_on(OutboxStore::waiting(&**store))
            .is_ok_and(|waiting| !waiting.is_empty())
    });
    acts || changes || !lock(&FROM_KOTLIN.acts).is_empty()
}

/// Whether Android lets the app show a ring: its notifications are allowed,
/// and the screen over the lock screen too.
#[uniffi::export]
pub fn phone_can_show_rings(can: bool) {
    CAN_SHOW_RINGS.store(can, Ordering::Relaxed);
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

/// Send what the person did with the server's rings. Doing the same again
/// changes nothing on the server. A snooze that has run out rang again here, so
/// it is not sent any more.
pub fn send_server_ring_acts(sender: SessionSender) {
    let now = now().0;
    let acts: Vec<NotificationActed> = lock(&SERVER_RING_ACTS)
        .iter()
        .filter_map(|act| {
            let until = act.acted_at + SNOOZE_MS;
            let action = match act.snoozed {
                false => NotificationAction::Acknowledge,
                true if until <= now => return None,
                true => NotificationAction::Snooze {
                    until: Some(Timestamp(until)),
                },
            };
            Some(NotificationActed {
                notification_id: NotificationId(act.notification_id.clone()),
                action,
                acted_at: Some(Timestamp(act.acted_at)),
            })
        })
        .collect();
    if acts.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        for act in acts {
            if !sender.send_message(&act).await {
                return;
            }
        }
    });
}

/// The relay started, on this store.
pub fn attach_store(store: &Arc<DeviceStore>) {
    let _ = STORE.set(store.clone());
    listening_changed();
}

/// Keep whether the server refused this phone's sign-in, so nothing of it rings
/// after a restart without a connection either.
pub fn keep_sign_in_refused(refused: bool) {
    if let Some(store) = STORE.get()
        && let Err(error) = store.keep_sign_in_refused(refused, now())
    {
        eprintln!("heem: could not keep whether the sign-in was refused: {error}");
    }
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

/// Where the timers runner finds what Kotlin said.
pub fn from_kotlin() -> Arc<FromKotlin> {
    FROM_KOTLIN.clone()
}

/// Held while Kotlin is told of the alarms, so that none come after their end.
static TELLING: Mutex<()> = Mutex::new(());

/// The sign-in ends here: nothing of it rings any more. When this returns,
/// Kotlin has that on the disk, also for before the first unlock, so call it
/// before anything is kept that must not be there while an alarm still rings.
pub fn end_rings() {
    let _order = lock(&TELLING);
    crate::phone_relay::refuse_rings();
    if let Some(listener) = listener() {
        listener.alarms_changed(PhoneAlarms::default());
    }
}

/// Home signed this phone in: its alarms may ring.
pub fn begin_rings() {
    let _order = lock(&TELLING);
    if let Some(listener) = listener() {
        listener.signed_in();
    }
    crate::phone_relay::allow_rings();
}

/// Tells Kotlin of the alarms.
pub struct ToKotlin;

impl AlarmsTold for ToKotlin {
    fn alarms(&self, alarms: PhoneAlarms) {
        let _order = lock(&TELLING);
        // Worked out before the sign-in ended: the next step tells anew.
        if alarms.signed_in && crate::phone_relay::rings_refused() {
            return;
        }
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

/// Whether Android lets the app show a ringing alarm, with Stop and Snooze.
#[tauri::command]
pub fn phone_alarm_can_show() -> bool {
    CAN_SHOW_RINGS.load(Ordering::Relaxed)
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
