//! The drive tests, on the axolotl fixture with two tags added.

use heem_protocol::character::{TagEvent, TagMoment};
use heem_protocol::figure::Pose;
use heem_protocol::voice::{DeviceState, VoiceState};

use super::{FigureDriver, FigureReference};
use crate::error::FigureError;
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
fn the_eyes_go_to_a_card_that_appears_and_back() {
    let mut figure = driver();
    let eyes_after = |figure: &mut FigureDriver, steps: usize| {
        let mut pose = figure.step(DT, None);
        for _ in 1..steps {
            pose = figure.step(DT, None);
        }
        pose.look_at.unwrap()
    };
    let person = eyes_after(&mut figure, 15);
    figure.look_at_card(0.5, -0.5);
    let card = eyes_after(&mut figure, 15);
    assert!(card[0] > person[0] && card[1] < person[1]);
    // The reply starts meanwhile: the look is finished first.
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    assert_eq!(eyes_after(&mut figure, 5), card);
    assert_eq!(eyes_after(&mut figure, 60), person);
    // Someone who speaks is looked at at once, and nothing is looked at while it rings.
    figure.look_at_card(0.5, -0.5);
    figure.set_voice_state(&voice_state(DeviceState::Listening));
    assert_eq!(eyes_after(&mut figure, 15), person);
    figure.set_voice_state(&voice_state(DeviceState::Ringing));
    figure.look_at_card(0.5, -0.5);
    assert_eq!(eyes_after(&mut figure, 15), person);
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
    // The nod is computed on the head: its rotation differs from a figure that did not nod.
    let mut control = driver();
    control.set_voice_state(&voice_state(DeviceState::Speaking));
    control.set_speech(vec![0.0; (3.0 * RATE) as usize], RATE);
    control.add_tag_event(in_clause("smile", 1.0));
    speak_until(&mut control, 0.0, 0.9);
    speak_until(&mut control, 0.9, 1.3);
    speak_until(&mut control, 1.3, 1.6);
    let nodding = speak_until(&mut figure, 1.6, 1.8);
    let plain = speak_until(&mut control, 1.6, 1.8);
    assert_ne!(rotation(&nodding, "head"), rotation(&plain, "head"));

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

const AXOLOTL_ZIP: &[u8] = include_bytes!("../../../../figures/axolotl/package/axolotl.zip");
const BEE_ZIP: &[u8] = include_bytes!("../../../../figures/bee/package/bee.zip");
const BUTTERFLY_ZIP: &[u8] = include_bytes!("../../../../figures/butterfly/package/butterfly.zip");

fn reference(id: &str, options: &[(&str, &str)]) -> FigureReference {
    FigureReference {
        id: id.to_string(),
        version: "0".to_string(),
        hash: "fake-hash".to_string(),
        options: options
            .iter()
            .map(|(name, choice)| (name.to_string(), choice.to_string()))
            .collect(),
    }
}

#[test]
fn the_character_record_picks_the_choices_and_the_figure() {
    let default = FigureDriver::for_character(BEE_ZIP, &reference("bee", &[]), 1).unwrap();
    let chosen =
        FigureDriver::for_character(BEE_ZIP, &reference("bee", &[("kind", "honey")]), 1).unwrap();
    assert_ne!(default.hidden_parts(), chosen.hidden_parts());
    let wrong = FigureDriver::for_character(BEE_ZIP, &reference("axolotl", &[]), 1);
    assert!(matches!(wrong, Err(FigureError::Manifest(_))));
}

#[test]
fn a_chosen_colour_gives_its_textures_and_an_unknown_one_the_figures_own() {
    let textures = |zip: &[u8], id: &str, option: &str, choice: &str| {
        let figure = reference(id, &[(option, choice)]);
        let driver = FigureDriver::for_character(zip, &figure, 1).unwrap();
        driver.chosen_textures().clone()
    };
    let gold = textures(AXOLOTL_ZIP, "axolotl", "colour", "gold");
    assert_eq!(gold.keys().collect::<Vec<_>>(), ["body", "face"]);
    assert!(gold.values().all(|png| png.starts_with(b"\x89PNG")));
    // The first choice is the look in the model, and a colour that is gone falls back to it.
    assert!(textures(AXOLOTL_ZIP, "axolotl", "colour", "pink").is_empty());
    assert!(textures(AXOLOTL_ZIP, "axolotl", "colour", "tartan").is_empty());
}

#[test]
fn every_colour_the_shipped_figures_offer_is_in_their_package() {
    for zip in [AXOLOTL_ZIP, BEE_ZIP, BUTTERFLY_ZIP] {
        let manifest = FigurePackage::from_zip(zip).unwrap().manifest;
        for option in &manifest.options {
            for choice in &option.choices {
                let figure = reference(&manifest.id, &[(&option.name, &choice.name)]);
                let driver = FigureDriver::for_character(zip, &figure, 1).unwrap();
                let own = choice.name == option.choices[0].name;
                let wanted = if own { 0 } else { choice.textures.len() };
                assert_eq!(driver.chosen_textures().len(), wanted, "{}", choice.name);
            }
        }
    }
}

/// How far the hips are above those of the same figure without the tag.
fn height(pose: &Pose, control: &Pose) -> f32 {
    pose.hips_position[1] - control.hips_position[1]
}

/// Two butterflies that speak: the first flies from 0.5 s on.
fn flying_butterfly() -> (FigureDriver, FigureDriver) {
    let [mut flying, mut standing] =
        [(); 2].map(|()| FigureDriver::from_zip(BUTTERFLY_ZIP, 3).unwrap());
    for figure in [&mut flying, &mut standing] {
        figure.set_voice_state(&voice_state(DeviceState::Speaking));
        figure.set_speech(vec![0.0; (20.0 * RATE) as usize], RATE);
    }
    flying.add_tag_event(in_clause("fly", 0.5));
    (flying, standing)
}

#[test]
fn a_butterfly_leaves_the_floor_while_it_speaks_and_lands_softly() {
    let (mut flying, mut standing) = flying_butterfly();
    let up = speak_until(&mut flying, 0.0, 4.0);
    let down = speak_until(&mut standing, 0.0, 4.0);
    assert!(height(&up, &down) > 0.15, "{}", height(&up, &down));
    for figure in [&mut flying, &mut standing] {
        figure.set_voice_state(&voice_state(DeviceState::Idle));
    }
    let mut before = height(&up, &down);
    for _ in 0..45 {
        let now = height(&flying.step(DT, None), &standing.step(DT, None));
        assert!(
            (now - before).abs() < 0.03,
            "it jumps from {before} to {now}"
        );
        before = now;
    }
    assert!(before.abs() < 1e-4, "it is still {before} up");
}

#[test]
fn a_long_reply_does_not_keep_a_figure_in_the_air() {
    let (mut flying, mut standing) = flying_butterfly();
    let up = speak_until(&mut flying, 0.0, 8.0);
    let down = speak_until(&mut standing, 0.0, 8.0);
    assert!(height(&up, &down) > 0.15);
    let landed = speak_until(&mut flying, 8.0, 10.0);
    let stood = speak_until(&mut standing, 8.0, 10.0);
    assert!(height(&landed, &stood).abs() < 1e-4);
}

#[test]
fn a_figure_waves_while_it_flies_and_lands_when_somebody_speaks() {
    let (mut flying, mut standing) = flying_butterfly();
    flying.add_tag_event(in_clause("wave", 2.0));
    let waving = speak_until(&mut flying, 0.0, 3.0);
    let down = speak_until(&mut standing, 0.0, 3.0);
    assert_eq!(flying.status().gesture.as_deref(), Some("wave"));
    assert!(height(&waving, &down) > 0.15);
    for figure in [&mut flying, &mut standing] {
        figure.set_voice_state(&voice_state(DeviceState::Listening));
    }
    let landed = run(&mut flying, 0.6);
    let stood = run(&mut standing, 0.6);
    assert!(height(&landed, &stood).abs() < 1e-4);
}

#[test]
fn a_cut_answer_brings_the_figure_down_and_starts_no_waiting_flight() {
    let (mut flying, mut standing) = flying_butterfly();
    speak_until(&mut flying, 0.0, 2.0);
    speak_until(&mut standing, 0.0, 2.0);
    flying.add_tag_event(TagEvent {
        tag: "fly".to_string(),
        value: None,
        moment: TagMoment::AfterAnswer,
    });
    // The voice state still says that it speaks.
    flying.speech_playback_stopped();
    let landed = run(&mut flying, 0.6);
    let stood = run(&mut standing, 0.6);
    assert!(height(&landed, &stood).abs() < 1e-4);
    flying.set_voice_state(&voice_state(DeviceState::Idle));
    assert_eq!(flying.status().gesture, None);
}

#[test]
fn a_flight_ends_in_time_while_no_frame_is_drawn() {
    let (mut flying, mut standing) = flying_butterfly();
    let up = speak_until(&mut flying, 0.0, 2.0);
    let down = speak_until(&mut standing, 0.0, 2.0);
    assert!(height(&up, &down) > 0.15);
    flying.set_voice_state(&voice_state(DeviceState::Idle));
    standing.set_voice_state(&voice_state(DeviceState::Idle));
    flying.pass_missed_time(60.0);
    let back = flying.step(DT, None);
    assert!(height(&back, &standing.step(DT, None)).abs() < 1e-4);
}

#[test]
fn a_new_answer_takes_over_the_flight_of_the_one_before() {
    let (mut flying, mut standing) = flying_butterfly();
    let before = speak_until(&mut flying, 0.0, 2.0);
    let level = height(&before, &speak_until(&mut standing, 0.0, 2.0));
    for state in [DeviceState::Idle, DeviceState::Speaking] {
        flying.set_voice_state(&voice_state(state));
        standing.set_voice_state(&voice_state(state));
    }
    flying.add_tag_event(in_clause("fly", 0.0));
    let taken_over = height(&flying.step(DT, Some(0.0)), &standing.step(DT, Some(0.0)));
    assert!(
        (taken_over - level).abs() < 0.03,
        "it jumps to {taken_over}"
    );
    // The first flight would have landed by now.
    let up = speak_until(&mut flying, 0.0, 4.0);
    let down = speak_until(&mut standing, 0.0, 4.0);
    assert!(height(&up, &down) > 0.15);
}

/// Speaks `tag` at 0.5 s with the real axolotl and returns the pose at 1.0 s.
fn axolotl_pose_after(tag: Option<&str>, shown_parts: Option<Vec<String>>) -> (Pose, FigureDriver) {
    let mut figure = FigureDriver::from_zip(AXOLOTL_ZIP, 3).unwrap();
    if let Some(parts) = shown_parts {
        figure.set_shown_parts(parts);
    }
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_speech(vec![0.0; (3.0 * RATE) as usize], RATE);
    if let Some(tag) = tag {
        figure.add_tag_event(in_clause(tag, 0.5));
    }
    let pose = speak_until(&mut figure, 0.0, 1.0);
    (pose, figure)
}

fn rotation(pose: &Pose, bone: &str) -> Option<[f32; 4]> {
    pose.bones
        .iter()
        .find(|b| b.bone == bone)
        .map(|b| b.rotation)
}

#[test]
fn a_tag_that_sets_a_driver_moves_the_gills() {
    let (with_tag, _) = axolotl_pose_after(Some("surprised"), None);
    let (without_tag, _) = axolotl_pose_after(None, None);
    let flared = rotation(&with_tag, "gill-top.L.1").unwrap();
    let resting = rotation(&without_tag, "gill-top.L.1").unwrap();
    assert_ne!(flared, resting);
}

#[test]
fn a_tag_leaves_the_drivers_it_does_not_set_alone() {
    let (with_tag, mut figure) = axolotl_pose_after(Some("sad"), None);
    let (without_tag, mut control) = axolotl_pose_after(None, None);
    let later_tag = speak_until(&mut figure, 1.0, 1.4);
    let later_control = speak_until(&mut control, 1.0, 1.4);
    let tail = |pose: &Pose| rotation(pose, "tail.1").unwrap();
    for (tagged, plain) in [(&with_tag, &without_tag), (&later_tag, &later_control)] {
        for (a, b) in tail(tagged).iter().zip(tail(plain)) {
            assert!((a - b).abs() < 1e-4, "tail differs: {a} {b}");
        }
    }
    assert_ne!(
        rotation(&with_tag, "gill-top.L.1"),
        rotation(&without_tag, "gill-top.L.1")
    );
}

#[test]
fn a_part_tag_sets_its_drivers_for_its_hold_time() {
    let (with_tag, mut figure) = axolotl_pose_after(Some("flare-gills"), None);
    let (without_tag, _) = axolotl_pose_after(None, None);
    assert_ne!(
        rotation(&with_tag, "gill-top.L.1"),
        rotation(&without_tag, "gill-top.L.1")
    );
    // The hold is 1.5 s from 0.5 s: by 3.0 s it is gone.
    let later = speak_until(&mut figure, 1.0, 3.0);
    let (control, _) = {
        let (_, mut control) = axolotl_pose_after(None, None);
        let pose = speak_until(&mut control, 1.0, 3.0);
        (pose, control)
    };
    assert_eq!(
        rotation(&later, "gill-top.L.1"),
        rotation(&control, "gill-top.L.1")
    );
}

#[test]
fn a_tag_that_needs_a_part_that_is_not_shown_takes_its_fallback() {
    let (_, shown) = axolotl_pose_after(Some("think"), None);
    assert_eq!(shown.status().expression.as_deref(), Some("think"));
    let (_, head_only) = axolotl_pose_after(Some("think"), Some(Vec::new()));
    assert_eq!(head_only.status().expression.as_deref(), Some("smile"));
}

#[test]
fn tag_moments_count_in_the_stream_rate_not_the_sample_rate() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    // The browser resampled the speech to 48000 Hz; the stream is at 22050 Hz.
    figure.set_speech(vec![0.0; 3 * 48_000], 48_000.0);
    figure.set_tag_sample_rate(RATE);
    figure.add_tag_event(TagEvent {
        tag: "smile".to_string(),
        value: None,
        moment: TagMoment::InClause {
            clause: 1,
            clause_start_sample: 22_050,
            at_ms: 0,
        },
    });
    let before = speak_until(&mut figure, 0.0, 0.9);
    assert!(weight(&before, "smile") < 0.01);
    let after = speak_until(&mut figure, 0.9, 1.3);
    assert!(weight(&after, "smile") > 0.9);
}

