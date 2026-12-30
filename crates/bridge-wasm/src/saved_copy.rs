//! The core of the web app: it keeps the saved copy in this browser, with the
//! device store of the installed app and the same logic around it.

use std::sync::Arc;

use heem_bridge::enrolment_take::TakeKind;
use heem_bridge::relay::{ConnectCheck, GrantGate, OwnRemoval, RelayCore, SessionEvent};
use heem_core::sync::SyncClient;
use heem_device_copy::{DeviceCopy, tell_page_of_changes};
use heem_device_store::{DeviceStore, StoreError, eprintln, now};
use heem_protocol::device_copy::{DeviceCopySaveFailed, DeviceCopySaveFailure};
use heem_protocol::session::Capabilities;
use serde_json::json;
use wasm_bindgen::prelude::*;

use crate::browser::{WasmBridge, connection_address};
use crate::browser_host::BrowserHost;
use crate::microphone_way::ListensFor;
use crate::network::BrowserNetwork;
use crate::voice::BrowserVoice;

/// A JavaScript `Error` with the kind of failure in its field `reason`, as in
/// `device_copy.save_failed`.
fn failed(StoreError { reason, message }: StoreError) -> JsValue {
    let error = js_sys::Error::new(&message);
    if let Ok(serde_json::Value::String(reason)) = serde_json::to_value(reason) {
        // Setting a field of a new object cannot fail.
        let _ = js_sys::Reflect::set(&error, &"reason".into(), &reason.into());
    }
    error.into()
}

/// The way to the page for what is no message of the bridge: the page hears it
/// also once the bridge hands over nothing more.
#[derive(Clone)]
pub(crate) struct Notices(js_sys::Function);

impl Notices {
    pub(crate) fn tell(&self, notice: serde_json::Value) {
        if let Ok(notice) = js_sys::JSON::parse(&notice.to_string()) {
            // A listener that throws must not break the core.
            let _ = self.0.call1(&JsValue::NULL, &notice);
        }
    }

    fn own_removal(&self, answer: OwnRemoval) {
        let answer = match answer {
            OwnRemoval::Unanswered => "unanswered",
            OwnRemoval::Removed => "removed",
            OwnRemoval::Refused => "refused",
            OwnRemoval::ConfirmationNeeded => "confirmation_needed",
        };
        self.tell(json!({ "ownRemoval": answer }));
    }
}

/// The gate for a sign-in grant. For whom the copy is not of, it says no: the
/// relay ends, nothing of the grant reaches the page, and the copy is cleared
/// but for the new sign-in. The page then loads anew.
fn grant_gate(store: Arc<DeviceStore>, notices: Notices) -> impl GrantGate {
    move |sign_in, granted| {
        let may_stay = store.may_stay_for(granted.person.as_ref());
        if matches!(may_stay, Ok(true)) {
            return true;
        }
        store.close();
        let (store, notices) = (store.clone(), notices.clone());
        let (sign_in, granted) = (sign_in.clone(), granted.clone());
        wasm_bindgen_futures::spawn_local(async move {
            let person = granted.person.as_ref();
            let cleared = match may_stay {
                Ok(_) => {
                    store
                        .clear_for_next_start(&sign_in, &granted.device, person, now().0)
                        .await
                }
                // Clear nothing: it is not known whose copy it is.
                Err(error) => Err(error.into()),
            };
            match cleared {
                Ok(()) => notices.tell(json!({ "startAgain": true })),
                Err(error) => {
                    eprintln!("heem: could not hand this browser to another person: {error}");
                    notices.tell(json!({ "startAgainFailed": { "reason": error.reason } }));
                }
            }
        });
        false
    }
}

/// A tab may connect only while it has the saved copy: the server would end the
/// connection of the newer tab for it.
struct HasTheCopy(Arc<DeviceStore>);

#[async_trait::async_trait(?Send)]
impl ConnectCheck for HasTheCopy {
    async fn may_connect(&self) -> bool {
        !self.0.is_taken().await
    }
}

