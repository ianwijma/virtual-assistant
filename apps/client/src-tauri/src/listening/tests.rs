//! The listening setting against the real server, with the desktop started
//! through the app's own wiring and the voice on a fake room. The lock check
//! and the global shortcut need a real desktop session, so the tests tell the
//! control what they would tell it.
//!
//! The scripted tests run in CI. The `real_models_` tests run the same set-up
//! with the real speech models and are ignored there (run by hand, see
//! `crates/voice/README.md`).

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::ListeningControl;
use crate::voice::tests::{
    ANSWER_SAMPLES, Desk, ONE_SECOND, REQUEST_AMPLITUDE, RealModels, wait_for,
};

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

#[tokio::test(flavor = "multi_thread")]
async fn push_to_talk_held_gets_the_reply_on_the_speaker() {
    let (desk, control) = desk_with_control().await;
    control.on_lock_changed(false);
    control.push_to_talk(control.generation(), KEY, true);
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);

    // The key is held through the reply.
    answer_plays_out(&desk).await;
    control.push_to_talk(control.generation(), KEY, false);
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

    // A first reading that is locked or unreadable drops the kept toggle.
    let (desk, control) = desk_with_control().await;
    control.toggle_microphone();
    control.on_lock_unreadable();
    control.on_lock_changed(false);
    assert!(!control.state().microphone_on);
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
    use super::portal::{EventOrder, PortalEvent, on_portal_event};
    let mut timestamp = 0;
    let mut event = |held: bool, id: &str| {
        timestamp += 1;
        PortalEvent {
            shortcut_id: id.to_owned(),
            held,
            timestamp,
        }
    };
    let (desk, control) = desk_with_control().await;
    control.on_lock_changed(false);
    let keys = vec![KEY.to_owned(), OTHER_KEY.to_owned()];
    let generation = control.generation();
    let mut order = EventOrder::default();
    let key_id = "push-to-talk:Control-Shift-Space";

    // Another shortcut does nothing.
    on_portal_event(
        &control,
        generation,
        &keys,
        &mut order,
        event(true, "something-else"),
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(desk.room.state().opens, 0);

    on_portal_event(&control, generation, &keys, &mut order, event(true, key_id));
    assert!(
        wait_for(Duration::from_secs(5), || desk.room.state().opens == 1).await,
        "pressing the key opens the microphone"
    );
    assert!(control.state().held_keys.contains(KEY), "the key is held");
    on_portal_event(
        &control,
        generation,
        &keys,
        &mut order,
        event(false, "something-else"),
    );
    assert!(
        control.state().held_keys.contains(KEY),
        "another shortcut does not let go"
    );
    on_portal_event(
        &control,
        generation,
        &keys,
        &mut order,
        event(false, key_id),
    );
    assert!(control.state().held_keys.is_empty(), "letting go closes it");
    desk.server.shutdown().await;
}

/// A desk with the real speech models, its listening control, and the
/// recording of a person's voice. One scripted answer.
async fn real_desk_with_control() -> (Desk, ListeningControl, Vec<i16>) {
    let real = RealModels::load();
    let recording = real.recording.clone();
    let (desk, store) = Desk::start_through_app_unswitched(real.script(1)).await;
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
    let (desk, control, recording) = real_desk_with_control().await;
    control.on_lock_changed(false);
    control.push_to_talk(control.generation(), KEY, true);
    desk.room.person_plays(&recording);

    // The key is held through the reply.
    real_reply_plays_on_the_speaker(&desk).await;
    control.push_to_talk(control.generation(), KEY, false);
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