#[test]
fn a_mid_sentence_tag_fires_at_its_moment_by_the_devices_playback_position() {
    // The page path: the device plays the speech, so the page never sets the
    // speech, only the rate of the stream, and steps by the reported position.
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_tag_sample_rate(16_000.0);
    figure.add_tag_event(TagEvent {
        tag: "smile".to_string(),
        value: None,
        moment: TagMoment::InClause {
            clause: 0,
            clause_start_sample: 16_000,
            at_ms: 700,
        },
    });
    // 1.7 s into the answer.
    figure.step(DT, Some(1.65));
    assert_eq!(figure.status().queued_tags, 1);
    figure.step(DT, Some(1.70));
    let status = figure.status();
    assert_eq!(status.queued_tags, 0);
    assert_eq!(status.expression.as_deref(), Some("smile"));
    assert!(status.dropped_tags.is_empty());
}

#[test]
fn a_stop_before_an_unheard_tag_fires_nothing() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_tag_sample_rate(16_000.0);
    figure.add_tag_event(TagEvent {
        tag: "smile".to_string(),
        value: None,
        moment: TagMoment::InClause {
            clause: 0,
            clause_start_sample: 16_000,
            at_ms: 100,
        },
    });
    // The tag is due at 1.10 s; the device confirmed only 1.0 s.
    figure.set_confirmed_heard_seconds(1.0);
    figure.step(DT, Some(1.0));
    figure.set_voice_state(&voice_state(DeviceState::Idle));
    let status = figure.status();
    assert_eq!(status.expression, None);
    assert_eq!(status.gesture, None);
}

