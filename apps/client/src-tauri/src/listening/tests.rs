//! The listening setting against the real server, with the desktop started
//! through the app's own wiring and the voice on a fake room. The lock check
//! and the global shortcut need a real desktop session, so the tests tell the
//! control what they would tell it.
//!
//! The scripted tests run in CI. The `real_models_` tests run the same set-up
//! with the real speech models and are ignored there (run by hand, see
//! `crates/voice/README.md`).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use std::collections::BTreeMap;

use super::call::follow_calls;
use super::recorder_check::OtherRecorder;
use super::{ListeningControl, MicrophoneToggles, SystemKeyReport, store};
use crate::command_keys::EarlyRequests;
use crate::storage::DeviceStore;
use crate::voice::tests::{
    ANSWER_SAMPLES, Desk, HELD_WORDS, ONE_SECOND, REQUEST_AMPLITUDE, RealModels, Room, wait_for,
};
use crate::voice::{EchoCancelling, desktop_voice};
use heem_protocol::push_to_talk::PushToTalkChange;
use heem_protocol::voice::{Closed, DeviceState, VoiceState};

const KEY: &str = "Control+Shift+Space";
#[cfg(target_os = "linux")]
const OTHER_KEY: &str = "Control+Alt+KeyH";

/// A desk through the app with its listening control, both off.
async fn desk_with_control() -> (Desk, ListeningControl) {
    let (desk, store) = Desk::start_through_app_unswitched(Desk::standard_script(None)).await;
    let control = ListeningControl::start(store, desk.switch.clone()).unwrap();
    (desk, control)
}

/// The whole scripted answer has played out on the speaker.
async fn answer_plays_out(desk: &Desk) {
    assert!(
        wait_for(Duration::from_secs(15), || desk.answer_over()
            && desk.speaker_caught_up())
        .await,
        "the answer plays out: {:?}, {} samples played",
        desk.states(),
        desk.room.played_total(),
    );
    assert_eq!(desk.room.played_total(), ANSWER_SAMPLES, "the whole answer");
}

#[tokio::test(flavor = "multi_thread")]
async fn always_listening_on_and_unlocked_gets_the_reply_on_the_speaker() {
    let (desk, control) = desk_with_control().await;
    control.set_always_listening(true).unwrap();
    control.on_lock_changed(false);
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);

    answer_plays_out(&desk).await;
    desk.server.shutdown().await;
}

/// A desk through the app whose recogniser hears the request without the wake
/// phrase, with its listening control, both off.
async fn desk_with_control_hearing_held_words() -> (Desk, ListeningControl) {
    let script = Desk::standard_script_saying(None, HELD_WORDS);
    let (desk, store) = Desk::start_through_app_unswitched(script).await;
    let control = ListeningControl::start(store, desk.switch.clone()).unwrap();
    (desk, control)
}