/// The relay on `store`, which answers the page from the device's copy. It is
/// wired as in the installed app (`relay_core_with_finder`).
// The browser has no threads, so `Send` and `Sync` do not matter.
#[allow(clippy::arc_with_non_send_sync)]
fn relay_with_copy(
    store: &Arc<DeviceStore>,
    capabilities: Capabilities,
    notices: Notices,
    voice: &Arc<BrowserVoice>,
) -> (Arc<RelayCore>, Arc<DeviceCopy>) {
    let host = Arc::new(BrowserHost::new((**store).clone()));
    let copy = Arc::new(DeviceCopy::new(store.clone(), host));
    let figures = crate::figures::start(store, &copy);
    let relay = RelayCore::new(Arc::new(BrowserNetwork), connection_address())
        .with_capabilities(capabilities)
        .with_sync(SyncClient::new(store.sync_stores()))
        .with_stores(store.clone(), store.clone())
        .with_device_copy(copy.clone())
        .with_server_message_observer({
            let copy = copy.clone();
            let voice = voice.clone();
            let figures = figures.clone();
            // The copy confirms a notification itself, once it is stored.
            move |text| {
                copy.on_server_text(text);
                voice.on_server_text(text);
                figures.on_server_text(text);
            }
        })
        .with_binary_observer({
            let voice = voice.clone();
            move |bytes| voice.on_server_binary(bytes)
        })
        .with_session_observer({
            let copy = copy.clone();
            let voice = voice.clone();
            move |event| {
                copy.on_session_event(&event);
                voice.on_session_event(&event);
                if matches!(event, SessionEvent::Ended(_)) {
                    figures.on_session_ended();
                }
            }
        })
        .with_grant_gate(grant_gate(store.clone(), notices.clone()))
        .with_removal_observer(move |answer| notices.own_removal(answer))
        .with_connect_check(Arc::new(HasTheCopy(store.clone())))
        .holding_unkept_grants()
        .retrying_start_address();
    (Arc::new(relay), copy)
}

#[wasm_bindgen]
impl WasmBridge {
    /// A bridge whose core keeps its state in the database `database_name` of
    /// this browser. It takes that database from an older tab. `on_message` is
    /// called with the JSON text of every message for the UI, and
    /// `capabilities_json` is what the device tells the server it can do.
    /// `on_notice` is called with an object that has one of these fields:
    ///
    /// - `startAgain: true`: another person signed in, and the copy holds only
    ///   that sign-in by now. This bridge is dead: the page loads anew.
    /// - `startAgainFailed: { reason }`: the same, but that is not stored.
    /// - `ownRemoval`: what the server answered to this device's own
    ///   `devices.revoke`: `unanswered`, `removed`, `refused` or
    ///   `confirmation_needed`.
    /// - `recorded`: the sound level of the recording that is on, or a take of
    ///   it that ended, with its `recordingNumber`. See `startTake`.
    ///
    /// When the database cannot be opened it rejects with an `Error` that has
    /// the field `reason`, a `DeviceCopySaveFailure`.
    #[wasm_bindgen(js_name = openSavedCopy)]
    pub async fn open_saved_copy(
        on_message: js_sys::Function,
        on_notice: js_sys::Function,
        database_name: String,
        capabilities_json: String,
    ) -> Result<WasmBridge, JsValue> {
        crate::log_lines::start();
        let capabilities: Capabilities =
            serde_json::from_str(&capabilities_json).map_err(|error| {
                failed(StoreError {
                    reason: DeviceCopySaveFailure::Other,
                    message: format!("the capabilities cannot be read: {error}"),
                })
            })?;
        let store = DeviceStore::open_in_browser(&database_name)
            .await
            .map_err(failed)?;
        // The browser has no threads, so `Send` and `Sync` do not matter.
        #[allow(clippy::arc_with_non_send_sync)]
        let store = Arc::new(store);
        let notices = Notices(on_notice);
        #[allow(clippy::arc_with_non_send_sync)]
        let voice = Arc::new(BrowserVoice::new(notices.clone()));
        let (relay, copy) = relay_with_copy(&store, capabilities, notices, &voice);
        let mut bridge = WasmBridge::with_core(relay.clone(), on_message);
        let ui = bridge.ui();
        voice.connect(&relay, ui.clone());
        bridge.voice = Some(voice);
        store.observe_save_failures({
            let relay = relay.clone();
            let ui = ui.clone();
            let copy = copy.clone();
            move |reason| {
                relay.tell_ui(&ui, &DeviceCopySaveFailed { reason });
                copy.tell_to_read_again();
            }
        });
        tell_page_of_changes(&relay, &ui, &copy);
        copy.home_wanted_notice().set({
            let relay = relay.clone();
            move |()| {
                relay.retry_now();
            }
        });
        // Events that an earlier run saved and did not take in.
        copy.fold_saved_timers().await;
        wasm_bindgen_futures::spawn_local({
            let copy = copy.clone();
            async move { copy.keep_ringing_timers().await }
        });
        wasm_bindgen_futures::spawn_local(async move {
            copy.keep_up_to_date_time_each_minute().await;
        });
        wasm_bindgen_futures::spawn_local(async move { relay.run(ui).await });
        Ok(bridge)
    }