#[test]
fn a_tag_the_last_report_confirmed_fires_though_no_frame_was_drawn_since() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_tag_sample_rate(16_000.0);
    figure.add_tag_event(TagEvent {
        tag: "smile".to_string(),
        value: None,
        moment: TagMoment::InClause {
            clause: 0,
            clause_start_sample: 16_000,
            at_ms: 700,
        },
    });
    // The tag is due at 1.70 s; the report came after the last frame.
    figure.step(DT, Some(1.0));
    figure.set_confirmed_heard_seconds(1.72);
    figure.set_voice_state(&voice_state(DeviceState::Idle));
    let status = figure.status();
    assert_eq!(status.expression.as_deref(), Some("smile"));
    assert!(status.dropped_tags.is_empty());
}

#[test]
fn the_fixed_table_is_tried_for_a_tag_without_a_working_fallback() {
    use super::tags::{TagDef, TagTable};
    use std::collections::BTreeSet;

    let tag = |name: &str, needs: &[&str]| TagDef {
        name: name.to_string(),
        kind: "expression".to_string(),
        expression: Some(name.to_string()),
        weight: 1.0,
        hold: None,
        clip: None,
        computed: None,
        lift: None,
        fallback: None,
        set: Default::default(),
        needs: needs.iter().map(|part| part.to_string()).collect(),
        showable: false,
    };
    let table = TagTable::new(
        vec![tag("laugh", &["arms"]), tag("smile", &[])],
        &BTreeSet::new(),
        BTreeSet::new(),
    );
    assert_eq!(
        table.resolve("laugh").map(|t| t.name.as_str()),
        Some("smile")
    );
    assert!(table.resolve("wave").is_none());
}

