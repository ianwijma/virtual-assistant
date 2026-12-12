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

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn the_portal_shortcut_holds_the_microphone_open() {
    use super::portal::{PortalEvent, on_portal_event};
    let event = |activated: bool, id: &str| {
        let shortcut_id = id.to_owned();
        if activated {
            PortalEvent::Activated { shortcut_id }
        } else {
            PortalEvent::Deactivated { shortcut_id }
        }
    };
    let (desk, control) = desk_with_control().await;
    control.on_lock_changed(false);

    // Another shortcut does nothing.
    on_portal_event(&control, event(true, "something-else"));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(desk.room.state().opens, 0);

    on_portal_event(&control, event(true, "push-to-talk"));
    assert!(
        wait_for(Duration::from_secs(5), || desk.room.state().opens == 1).await,
        "pressing the key opens the microphone"
    );
    assert!(control.state().push_to_talk_held, "the key is held");
    on_portal_event(&control, event(false, "something-else"));
    assert!(
        control.state().push_to_talk_held,
        "another shortcut does not let go"
    );
    on_portal_event(&control, event(false, "push-to-talk"));
    assert!(!control.state().push_to_talk_held, "letting go closes it");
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
    control.push_to_talk(true);
    desk.room.person_plays(&recording);

    // The key is held through the reply.
    real_reply_plays_on_the_speaker(&desk).await;
    control.push_to_talk(false);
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
    control.push_to_talk(true);
    desk.room.person_plays(&recording);
    recording_played_out(&desk).await;
    assert!(nothing_left_the_device(), "locked");

    // The same set-up does work once the computer is unlocked. The earlier
    // plays were never taken up by the closed microphone: drop them.
    desk.room.person_goes_quiet();
    control.on_lock_changed(false);
    desk.room.person_plays(&recording);
    real_reply_plays_on_the_speaker(&desk).await;
    control.push_to_talk(false);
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
