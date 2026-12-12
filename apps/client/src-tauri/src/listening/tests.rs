//! The listening setting against the real server, with the desktop started
//! through the app's own wiring and the voice on a fake room. The lock check
//! and the global shortcut need a real desktop session, so the tests tell the
//! control what they would tell it.

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::ListeningControl;
use crate::voice::tests::{ANSWER_SAMPLES, Desk, REQUEST_AMPLITUDE, wait_for};

const KEY: &str = "Control+Shift+Space";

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
    control.push_to_talk(true);
    desk.room.person_says(77, 25, REQUEST_AMPLITUDE);

    // The key is held through the reply.
    answer_plays_out(&desk).await;
    control.push_to_talk(false);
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
    control.push_to_talk(true);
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
async fn the_setting_survives_a_restart() {
    let (desk, control) = desk_with_control().await;
    control.set_always_listening(true).unwrap();
    control.keep_push_to_talk_key(Some(KEY)).unwrap();
    drop(control);

    // The app starts again on the same data folder.
    let (_core, store) =
        crate::relay_core_with(&desk.client_data_path(), crate::VoiceTaps::default()).unwrap();
    let control = ListeningControl::start(store, desk.switch.clone()).unwrap();
    let setting = control.setting();
    assert!(setting.always_listening_on);
    assert_eq!(setting.push_to_talk_key.as_deref(), Some(KEY));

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