#[test]
fn a_tag_between_replies_does_not_carry_over() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_voice_state(&voice_state(DeviceState::Idle));
    figure.add_tag_event(in_clause("smile", 1.0));
    assert_eq!(figure.status().queued_tags, 0);
}

#[test]
fn tags_of_an_abandoned_reply_do_not_carry_over() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Thinking));
    figure.add_tag_event(in_clause("smile", 1.0));
    assert_eq!(figure.status().queued_tags, 1);
    figure.set_voice_state(&voice_state(DeviceState::Idle));
    assert_eq!(figure.status().queued_tags, 0);
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    assert_eq!(figure.status().queued_tags, 0);
}

#[test]
fn stopped_playback_drops_the_tags_after_the_answer() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_speech(vec![0.0; (3.0 * RATE) as usize], RATE);
    figure.add_tag_event(in_clause("smile", 1.0));
    figure.add_tag_event(TagEvent {
        tag: "smile".to_string(),
        value: None,
        moment: TagMoment::AfterAnswer,
    });
    assert_eq!(figure.status().queued_tags, 2);
    figure.speech_playback_stopped();
    assert_eq!(figure.status().queued_tags, 0);
    figure.set_voice_state(&voice_state(DeviceState::Idle));
    speak_until(&mut figure, 0.0, 0.5);
    assert_eq!(figure.status().expression, None);
}