    /// The page has a speaker, or none any more. `speaker` is called with a
    /// `Uint8Array`, one frame of speech to play, or with a number: drop what is
    /// left, and count what is heard from zero in this round.
    #[wasm_bindgen(js_name = setSpeaker)]
    pub fn set_speaker(&self, speaker: Option<js_sys::Function>) {
        if let Some(voice) = &self.voice {
            voice.set_speaker(speaker);
        }
    }

    /// The speaker has played `samples` samples in the round `round`.
    #[wasm_bindgen(js_name = speechHeard)]
    pub fn speech_heard(&self, round: u32, samples: f64) {
        if let Some(voice) = &self.voice {
            voice.on_heard(round, samples as u64);
        }
    }

    /// The page starts to listen, for a call or for the wake word, or stops.
    /// Frames of the microphone go out only in between, and only on the
    /// connection it started on. For a call they need that call too.
    #[wasm_bindgen(js_name = setListening)]
    pub fn set_listening(&self, is_listening: bool, is_for_wake_word: bool) {
        if let Some(voice) = &self.voice {
            let listens_for = if is_for_wake_word {
                ListensFor::WakeWord
            } else {
                ListensFor::Call
            };
            voice.set_listening(is_listening.then_some(listens_for));
        }
    }

    /// Record one take of the person's voice: a sentence, or a wake word. From
    /// now until `endRecording` each frame of the microphone goes to the
    /// recording and none to the server. `on_notice` hears `recorded`, with
    /// this `recording_number`.
    #[wasm_bindgen(js_name = startTake)]
    pub fn start_take(&self, recording_number: u32, is_wake_word: bool) {
        if let Some(voice) = &self.voice {
            let kind = if is_wake_word {
                TakeKind::WakeWord
            } else {
                TakeKind::Sentence
            };
            voice.start_take(recording_number, kind);
        }
    }

    /// The recording is over. A take that runs is dropped.
    #[wasm_bindgen(js_name = endRecording)]
    pub fn end_recording(&self) {
        if let Some(voice) = &self.voice {
            voice.end_recording();
        }
    }

    /// 20 ms of the microphone, for the server or for the recording.
    #[wasm_bindgen(js_name = microphoneFrame)]
    pub fn microphone_frame(&self, bytes: Vec<u8>) {
        if let Some(voice) = &self.voice {
            voice.on_microphone_frame(bytes);
        }
    }

    /// The microphone is not heard for a while. Called before a `call.mute`.
    #[wasm_bindgen(js_name = microphoneQuiet)]
    pub fn microphone_quiet(&self) {
        if let Some(voice) = &self.voice {
            voice.on_microphone_quiet();
        }
    }

    /// Clear the database `database_name` of this browser without opening it:
    /// also when it is damaged or the storage is full. It is taken from any
    /// other tab. It resolves once the browser stored that, and rejects as
    /// [`open_saved_copy`](Self::open_saved_copy) does.
    #[wasm_bindgen(js_name = clearSavedCopy)]
    pub async fn clear_saved_copy(database_name: String) -> Result<(), JsValue> {
        crate::log_lines::start();
        DeviceStore::clear_in_browser(&database_name)
            .await
            .map_err(failed)
    }
}