/// What the person said has all been taken up by the microphone.
async fn person_has_finished(desk: &Desk) {
    assert!(
        wait_for(Duration::from_secs(10), || desk.room.person_pending() == 0).await,
        "the person finished speaking"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn push_to_talk_held_gets_the_reply_on_the_speaker() {
    let (desk, control) = desk_with_control_hearing_held_words().await;
    control.on_lock_changed(false);
    control.push_to_talk(control.generation(), KEY, true);
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);

    // The key is let go as soon as the words are said, with no silence after:
    // the release ends the request.
    person_has_finished(&desk).await;
    control.push_to_talk(control.generation(), KEY, false);
    answer_plays_out(&desk).await;
    assert_eq!(desk.heard(), [HELD_WORDS], "said without the wake phrase");
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lock_while_held_drops_the_request() {
    let (desk, control) = desk_with_control_hearing_held_words().await;
    control.on_lock_changed(false);
    control.push_to_talk(control.generation(), KEY, true);
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    person_has_finished(&desk).await;

    control.on_lock_changed(true);
    assert!(
        wait_for(Duration::from_secs(5), || desk
            .link
            .push_to_talk_changes()
            .len()
            == 2)
        .await,
        "pressed and cancelled were sent"
    );
    assert_eq!(
        desk.link.push_to_talk_changes(),
        [PushToTalkChange::Pressed, PushToTalkChange::Cancelled]
    );
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        desk.states_while_answering().is_empty(),
        "no answer to a dropped request: {:?}",
        desk.states()
    );
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hold_with_always_listening_on_gets_a_reply_and_the_microphone_stays_open() {
    let (desk, control) = desk_with_control_hearing_held_words().await;
    control.set_always_listening(true).unwrap();
    control.on_lock_changed(false);
    assert!(
        wait_for(Duration::from_secs(5), || desk.room.state().opens == 1).await,
        "the microphone is open"
    );

    control.push_to_talk(control.generation(), KEY, true);
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    person_has_finished(&desk).await;
    control.push_to_talk(control.generation(), KEY, false);
    answer_plays_out(&desk).await;

    assert!(
        control.state().microphone_on,
        "still open after the release"
    );
    assert_eq!(desk.room.state().opens, 1, "never closed and opened again");
    desk.server.shutdown().await;
}

/// The page starts a call with the desk's assistant.
async fn start_call(desk: &mut Desk) {
    let assistant = desk.assistant.clone();
    desk.ui()
        .send("call.start", serde_json::json!({ "assistant": assistant }))
        .await;
}

/// The server has said `times` times that the device listens now.
async fn listens(desk: &Desk, times: usize) {
    let count = || {
        let states = desk.states();
        states
            .iter()
            .filter(|state| **state == DeviceState::Listening)
            .count()
    };
    assert!(
        wait_for(Duration::from_secs(5), || count() == times).await,
        "listening {times} times: {:?}",
        desk.states()
    );
}

/// The microphone device itself is open (true) or let go (false) soon.
async fn microphone_is(room: &Room, open: bool) -> bool {
    wait_for(Duration::from_secs(5), || {
        (room.state().mics_open > 0) == open
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_is_heard_without_a_key_and_end_closes_the_microphone() {
    let (mut desk, control) = desk_with_control_hearing_held_words().await;
    follow_calls(&desk.link.relay, control.clone());
    control.on_lock_changed(false);
    assert_eq!(desk.room.state().opens, 0, "closed before the call");

    start_call(&mut desk).await;
    assert!(microphone_is(&desk.room, true).await, "the call opens it");
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    answer_plays_out(&desk).await;
    assert_eq!(desk.heard(), [HELD_WORDS], "said without the wake phrase");
    assert!(desk.room.state().mics_open > 0, "open for the whole call");

    desk.ui().send("call.end", serde_json::json!({})).await;
    assert!(microphone_is(&desk.room, false).await, "End closes it");
    assert!(
        desk.link.push_to_talk_changes().is_empty(),
        "a call is no hold"
    );
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_started_while_the_toggle_is_on_goes_on_after_the_toggle_is_off() {
    let (mut desk, control) = desk_with_control_hearing_held_words().await;
    follow_calls(&desk.link.relay, control.clone());
    control.on_lock_changed(false);
    control.toggle_microphone();
    listens(&desk, 1).await;

    // On one connection the release comes after the start.
    start_call(&mut desk).await;
    control.toggle_microphone();
    assert!(
        wait_for(Duration::from_secs(5), || {
            desk.link.push_to_talk_changes().len() == 2
        })
        .await,
        "the toggle is off on the server too"
    );
    // The call still hears a request without the wake phrase.
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    answer_plays_out(&desk).await;
    assert_eq!(desk.heard(), [HELD_WORDS]);
    assert!(control.state().microphone_on, "the call is on");

    desk.ui().send("call.end", serde_json::json!({})).await;
    assert!(microphone_is(&desk.room, false).await, "End closes it");
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_started_during_an_answer_lets_it_finish_and_then_listens() {
    let (mut desk, control) = desk_with_control_hearing_held_words().await;
    follow_calls(&desk.link.relay, control.clone());
    control.on_lock_changed(false);
    control.toggle_microphone();
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    person_has_finished(&desk).await;
    control.toggle_microphone();
    assert!(
        wait_for(Duration::from_secs(10), || desk.room.played_total() > 0).await,
        "the answer plays"
    );

    start_call(&mut desk).await;
    answer_plays_out(&desk).await;
    // The next request needs no wake phrase.
    desk.room.person_says(78, 25, REQUEST_AMPLITUDE);
    assert!(
        wait_for(Duration::from_secs(10), || {
            desk.room.played_total() > ANSWER_SAMPLES
        })
        .await,
        "the call is answered: {:?}, heard {:?}",
        desk.states(),
        desk.heard()
    );
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_toggle_still_on_after_a_call_is_heard_without_the_wake_phrase() {
    let (mut desk, control) = desk_with_control_hearing_held_words().await;
    follow_calls(&desk.link.relay, control.clone());
    control.on_lock_changed(false);
    start_call(&mut desk).await;
    listens(&desk, 1).await;
    control.toggle_microphone();
    assert!(
        wait_for(Duration::from_secs(5), || {
            desk.link.push_to_talk_changes().len() == 1
        })
        .await,
        "the server was told of the toggle"
    );

    desk.ui().send("call.end", serde_json::json!({})).await;
    desk.ui().expect::<Closed>().await;
    listens(&desk, 2).await;
    assert!(control.state().microphone_on, "the toggle keeps it open");
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    person_has_finished(&desk).await;
    control.toggle_microphone();
    answer_plays_out(&desk).await;
    assert_eq!(desk.heard(), [HELD_WORDS]);
    assert!(microphone_is(&desk.room, false).await);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_connection_or_a_page_that_is_gone_closes_the_microphone_of_a_call() {
    let (mut desk, control) = desk_with_control().await;
    follow_calls(&desk.link.relay, control.clone());
    control.on_lock_changed(false);
    let room = desk.room.clone();

    start_call(&mut desk).await;
    assert!(microphone_is(&room, true).await);
    desk.link.relay.end_call().await;
    assert!(microphone_is(&room, false).await, "the page is gone");

    start_call(&mut desk).await;
    assert!(microphone_is(&room, true).await);
    desk.server.shutdown().await;
    assert!(microphone_is(&room, false).await, "the connection is lost");
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_call_the_microphone_is_what_the_other_ways_ask_for() {
    let (desk, control) = desk_with_control().await;
    let open = || control.state().microphone_on;
    control.on_lock_changed(false);

    // Each other way that is on keeps it open after the call.
    control.set_call(true);
    control.set_always_listening(true).unwrap();
    control.set_call(false);
    assert!(open(), "always listening");
    control.set_always_listening(false).unwrap();
    assert!(!open());

    control.set_call(true);
    control.toggle_microphone();
    control.set_call(false);
    assert!(open(), "the toggle");
    control.toggle_microphone();
    assert!(!open());

    control.push_to_talk(control.generation(), KEY, true);
    control.set_call(true);
    control.push_to_talk(control.generation(), KEY, false);
    assert!(open(), "letting go does not close it during the call");
    control.set_call(false);
    assert!(!open());

    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lock_ends_the_call_and_an_unknown_lock_state_does_not() {
    let (mut desk, control) = desk_with_control().await;
    follow_calls(&desk.link.relay, control.clone());
    let room = desk.room.clone();

    // Before the first reading, and while it cannot be read: no microphone,
    // but the call stays.
    let call_start = {
        let assistant = desk.assistant.clone();
        let body = serde_json::json!({ "assistant": assistant });
        desk.ui().send("call.start", body).await
    };
    listens(&desk, 1).await;
    control.on_lock_unreadable();
    assert!(control.state().call_on && !control.state().microphone_on);
    control.on_lock_changed(false);
    assert!(microphone_is(&room, true).await, "the call is still on");

    // The lock ends it, on the server and for the page.
    control.on_lock_changed(true);
    assert!(!control.state().call_on);
    assert!(microphone_is(&room, false).await);
    let (_, closed) = desk.ui().expect::<Closed>().await;
    assert_eq!(closed.re.map(|re| re.0), Some(call_start), "of this call");

    // One that starts just as the computer locks is ended too.
    start_call(&mut desk).await;
    desk.ui().expect::<Closed>().await;
    control.on_lock_changed(false);
    assert!(!control.state().microphone_on, "no call after unlock");

    // A new call after unlock is heard again.
    start_call(&mut desk).await;
    assert!(microphone_is(&room, true).await);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn with_both_off_or_locked_no_audio_leaves_the_device() {
    let (desk, control) = desk_with_control().await;
    let nothing_left_the_device = || {
        desk.room.state().opens == 0
            && desk.link.binaries.load(Ordering::SeqCst) == 0
            && desk.heard().is_empty()
    };

    // Unlocked, but neither way to listen is on.
    control.on_lock_changed(false);
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(nothing_left_the_device(), "both off");

    // Always listening, but the computer is locked.
    control.on_lock_changed(true);
    control.set_always_listening(true).unwrap();
    control.push_to_talk(control.generation(), KEY, true);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(nothing_left_the_device(), "locked");

    control.on_lock_changed(false);
    assert!(
        wait_for(Duration::from_secs(5), || desk.room.state().opens == 1).await,
        "unlocking opens the microphone"
    );
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn always_listening_waits_while_another_application_records() {
    let (desk, control) = desk_with_control().await;
    let open = || control.state().microphone_on;
    let firefox = || OtherRecorder::Application("Firefox".to_owned());
    control.wait_for_recorders();
    control.set_always_listening(true).unwrap();
    control.on_lock_changed(false);
    assert!(!open(), "not before it is known that nobody records");
    control.on_other_recorder(OtherRecorder::Nobody);
    assert!(open());

    control.on_other_recorder(firefox());
    assert!(!open());
    assert_eq!(control.status().paused_by.as_deref(), Some("Firefox"));
    // What the person asks for themselves works on.
    control.push_to_talk(control.generation(), KEY, true);
    assert!(open(), "the held key");
    control.push_to_talk(control.generation(), KEY, false);
    assert!(!open());
    control.set_call(true);
    assert!(open(), "a call with Heem");
    control.set_call(false);
    assert!(!open());

    // The application stops, but only an unlocked computer listens again.
    control.on_lock_changed(true);
    control.on_other_recorder(OtherRecorder::Nobody);
    assert!(!open());
    control.on_lock_changed(false);
    assert!(open());
    assert_eq!(control.status().paused_by, None);

    control.on_other_recorder(OtherRecorder::Unreadable);
    assert!(!open() && !control.status().recorders_known);

    // Turned off and on again: it is read afresh, and a late reading is dropped.
    control.set_always_listening(false).unwrap();
    assert!(!control.asks_for_recorders());
    control.on_other_recorder(OtherRecorder::Nobody);
    control.set_always_listening(true).unwrap();
    assert!(!open());
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_microphone_is_open_while_the_server_listens_on() {
    let (desk, control) = desk_with_control().await;
    let open = || control.state().microphone_on;
    let says = |state| {
        let message = VoiceState {
            state,
            muted: false,
            notification_arrived: false,
        };
        let text = heem_protocol::Envelope::new(heem_protocol::MessageId(1), &message)
            .unwrap()
            .to_json()
            .unwrap();
        super::conversation::on_server_text(&control, &text);
    };
    control.wait_for_recorders();
    control.on_lock_changed(false);

    // Only a key started it, and it is let go.
    control.push_to_talk(control.generation(), KEY, true);
    says(DeviceState::Listening);
    control.push_to_talk(control.generation(), KEY, false);
    says(DeviceState::Thinking);
    assert!(!open());
    // Who records is read before the answer is over.
    assert!(control.asks_for_recorders());
    control.on_other_recorder(OtherRecorder::Nobody);
    says(DeviceState::Speaking);
    assert!(!open());

    // From the first time it listens on, until it is quiet.
    for state in [
        DeviceState::FollowUp,
        DeviceState::Listening,
        DeviceState::Thinking,
        DeviceState::Speaking,
        DeviceState::FollowUp,
    ] {
        says(state);
        assert!(open(), "{state:?}");
    }
    says(DeviceState::Idle);
    assert!(!open() && !control.asks_for_recorders());

    // Another application records, the computer locks, or the connection ends.
    says(DeviceState::FollowUp);
    assert!(!open(), "not before it is known that nobody records");
    control.on_other_recorder(OtherRecorder::Nobody);
    assert!(open());
    control.on_other_recorder(OtherRecorder::Application("Zoom".to_owned()));
    assert!(!open());
    assert_eq!(control.status().paused_by.as_deref(), Some("Zoom"));
    control.on_other_recorder(OtherRecorder::Nobody);
    control.on_lock_changed(true);
    control.on_lock_changed(false);
    assert!(!open());
    says(DeviceState::FollowUp);
    assert!(open());
    super::conversation::session_ended(&control);
    assert!(!open());
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pause_right_after_the_request_still_gets_its_whole_answer() {
    let (desk, control) = desk_with_control().await;
    control.wait_for_recorders();
    control.set_always_listening(true).unwrap();
    control.on_other_recorder(OtherRecorder::Nobody);
    control.on_lock_changed(false);
    // No silence follows the words: the pause ends the request.
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    person_has_finished(&desk).await;
    control.on_other_recorder(OtherRecorder::Application(String::new()));

    answer_plays_out(&desk).await;
    assert!(microphone_is(&desk.room, false).await);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muted_microphone_stays_closed_whatever_asks_for_it() {
    let (desk, control) = desk_with_control().await;
    let open = || control.state().microphone_on;
    let told = Arc::new(AtomicUsize::new(0));
    control.set_talk_while_muted(Arc::new({
        let told = told.clone();
        move || {
            told.fetch_add(1, Ordering::SeqCst);
        }
    }));
    control.on_lock_changed(false);
    control.set_always_listening(true).unwrap();
    assert!(open());

    control.toggle_mute();
    assert!(!open(), "always listening");
    // Shown once the voice let go of the microphone.
    assert!(shows_muted(&control).await);
    assert_eq!(desk.room.state().mics_open, 0);
    control.push_to_talk(control.generation(), KEY, true);
    assert!(!open(), "a held key");
    assert_eq!(told.load(Ordering::SeqCst), 1, "the person is told");
    control.toggle_microphone();
    assert!(!open(), "the bound command");
    assert_eq!(told.load(Ordering::SeqCst), 2);
    control.set_call(true);
    assert!(!open(), "a call");
    control.on_lock_changed(true);
    control.on_lock_changed(false);
    assert!(!open(), "an unlock");

    // Unmuting gives back what is still asked for, and no old hold.
    control.set_always_listening(false).unwrap();
    control.toggle_mute();
    assert!(!open() && !control.status().muted);
    control.push_to_talk(control.generation(), KEY, false);
    control.set_always_listening(true).unwrap();
    assert!(open());
    desk.server.shutdown().await;
}

/// The status says soon that the microphone is muted.
async fn shows_muted(control: &ListeningControl) -> bool {
    wait_for(Duration::from_secs(5), || control.status().muted).await
}

#[test]
fn the_card_waits_until_the_mute_is_in_effect() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(DeviceStore::open(directory.path().join("device.sqlite")).unwrap());
    // The voice never runs: the test says when the mute is in effect.
    let room = Arc::new(Room::default());
    let (_inbox, switch, _voice) = desktop_voice(room.clone(), room, EchoCancelling::Off);
    let control = ListeningControl::start(store, switch.clone()).unwrap();
    let told = Arc::new(AtomicUsize::new(0));
    control.set_talk_while_muted(Arc::new({
        let told = told.clone();
        move || {
            told.fetch_add(1, Ordering::SeqCst);
        }
    }));
    let told = || told.load(Ordering::SeqCst);
    let press = || {
        control.push_to_talk(control.generation(), KEY, true);
        control.push_to_talk(control.generation(), KEY, false);
    };
    control.on_lock_changed(false);

    // Undone before it was in effect: no card, also not later.
    control.set_muted(true);
    press();
    control.set_muted(false);
    switch.say_mute_in_effect(1);
    assert_eq!(told(), 0);

    control.set_muted(true);
    press();
    assert!(told() == 0 && !control.status().muted, "sound may go out");
    switch.say_mute_in_effect(2);
    assert!(told() == 1 && control.status().muted);
    press();
    assert_eq!(told(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mute_asked_for_at_the_start_holds_before_the_microphone_opens() {
    let (desk, control) = desk_with_control().await;
    control.set_always_listening(true).unwrap();
    let requests = EarlyRequests::new(&["heem-client".to_owned(), "--toggle-mute".to_owned()]);
    requests.attach_control(control.clone());
    control.on_lock_changed(false);
    assert!(shows_muted(&control).await);
    assert_eq!(desk.room.state().opens, 0, "never opened");
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn muting_drops_a_held_request() {
    let (desk, control) = desk_with_control_hearing_held_words().await;
    control.on_lock_changed(false);
    control.push_to_talk(control.generation(), KEY, true);
    control.set_muted(true);
    control.set_muted(false);
    control.push_to_talk(control.generation(), KEY, false);
    assert!(
        wait_for(Duration::from_secs(5), || {
            desk.link.push_to_talk_changes().len() == 2
        })
        .await
    );
    assert_eq!(
        desk.link.push_to_talk_changes(),
        [PushToTalkChange::Pressed, PushToTalkChange::Cancelled]
    );
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_that_starts_while_muted_is_muted_on_the_server() {
    let (mut desk, control) = desk_with_control().await;
    follow_calls(&desk.link.relay, control.clone());
    control.on_lock_changed(false);
    control.set_muted(true);
    start_call(&mut desk).await;
    muted_on_the_server(&mut desk, true).await;
    assert!(!control.state().microphone_on);

    control.set_muted(false);
    muted_on_the_server(&mut desk, false).await;
    assert!(microphone_is(&desk.room, true).await, "the call is heard");
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muted_conversation_sends_no_sound() {
    let (desk, control) = desk_with_control().await;
    let sent = || desk.link.binaries.load(Ordering::SeqCst);
    control.on_lock_changed(false);
    // It listens on after an answer, and nothing else keeps the microphone open.
    control.on_server_state(DeviceState::FollowUp, false);
    assert!(wait_for(Duration::from_secs(5), || sent() > 0).await);

    control.set_conversation_muted(true);
    assert!(microphone_is(&desk.room, false).await);
    // The silence that ends what was said goes out first.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let before = sent();
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);
    // Neither the next states nor a held key open it.
    control.on_server_state(DeviceState::Speaking, true);
    control.on_server_state(DeviceState::FollowUp, true);
    control.push_to_talk(control.generation(), KEY, true);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(sent(), before, "no frame leaves while muted");
    control.push_to_talk(control.generation(), KEY, false);

    // Not before the server says so, which is what the page shows.
    control.set_conversation_muted(false);
    control.on_server_state(DeviceState::FollowUp, true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(sent(), before, "the page still says muted");
    control.on_server_state(DeviceState::FollowUp, false);
    assert!(
        wait_for(Duration::from_secs(5), || sent() > before).await,
        "heard again"
    );

    // The mute ends with its conversation: the wake word is heard again.
    control.set_always_listening(true).unwrap();
    control.set_conversation_muted(true);
    assert!(!control.state().microphone_on);
    control.on_server_state(DeviceState::Idle, true);
    assert!(!control.state().microphone_on, "still open, and muted");
    control.on_server_state(DeviceState::Idle, false);
    assert!(control.state().microphone_on);
    desk.server.shutdown().await;
}

#[test]
fn the_server_hears_of_the_conversations_mute_once_it_is_in_effect() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(DeviceStore::open(directory.path().join("device.sqlite")).unwrap());
    // The voice never runs: the test says when the mute is in effect.
    let room = Arc::new(Room::default());
    let (_inbox, switch, _voice) = desktop_voice(room.clone(), room, EchoCancelling::Off);
    let control = ListeningControl::start(store, switch.clone()).unwrap();
    let told = Arc::new(std::sync::Mutex::new(Vec::new()));
    control.set_mute_teller(Arc::new({
        let told = told.clone();
        move |muted| told.lock().unwrap().push(muted)
    }));
    let told = || told.lock().unwrap().clone();
    control.on_lock_changed(false);
    control.on_server_state(DeviceState::FollowUp, false);

    control.set_conversation_muted(true);
    assert!(told().is_empty(), "sound may still go out");
    switch.say_mute_in_effect(1);
    assert_eq!(told(), [true]);
    assert!(control.starts_calls_muted());

    // The conversation ends, and its mute with it: the next call starts unmuted.
    control.on_server_state(DeviceState::Idle, false);
    assert!(!control.starts_calls_muted());
    // The mute of the microphone itself holds for the next call too.
    control.set_muted(true);
    control.on_server_state(DeviceState::Idle, true);
    assert!(control.starts_calls_muted());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_late_unmute_never_undoes_a_newer_mute_of_the_call() {
    let (mut desk, control) = desk_with_control().await;
    follow_calls(&desk.link.relay, control.clone());
    control.on_lock_changed(false);
    let call_is =
        async |on: bool| wait_for(Duration::from_secs(5), || control.state().call_on == on).await;
    start_call(&mut desk).await;
    assert!(call_is(true).await);
    // The key mutes and unmutes the microphone, and the call's own button mutes
    // right after it, many times over: the last ask holds on the server.
    for _ in 0..20 {
        control.set_muted(true);
        control.set_muted(false);
        control.set_conversation_muted(true);
        tokio::task::yield_now().await;
    }
    muted_on_the_server(&mut desk, true).await;
    let mut last = true;
    while let Ok((state, _)) =
        tokio::time::timeout(Duration::from_millis(300), desk.ui().expect::<VoiceState>()).await
    {
        last = state.muted;
    }
    assert!(last, "the call stays muted");
    assert!(!control.status().muted, "the microphone itself is not");

    // The next call begins unmuted, and a second ask to mute changes nothing.
    desk.ui().send("call.end", serde_json::json!({})).await;
    assert!(call_is(false).await);
    start_call(&mut desk).await;
    assert!(call_is(true).await);
    assert!(!control.state().conversation_muted);
    control.set_muted(true);
    control.set_muted(true);
    assert!(shows_muted(&control).await, "Mute never turns around");
    desk.server.shutdown().await;
}

/// The server says soon that the conversation is muted, or is not.
async fn muted_on_the_server(desk: &mut Desk, muted: bool) {
    let told = async { while desk.ui().expect::<VoiceState>().await.0.muted != muted {} };
    tokio::time::timeout(Duration::from_secs(5), told)
        .await
        .expect("the server tells the mute");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_household_computer_is_not_muted() {
    let (desk, store) = Desk::start_through_app_unswitched(Desk::standard_script(None)).await;
    let control = ListeningControl::start_household(store, desk.switch.clone());
    control.on_lock_changed(false);
    control.toggle_mute();
    assert!(control.state().microphone_on && !control.status().muted);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_microphone_is_open_while_any_of_two_keys_is_held() {
    let (desk, control) = desk_with_control().await;
    control.on_lock_changed(false);
    let open = || control.state().microphone_on;

    let generation = control.generation();
    control.push_to_talk(generation, "Control+A", true);
    control.push_to_talk(generation, "Control+B", true);
    assert!(open());
    control.push_to_talk(generation, "Control+A", false);
    assert!(open(), "the other key is still held");
    control.push_to_talk(generation, "Control+B", false);
    assert!(!open());

    // An older registration is ignored, and a key held does not survive a
    // lock: it needs a fresh press after unlock.
    control.push_to_talk(generation, "Control+A", true);
    control.begin_registration();
    assert!(!open(), "a new registration drops the held keys");
    control.push_to_talk(generation, "Control+A", true);
    assert!(!open(), "an old registration is ignored");
    assert!(
        control.talk_keys().allow_command(Instant::now()),
        "and its key does not block the launcher"
    );
    let generation = control.generation();
    control.push_to_talk(generation, "Control+A", true);
    control.on_lock_changed(true);
    control.push_to_talk(generation, "Control+A", false);
    control.push_to_talk(generation, "Control+A", true);
    control.on_lock_changed(false);
    assert!(!open(), "nothing held is replayed at unlock");
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_toggle_does_nothing_while_locked_and_waits_for_the_first_reading() {
    let (desk, control) = desk_with_control().await;
    let open = || control.state().microphone_on;

    // Used before the lock was read: kept, and applied at an unlocked reading.
    control.toggle_microphone();
    assert!(!open());
    control.on_lock_changed(false);
    assert!(open());
    control.toggle_microphone();
    assert!(!open());

    // Used while locked: nothing, also not at unlock.
    control.on_lock_changed(true);
    control.toggle_microphone();
    control.on_lock_changed(false);
    assert!(!open());
    desk.server.shutdown().await;

    // Two uses before the first reading cancel each other.
    let (desk, control) = desk_with_control().await;
    control.toggle_microphone();
    control.toggle_microphone();
    control.on_lock_changed(false);
    assert!(!control.state().microphone_on, "two toggles are none");
    desk.server.shutdown().await;

    // A first reading that is locked or unreadable drops the kept toggle.
    let (desk, control) = desk_with_control().await;
    control.toggle_microphone();
    control.on_lock_unreadable();
    control.on_lock_changed(false);
    assert!(!control.state().microphone_on);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn toggles_before_the_controller_exists_are_counted_and_handed_over() {
    // The first start carried the flag and a second one came before the
    // controller: two are none.
    let (desk, control) = desk_with_control().await;
    let toggles = MicrophoneToggles::new(true);
    toggles.toggle();
    toggles.attach(control.clone());
    control.on_lock_changed(false);
    assert!(!control.state().microphone_on, "two early toggles are none");
    desk.server.shutdown().await;

    // The first start's flag alone opens the microphone once unlocked.
    let (desk, control) = desk_with_control().await;
    let toggles = MicrophoneToggles::new(true);
    toggles.attach(control.clone());
    control.on_lock_changed(false);
    assert!(control.state().microphone_on);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_system_key_stays_when_the_rebind_fails_or_reports_nothing() {
    let (desk, store) = Desk::start_through_app_unswitched(Desk::standard_script(None)).await;
    store::write_push_to_talk_keys(&store, &["F9".to_owned()], 100).unwrap();
    let reported = BTreeMap::from([("F9".to_owned(), "F10".to_owned())]);
    store::write_system_keys(&store, &reported, false).unwrap();
    let control = ListeningControl::start(store.clone(), desk.switch.clone()).unwrap();
    let kept = || {
        (
            control.setting().system_keys,
            store::read_listening_setting(&store).unwrap().system_keys,
        )
    };
    assert_eq!(kept().0, reported, "read at start");

    // The portal failed: nothing is erased, in memory or in the store.
    let generation = control.begin_registration();
    control.set_registration(generation, vec!["F9".to_owned()], SystemKeyReport::Nothing);
    assert_eq!(kept(), (reported.clone(), reported.clone()));
    assert_eq!(control.status().unregistered_keys, ["F9"]);

    // A bind that reports none does not erase what is known either.
    let generation = control.begin_registration();
    control.set_registration(
        generation,
        Vec::new(),
        SystemKeyReport::Reported(BTreeMap::new()),
    );
    assert_eq!(kept(), (reported.clone(), reported.clone()));

    // The app taking the keys itself clears it.
    let generation = control.begin_registration();
    control.set_registration(generation, Vec::new(), SystemKeyReport::AppTakesKeys);
    assert_eq!(kept(), (BTreeMap::new(), BTreeMap::new()));
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ending_a_conversation_lets_go_of_the_microphone() {
    let (desk, control) = desk_with_control().await;
    let open = || control.state().microphone_on;
    control.on_lock_changed(false);

    control.toggle_microphone();
    assert!(open() && control.status().talk_key_on);
    let told = control.end_conversation();
    assert!(!open() && !control.status().talk_key_on);
    // It goes out, or there was no connection: nobody waits for ever.
    let _ = tokio::time::timeout(Duration::from_secs(5), told)
        .await
        .expect("the end was handled");
    // The next use opens it again: the toggle is not half on.
    control.toggle_microphone();
    assert!(open());
    drop(control.end_conversation());

    // A call does not keep it open either.
    control.set_call(true);
    assert!(open());
    drop(control.end_conversation());
    assert!(!open());

    // Listening always goes on for the next wake word.
    control.set_always_listening(true).unwrap();
    control.toggle_microphone();
    drop(control.end_conversation());
    assert!(open() && !control.status().talk_key_on);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_toggle_opens_and_closes_and_locking_clears_it() {
    let (desk, control) = desk_with_control().await;
    let open = || control.state().microphone_on;
    control.on_lock_changed(false);

    control.toggle_microphone();
    assert!(open());
    control.toggle_microphone();
    assert!(!open());

    control.toggle_microphone();
    control.on_lock_changed(true);
    assert!(!open());
    control.on_lock_changed(false);
    assert!(!open(), "the toggle does not come back at unlock");

    // The server was told: the first use is pressed, the second released, and
    // a lock cancels.
    let expected = [
        PushToTalkChange::Pressed,
        PushToTalkChange::Released,
        PushToTalkChange::Pressed,
        PushToTalkChange::Cancelled,
    ];
    assert!(
        wait_for(Duration::from_secs(5), || desk
            .link
            .push_to_talk_changes()
            .len()
            == 4)
        .await,
        "the changes were sent: {:?}",
        desk.link.push_to_talk_changes()
    );
    assert_eq!(desk.link.push_to_talk_changes(), expected);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_of_keys_drops_the_hold_and_the_toggle_starts_a_new_one() {
    let (desk, control) = desk_with_control().await;
    control.on_lock_changed(false);
    control.push_to_talk(control.generation(), KEY, true);
    control.toggle_microphone();
    control
        .keep_push_to_talk_keys(&["Control+B".to_owned()])
        .unwrap();
    assert!(control.state().microphone_on, "the toggle is still on");
    control.toggle_microphone();

    let expected = [
        PushToTalkChange::Pressed,
        PushToTalkChange::Cancelled,
        PushToTalkChange::Pressed,
        PushToTalkChange::Released,
    ];
    let changes = || desk.link.push_to_talk_changes();
    wait_for(Duration::from_secs(5), || changes().len() >= 4).await;
    assert_eq!(changes(), expected);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_status_tells_whether_the_lock_state_is_known() {
    let (desk, control) = desk_with_control().await;
    let heard = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = heard.clone();
    control.set_notifier(std::sync::Arc::new(move |status| {
        sink.lock().unwrap().push(status);
    }));
    assert!(!control.status().lock_state_known);

    control.on_lock_changed(false);
    assert!(control.status().lock_state_known);
    control.on_lock_unreadable();
    assert!(!control.status().lock_state_known);
    assert!(
        !control.state().microphone_on,
        "unreadable counts as locked"
    );

    let known: Vec<bool> = heard
        .lock()
        .unwrap()
        .iter()
        .map(|status| status.lock_state_known)
        .collect();
    assert_eq!(known, [false, true, false], "every change was sent");
    desk.server.shutdown().await;
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn the_portal_shortcut_holds_the_microphone_open() {
    use super::portal::{PortalEvent, on_portal_event};
    let event = |held: bool, id: &str| PortalEvent {
        shortcut_id: id.to_owned(),
        held,
        activation_token: None,
    };
    let (desk, control) = desk_with_control().await;
    control.on_lock_changed(false);
    let keys = vec![KEY.to_owned(), OTHER_KEY.to_owned()];
    let generation = control.generation();
    let key_id = "push-to-talk:Control-Shift-Space";

    // Another shortcut does nothing.
    on_portal_event(&control, generation, &keys, event(true, "something-else"));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(desk.room.state().opens, 0);

    on_portal_event(&control, generation, &keys, event(true, key_id));
    assert!(
        wait_for(Duration::from_secs(5), || desk.room.state().opens == 1).await,
        "pressing the key opens the microphone"
    );
    assert!(control.state().held_keys.contains(KEY), "the key is held");
    on_portal_event(&control, generation, &keys, event(false, "something-else"));
    assert!(
        control.state().held_keys.contains(KEY),
        "another shortcut does not let go"
    );
    on_portal_event(&control, generation, &keys, event(false, key_id));
    assert!(control.state().held_keys.is_empty(), "letting go closes it");
    desk.server.shutdown().await;
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn the_end_of_a_session_is_applied_in_order() {
    use super::portal::{PortalEvent, SessionItem, follow_session, push_to_talk_id};
    let press = || {
        SessionItem::Event(PortalEvent {
            shortcut_id: push_to_talk_id("F9"),
            held: true,
            activation_token: None,
        })
    };
    let keys = vec!["F9".to_owned()];
    // Each case: the items, and the microphone is off after `follow_session`.
    let cases = [
        vec![press(), SessionItem::Closed, press()],
        vec![press(), SessionItem::OwnerLost],
        vec![press(), SessionItem::Failed],
    ];
    for items in cases {
        let (desk, control) = desk_with_control().await;
        control.on_lock_changed(false);
        let generation = control.begin_registration();
        follow_session(futures::stream::iter(items), &control, generation, &keys).await;
        assert!(control.state().held_keys.is_empty());
        assert!(!control.state().microphone_on, "no key counts any more");
        desk.server.shutdown().await;
    }
}

/// A desk with the real speech models, its listening control, and the
/// recording of a person's voice. One scripted answer.
async fn real_desk_with_control() -> (Desk, ListeningControl, Vec<i16>) {
    real_desk_with_control_on(None).await
}

/// Like [`real_desk_with_control`], on another wake phrase when one is given.
async fn real_desk_with_control_on(
    wake_phrase: Option<&str>,
) -> (Desk, ListeningControl, Vec<i16>) {
    let real = RealModels::load();
    let recording = real.recording.clone();
    let script = real.script(1);
    let script = match wake_phrase {
        Some(phrase) => script.with_wake_phrase(phrase),
        None => script,
    };
    let (desk, store) = Desk::start_through_app_unswitched(script).await;
    let control = ListeningControl::start(store, desk.switch.clone()).unwrap();
    (desk, control, recording)
}

/// What the recogniser heard, without the turns with no words (a breath, a
/// click of the echo).
fn heard_words(desk: &Desk) -> Vec<String> {
    let mut texts = desk.heard();
    texts.retain(|text| !text.trim().is_empty());
    texts
}

/// The reply to the recording plays on the speaker, as phase A of the voice
/// test: real sound, played out, and only the recording was heard.
async fn real_reply_plays_on_the_speaker(desk: &Desk) {
    assert!(
        wait_for(Duration::from_secs(30), || desk.room.played_total()
            > 2 * ONE_SECOND)
        .await,
        "the reply plays: {:?}, heard {:?}",
        desk.states(),
        heard_words(desk)
    );
    assert!(
        desk.room.state().loud_played > ONE_SECOND / 2,
        "the reply is sound, not silence"
    );
    assert!(
        wait_for(Duration::from_secs(60), || desk.answer_over()
            && desk.speaker_caught_up())
        .await,
        "the reply plays out: {:?}, heard {:?}",
        desk.states(),
        heard_words(desk)
    );
    tokio::time::sleep(Duration::from_secs(3)).await;
    let heard = heard_words(desk);
    assert_eq!(heard.len(), 1, "only the recording was heard: {heard:?}");
    assert!(
        heard[0].to_lowercase().contains("nightfall"),
        "the recording was recognised: {heard:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs models: see crates/voice/README.md"]
async fn real_models_always_listening_on_gets_the_reply_on_the_speaker() {
    let (desk, control, recording) = real_desk_with_control().await;
    control.set_always_listening(true).unwrap();
    control.on_lock_changed(false);
    desk.room.person_plays(&recording);

    real_reply_plays_on_the_speaker(&desk).await;
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs models: see crates/voice/README.md"]
async fn real_models_push_to_talk_held_gets_the_reply_on_the_speaker() {
    // The wake phrase is one the recording does not contain: only the held
    // key makes it a request.
    let (desk, control, recording) = real_desk_with_control_on(Some("Hey Jeff")).await;
    control.on_lock_changed(false);
    control.push_to_talk(control.generation(), KEY, true);
    desk.room.person_plays(&recording);

    // The key is let go when the recording has played, with no silence after.
    assert!(
        wait_for(
            Duration::from_secs(recording.len() as u64 / 16_000 + 3),
            || desk.room.person_pending() == 0
        )
        .await,
        "the recording was played"
    );
    control.push_to_talk(control.generation(), KEY, false);
    real_reply_plays_on_the_speaker(&desk).await;
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs models: see crates/voice/README.md"]
async fn real_models_with_both_off_or_locked_no_audio_leaves_the_device() {
    let (desk, control, recording) = real_desk_with_control().await;
    let nothing_left_the_device = || {
        desk.room.state().opens == 0
            && desk.link.binaries.load(Ordering::SeqCst) == 0
            && heard_words(&desk).is_empty()
            && desk.room.played_total() == 0
    };
    // The recording is played out, then a few seconds more for anything late.
    let recording_played_out = async |desk: &Desk| {
        wait_for(
            Duration::from_secs(recording.len() as u64 / 16_000 + 3),
            || desk.room.person_pending() == 0,
        )
        .await;
        tokio::time::sleep(Duration::from_secs(3)).await;
    };

    // Unlocked, but neither way to listen is on.
    control.on_lock_changed(false);
    desk.room.person_plays(&recording);
    recording_played_out(&desk).await;
    assert!(nothing_left_the_device(), "both off");

    // Always listening and the key held, but the computer is locked.
    control.on_lock_changed(true);
    control.set_always_listening(true).unwrap();
    control.push_to_talk(control.generation(), KEY, true);
    desk.room.person_plays(&recording);
    recording_played_out(&desk).await;
    assert!(nothing_left_the_device(), "locked");

    // The same set-up does work once the computer is unlocked. The earlier
    // plays were never taken up by the closed microphone: drop them.
    desk.room.person_goes_quiet();
    control.on_lock_changed(false);
    desk.room.person_plays(&recording);
    real_reply_plays_on_the_speaker(&desk).await;
    control.push_to_talk(control.generation(), KEY, false);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_household_computer_listens_always_and_has_no_keys_whatever_is_stored() {
    let (desk, store) = Desk::start_through_app_unswitched(Desk::standard_script(None)).await;
    store::write_push_to_talk_keys(&store, &[KEY.to_owned()], 100).unwrap();
    store::write_always_listening(&store, false, 100).unwrap();

    let control = ListeningControl::start_household(store, desk.switch.clone());
    let setting = control.setting();
    assert!(setting.always_listening_on);
    assert!(setting.push_to_talk_keys.is_empty());

    // It was removed from the household: the microphone closes at once, also
    // when the toggle command had opened it.
    control.on_lock_changed(false);
    control.toggle_microphone();
    assert!(control.state().microphone_on && control.state().toggled_open);
    control.set_household(false);
    assert!(!control.state().microphone_on);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_microphone_shows_only_while_it_should_be_open() {
    let (desk, control) = desk_with_control().await;
    control.on_lock_changed(false);
    control.on_microphone_missing(true);
    assert!(!control.status().microphone_missing, "nobody asked for it");
    control.push_to_talk(control.generation(), KEY, true);
    assert!(control.status().microphone_missing, "at once at a press");
    control.on_microphone_missing(false);
    assert!(!control.status().microphone_missing);
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_household_computer_misses_only_a_microphone_that_worked() {
    let (desk, store) = Desk::start_through_app_unswitched(Desk::standard_script(None)).await;
    let start = || {
        let control = ListeningControl::start_household(store.clone(), desk.switch.clone());
        control.on_lock_changed(false);
        control.on_microphone_missing(true);
        control
    };
    let control = start();
    assert!(!control.status().microphone_missing, "there never was one");
    control.on_microphone_missing(false);
    control.on_microphone_missing(true);
    assert!(control.status().microphone_missing);
    assert!(start().status().microphone_missing, "also after a restart");
    desk.server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_setting_survives_a_restart() {
    let (desk, control) = desk_with_control().await;
    control.set_always_listening(true).unwrap();
    control.keep_push_to_talk_keys(&[KEY.to_owned()]).unwrap();
    drop(control);

    // The app starts again on the same data folder.
    let (_core, store) =
        crate::relay_core_with(&desk.client_data_path(), crate::VoiceTaps::default()).unwrap();
    let control = ListeningControl::start(store, desk.switch.clone()).unwrap();
    let setting = control.setting();
    assert!(setting.always_listening_on);
    assert_eq!(setting.push_to_talk_keys, [KEY]);

    // Until the computer is known unlocked the microphone stays closed.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(desk.room.state().opens, 0);
    control.on_lock_changed(false);
    assert!(
        wait_for(Duration::from_secs(5), || desk.room.state().opens == 1).await,
        "the stored setting opens the microphone once unlocked"
    );
    desk.server.shutdown().await;
}