#[test]
fn a_tag_at_a_text_offset_fires_when_the_page_has_shown_that_much() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.add_tag_event(TagEvent {
        tag: "smile".to_string(),
        value: None,
        moment: TagMoment::AtTextOffset {
            text_offset_chars: 10,
        },
    });
    figure.set_shown_text_chars(9);
    assert_eq!(figure.status().expression, None);
    assert_eq!(figure.status().queued_tags, 1);
    figure.set_shown_text_chars(10);
    assert_eq!(figure.status().expression.as_deref(), Some("smile"));
    assert_eq!(figure.status().queued_tags, 0);
}

#[test]
fn a_leading_text_tag_waits_for_the_end_while_no_count_is_reported() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.add_tag_event(TagEvent {
        tag: "smile".to_string(),
        value: None,
        moment: TagMoment::AtTextOffset {
            text_offset_chars: 0,
        },
    });
    figure.step(0.1, None);
    assert_eq!(figure.status().expression, None);
    figure.set_voice_state(&voice_state(DeviceState::Idle));
    assert_eq!(figure.status().expression.as_deref(), Some("smile"));
}

#[test]
fn stop_wins_when_the_server_goes_idle_first() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_speech(vec![0.0; (3.0 * RATE) as usize], RATE);
    figure.add_tag_event(TagEvent {
        tag: "smile".to_string(),
        value: None,
        moment: TagMoment::AfterAnswer,
    });
    figure.set_voice_state(&voice_state(DeviceState::Idle));
    assert_eq!(figure.status().expression.as_deref(), Some("smile"));
    figure.speech_playback_stopped();
    assert_eq!(figure.status().expression, None);
}

