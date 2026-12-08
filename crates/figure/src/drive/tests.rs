//! The drive tests, on the axolotl fixture with two tags added.

use heem_protocol::character::{TagEvent, TagMoment};
use heem_protocol::figure::Pose;
use heem_protocol::voice::{DeviceState, VoiceState};

use super::FigureDriver;
use crate::package::fixtures::{MANIFEST, axolotl_zip};
use crate::package::{FigurePackage, MANIFEST_FILE, write_zip};

const DT: f32 = 1.0 / 30.0;
const RATE: f32 = 22_050.0;

const TAGS: &str = r#"
[[tag]]
name = "smile"
kind = "expression"
expression = "smile"

[[tag]]
name = "nod"
kind = "gesture"
clip = "clips/nod.vrma"
"#;

/// The fixture package with a `smile` expression tag and a `nod` gesture tag.
fn driver() -> FigureDriver {
    let package = FigurePackage::from_zip(&axolotl_zip()).unwrap();
    let mut files = vec![
        (
            MANIFEST_FILE.to_string(),
            format!("{MANIFEST}{TAGS}").into_bytes(),
        ),
        ("axolotl.vrm".to_string(), package.model.clone()),
        (
            "clips/nod.vrma".to_string(),
            package.clips["clips/think.vrma"].clone(),
        ),
    ];
    for (path, bytes) in &package.clips {
        files.push((path.clone(), bytes.clone()));
    }
    FigureDriver::from_zip(&write_zip(&files).unwrap(), 7).unwrap()
}

fn voice_state(state: DeviceState) -> VoiceState {
    VoiceState {
        state,
        muted: false,
        winding_down: false,
        notification_arrived: false,
    }
}

fn in_clause(tag: &str, seconds: f64) -> TagEvent {
    TagEvent {
        tag: tag.to_string(),
        value: None,
        moment: TagMoment::InClause {
            clause: 0,
            clause_start_sample: (seconds * f64::from(RATE)) as u64,
            at_ms: 0,
        },
    }
}

fn weight(pose: &Pose, name: &str) -> f32 {
    pose.expressions
        .iter()
        .find(|e| e.name == name)
        .map_or(0.0, |e| e.weight)
}

/// Runs the driver from `from` to `to` seconds of speech, returning the last pose.
fn speak_until(figure: &mut FigureDriver, from: f64, to: f64) -> Pose {
    let mut pose = figure.step(DT, Some(from));
    let mut position = from;
    while position < to {
        position += f64::from(DT);
        pose = figure.step(DT, Some(position));
    }
    pose
}

#[test]
fn the_figure_state_follows_the_voice_state_and_the_eyes_move() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Listening));
    let mut listening = figure.step(DT, None);
    for _ in 0..15 {
        listening = figure.step(DT, None);
    }
    assert_eq!(figure.status().figure_state, "listening");
    figure.set_voice_state(&voice_state(DeviceState::Thinking));
    let mut thinking = listening.clone();
    for _ in 0..15 {
        thinking = figure.step(DT, None);
    }
    assert_eq!(figure.status().figure_state, "thinking");
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.step(DT, None);
    assert_eq!(figure.status().figure_state, "speaking");
    assert!(listening.look_at.is_some());
    assert!(thinking.look_at.is_some());
    assert_ne!(listening.look_at, thinking.look_at);
}

#[test]
fn a_tag_fires_in_its_clause_and_ends_with_the_reply() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_speech(vec![0.0; (3.0 * RATE) as usize], RATE);
    figure.add_tag_event(in_clause("smile", 1.0));
    figure.add_tag_event(in_clause("nod", 1.5));

    let before = speak_until(&mut figure, 0.0, 0.9);
    assert!(weight(&before, "smile") < 0.01);
    let after = speak_until(&mut figure, 0.9, 1.3);
    assert!(
        weight(&after, "smile") > 0.9,
        "smile is {}",
        weight(&after, "smile")
    );
    assert_eq!(figure.status().gesture, None);
    speak_until(&mut figure, 1.3, 1.6);
    assert_eq!(figure.status().gesture.as_deref(), Some("nod"));

    figure.set_voice_state(&voice_state(DeviceState::Idle));
    let mut pose = figure.step(DT, None);
    for _ in 0..18 {
        pose = figure.step(DT, None);
    }
    assert!(
        weight(&pose, "smile") < 0.05,
        "smile is {}",
        weight(&pose, "smile")
    );
}

#[test]
fn talking_over_the_reply_drops_the_queued_tags() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_speech(vec![0.0; (3.0 * RATE) as usize], RATE);
    figure.add_tag_event(in_clause("smile", 1.0));
    assert_eq!(figure.status().queued_tags, 1);
    figure.set_voice_state(&voice_state(DeviceState::Listening));
    assert_eq!(figure.status().queued_tags, 0);
    let pose = speak_until(&mut figure, 0.0, 1.5);
    // The listening clip may show a smile of its own: compare with a figure that had no tag.
    let mut control = driver();
    control.set_voice_state(&voice_state(DeviceState::Speaking));
    control.set_voice_state(&voice_state(DeviceState::Listening));
    let control_pose = speak_until(&mut control, 0.0, 1.5);
    assert_eq!(weight(&pose, "smile"), weight(&control_pose, "smile"));
    assert_eq!(figure.status().expression, None);
}