/// The shipped axolotl, which has the asleep state the fixture lacks.
fn shipped_axolotl() -> FigureDriver {
    let zip = include_bytes!("../../../../figures/axolotl/package/axolotl.zip");
    FigureDriver::from_zip(zip, 7).unwrap()
}

fn run(figure: &mut FigureDriver, seconds: f64) -> Pose {
    let mut pose = figure.step(DT, None);
    for _ in 1..(seconds / f64::from(DT)).round() as usize {
        pose = figure.step(DT, None);
    }
    pose
}

#[test]
fn a_sleeping_figure_closes_its_eyes_and_wakes_again() {
    let mut figure = shipped_axolotl();
    figure.set_asleep(true);
    assert_eq!(figure.status().figure_state, "asleep");
    // Long past the first blinks: the eyes stay closed.
    run(&mut figure, 3.0);
    assert!(figure.sleeps_soundly());
    for _ in 0..90 {
        assert!(weight(&figure.step(DT, None), "blink") > 0.9);
    }
    figure.set_asleep(false);
    assert!(!figure.sleeps_soundly());
    assert_eq!(figure.status().figure_state, "idle");
    // Open again, whether or not it blinks at some moment of this half second.
    run(&mut figure, 1.0);
    let open = (0..15).any(|_| weight(&figure.step(DT, None), "blink") < 0.01);
    assert!(open);
}

#[test]
fn a_sleeping_figure_is_awake_while_the_device_does_something() {
    let mut figure = shipped_axolotl();
    figure.set_asleep(true);
    for (state, shown) in [
        (DeviceState::Ringing, "idle"),
        (DeviceState::Idle, "asleep"),
        (DeviceState::Speaking, "speaking"),
        (DeviceState::Idle, "asleep"),
    ] {
        figure.set_voice_state(&voice_state(state));
        assert_eq!(figure.status().figure_state, shown);
    }
    // A muted microphone does not wake it.
    figure.set_voice_state(&VoiceState {
        muted: true,
        ..voice_state(DeviceState::Idle)
    });
    assert_eq!(figure.status().figure_state, "asleep");
    figure.set_asleep(false);
    assert_eq!(figure.status().figure_state, "muted");
}

#[test]
fn a_figure_without_an_asleep_state_stays_as_it_is() {
    let mut figure = driver();
    figure.set_asleep(true);
    assert_eq!(figure.status().figure_state, "idle");
    run(&mut figure, 3.0);
    assert!(!figure.sleeps_soundly());
}

#[test]
fn the_mouth_follows_the_loudness_the_device_tells() {
    let mut figure = driver();
    figure.set_voice_state(&voice_state(DeviceState::Speaking));
    figure.set_heard_loudness(0.2);
    assert!(weight(&run(&mut figure, 0.5), "aa") > 0.9);
    // A pause inside the sentence.
    figure.set_heard_loudness(0.0);
    assert!(weight(&run(&mut figure, 0.5), "aa") < 0.01);
    // The answer is cut off while it is loud.
    figure.set_heard_loudness(0.2);
    run(&mut figure, 0.5);
    figure.clear_speech();
    assert!(weight(&run(&mut figure, 0.5), "aa") < 0.01);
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
