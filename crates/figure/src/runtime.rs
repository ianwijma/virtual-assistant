//! The figure's pose from moment to moment: the state's clip (crossfaded when the state
//! changes), a blink, and a mouth that follows the loudness of the speech.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use heem_protocol::figure::{BonePose, ExpressionWeight, Pose};

use crate::clip::{ClipSample, HumanoidClip};
use crate::drivers::{Drivers, ease};
use crate::error::FigureError;
use crate::manifest::{DriverKind, Manifest};
use crate::math::{QUAT_IDENTITY, Quat, quat_invert, quat_multiply, quat_slerp, vec3_lerp};
use crate::model::ModelRest;
use crate::package::FigurePackage;

/// The state the figure starts in.
pub const START_STATE: &str = "idle";
/// The state of a muted microphone, in which the figure stands still.
const MUTED_STATE: &str = "muted";
/// How long a state change crossfades, in seconds.
pub const FADE_SECONDS: f64 = 0.42;
/// The time of the first blink, in seconds.
const FIRST_BLINK_AT: f64 = 1.5;
/// How long one blink lasts, in seconds.
const BLINK_SECONDS: f64 = 0.18;
/// The loudness window the mouth listens to, in seconds.
const MOUTH_WINDOW_SECONDS: f64 = 0.021;

/// A small seeded random number generator (splitmix64).
#[derive(Clone, Debug)]
struct Splitmix64(u64);

impl Splitmix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number in `[0, 1)`.
    fn next_unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The base layer: bone rotations and the hips' position.
#[derive(Clone, Debug)]
struct BasePose {
    rotations: BTreeMap<String, Quat>,
    hips_position: [f64; 3],
    /// Expression weights the state's clip authors, such as `blink` closed while asleep.
    expressions: BTreeMap<String, f64>,
}

/// What a crossfade leaves: the old state, still playing, or a pose held from an
/// interrupted crossfade.
enum Outgoing {
    Playing { state: String, time: f64 },
    Held(BasePose),
}

/// A state change in progress.
struct Fade {
    outgoing: Outgoing,
    elapsed: f64,
}

struct StateClip {
    clip_path: String,
    loops: bool,
    /// The clip is one pose, such as leaning in to listen: the idle clip's movement goes on
    /// in it, so that the figure does not freeze.
    lives_on: bool,
    /// The driver values the clip's part tracks amount to.
    parts: BTreeMap<String, f64>,
}

/// How the clip of a state plays. A muted figure is held still on purpose.
fn state_clip(manifest: &Manifest, state: &str, clip_path: &str) -> StateClip {
    let parts_of = |clip_path: &str| {
        manifest
            .clip_settings(clip_path)
            .map(|settings| settings.parts.clone())
            .unwrap_or_default()
    };
    let loops = manifest.clip_loops(clip_path);
    let lives_on = !loops && state != MUTED_STATE;
    let mut parts = parts_of(clip_path);
    if lives_on && let Some(idle_path) = manifest.states.get(START_STATE) {
        // The beats go on too: the wings flutter and the gills sway.
        for (name, value) in parts_of(idle_path) {
            let beats = manifest
                .drivers
                .iter()
                .any(|driver| driver.name == name && matches!(driver.kind, DriverKind::Beat));
            if beats {
                parts.entry(name).or_insert(value);
            }
        }
    }
    StateClip {
        clip_path: clip_path.to_string(),
        loops,
        lives_on,
        parts,
    }
}

struct Speech {
    samples: Vec<f32>,
    sample_rate: f32,
}

/// Runs one figure.
pub struct FigureRuntime {
    state_clips: BTreeMap<String, StateClip>,
    clips: BTreeMap<String, HumanoidClip>,
    hips_rest_position: [f64; 3],
    state: String,
    /// Seconds since the current state began.
    state_time: f64,
    /// Seconds since the runtime started.
    time: f64,
    fade: Option<Fade>,
    /// The base pose of the last frame.
    last_base: BasePose,
    random: Splitmix64,
    blink_start: f64,
    speech: Option<Speech>,
    /// The loudness (RMS) of the speech heard now, when the device plays it and only
    /// tells how loud it is.
    heard_loudness: f64,
    mouth: f64,
    drivers: Drivers,
    /// Expressions the chosen choices hold at a fixed weight.
    held_expressions: BTreeMap<String, f64>,
    hidden_parts: Vec<String>,
}

impl FigureRuntime {
    /// Parses the model and every state's clip. The figure starts in `idle`.
    pub fn new(package: FigurePackage, seed: u64) -> Result<Self, FigureError> {
        let model = ModelRest::from_vrm(&package.manifest.model, &package.model)?;
        let mut clips = BTreeMap::new();
        for (clip_path, bytes) in &package.clips {
            clips.insert(
                clip_path.clone(),
                HumanoidClip::from_vrma(clip_path, bytes, model.hips_position[1])?,
            );
        }
        let state_clips = package
            .manifest
            .states
            .iter()
            .map(|(state, clip_path)| {
                let clip = state_clip(&package.manifest, state, clip_path);
                (state.clone(), clip)
            })
            .collect();
        let start_parts = package
            .manifest
            .states
            .get(START_STATE)
            .and_then(|clip_path| package.manifest.clip_settings(clip_path))
            .map(|settings| settings.parts.clone());
        let drivers = Drivers::new(
            package.manifest.drivers.clone(),
            model.node_rotations.clone(),
            FADE_SECONDS,
            start_parts.as_ref(),
        );
        let mut runtime = Self {
            drivers,
            held_expressions: BTreeMap::new(),
            hidden_parts: Vec::new(),
            state_clips,
            clips,
            hips_rest_position: model.hips_position,
            state: START_STATE.to_string(),
            state_time: 0.0,
            time: 0.0,
            fade: None,
            last_base: BasePose {
                rotations: BTreeMap::new(),
                hips_position: model.hips_position,
                expressions: BTreeMap::new(),
            },
            random: Splitmix64(seed),
            blink_start: FIRST_BLINK_AT,
            speech: None,
            heard_loudness: 0.0,
            mouth: 0.0,
        };
        if !runtime.state_clips.contains_key(START_STATE) {
            return Err(FigureError::UnknownState(START_STATE.to_string()));
        }
        runtime.last_base = runtime.sample_state(START_STATE, 0.0);
        runtime.set_choices(&package.manifest);
        Ok(runtime)
    }

    /// Every option uses its first choice: it shows its meshes and holds its expressions.
    pub fn set_choices(&mut self, manifest: &Manifest) {
        let choices = manifest.chosen_choices();
        self.hidden_parts = manifest
            .optional
            .iter()
            .filter(|mesh| !choices.iter().any(|choice| choice.show.contains(mesh)))
            .cloned()
            .collect();
        self.held_expressions = choices
            .into_iter()
            .flat_map(|choice| choice.expressions.clone())
            .collect();
    }

    /// The names of the states, in order.
    pub fn state_names(&self) -> Vec<String> {
        self.state_clips.keys().cloned().collect()
    }

    /// The optional meshes that the chosen choices do not show.
    pub fn hidden_parts(&self) -> Vec<String> {
        self.hidden_parts.clone()
    }

    /// The state the figure is in.
    pub fn state(&self) -> &str {
        &self.state
    }

    /// Changes state: the pose crossfades to the new clip over 0.42 s, while the old
    /// clip keeps playing. A change during a crossfade holds the blended pose instead.
    pub fn set_state(&mut self, name: &str) -> Result<(), FigureError> {
        if !self.state_clips.contains_key(name) {
            return Err(FigureError::UnknownState(name.to_string()));
        }
        let outgoing = match self.fade.take() {
            Some(_) => Outgoing::Held(self.last_base.clone()),
            None => Outgoing::Playing {
                state: self.state.clone(),
                time: self.state_time,
            },
        };
        self.fade = Some(Fade {
            outgoing,
            elapsed: 0.0,
        });
        self.state = name.to_string();
        self.state_time = 0.0;
        self.drivers.set_target(Some(&self.state_clips[name].parts));
        Ok(())
    }

    /// Sets the speech the mouth follows: mono samples at `sample_rate`.
    pub fn set_speech(&mut self, samples: Vec<f32>, sample_rate: f32) {
        self.speech = Some(Speech {
            samples,
            sample_rate,
        });
    }

    /// The loudness (RMS) of the speech heard now, for a figure whose speech the device
    /// plays: the mouth follows it instead of samples. 0 for silence.
    pub fn set_heard_loudness(&mut self, loudness: f64) {
        self.heard_loudness = loudness;
    }

    /// Stops following speech.
    pub fn clear_speech(&mut self) {
        self.speech = None;
        self.heard_loudness = 0.0;
    }

    /// Seconds since the current state began.
    pub fn state_seconds(&self) -> f64 {
        self.state_time
    }

    fn sample_state(&self, state: &str, state_time: f64) -> BasePose {
        let state_clip = &self.state_clips[state];
        let sample: ClipSample =
            self.clips[&state_clip.clip_path].sample(state_time, state_clip.loops);
        let mut pose = BasePose {
            rotations: sample.rotations,
            hips_position: sample.hips_position.unwrap_or(self.hips_rest_position),
            expressions: sample.expressions,
        };
        if state_clip.lives_on {
            self.add_idle_movement(&mut pose, state_time);
        }
        pose
    }

    /// Add what the idle clip has moved since its start. That is nothing at first, so the
    /// movement grows out of the pose.
    fn add_idle_movement(&self, pose: &mut BasePose, seconds: f64) {
        let Some(idle) = self.state_clips.get(START_STATE) else {
            return;
        };
        let clip = &self.clips[&idle.clip_path];
        let start = clip.sample(0.0, idle.loops);
        let now = clip.sample(seconds, idle.loops);
        for (bone, rotation) in &now.rotations {
            let Some(from) = start.rotations.get(bone) else {
                continue;
            };
            let moved = quat_multiply(quat_invert(*from), *rotation);
            let posed = pose.rotations.entry(bone.clone()).or_insert(QUAT_IDENTITY);
            *posed = quat_multiply(*posed, moved);
        }
        if let (Some(from), Some(to)) = (start.hips_position, now.hips_position) {
            for axis in 0..3 {
                pose.hips_position[axis] += to[axis] - from[axis];
            }
        }
    }

    /// The clip's pose at the current time, with the crossfade applied: the outgoing
    /// motion keeps playing while its weight eases out.
    fn base_pose(&mut self, dt: f64) -> BasePose {
        let target = self.sample_state(&self.state, self.state_time);
        let Some(fade) = self.fade.as_mut() else {
            return target;
        };
        fade.elapsed += dt;
        let raw = (fade.elapsed / FADE_SECONDS).min(1.0);
        let amount = ease(raw);
        let from = match &mut fade.outgoing {
            Outgoing::Playing { state, time } => {
                *time += dt;
                let (state, time) = (state.clone(), *time);
                self.sample_state(&state, time)
            }
            Outgoing::Held(held) => held.clone(),
        };
        let mut rotations = BTreeMap::new();
        for bone in from.rotations.keys().chain(target.rotations.keys()) {
            let from_rotation = from.rotations.get(bone).copied().unwrap_or(QUAT_IDENTITY);
            let to_rotation = target.rotations.get(bone).copied().unwrap_or(QUAT_IDENTITY);
            rotations.insert(bone.clone(), quat_slerp(from_rotation, to_rotation, amount));
        }
        let mut expressions = BTreeMap::new();
        for name in from.expressions.keys().chain(target.expressions.keys()) {
            let from_weight = from.expressions.get(name).copied().unwrap_or(0.0);
            let to_weight = target.expressions.get(name).copied().unwrap_or(0.0);
            expressions.insert(
                name.clone(),
                from_weight + (to_weight - from_weight) * amount,
            );
        }
        let blended = BasePose {
            rotations,
            hips_position: vec3_lerp(from.hips_position, target.hips_position, amount),
            expressions,
        };
        if raw >= 1.0 {
            self.fade = None;
        }
        blended
    }

    fn blink_weight(&mut self) -> f64 {
        // Move on to the next blink once this one is over.
        while self.time >= self.blink_start + BLINK_SECONDS {
            self.blink_start += 2.0 + self.random.next_unit() * 4.0;
        }
        if self.time >= self.blink_start {
            (PI * (self.time - self.blink_start) / BLINK_SECONDS)
                .sin()
                .max(0.0)
        } else {
            0.0
        }
    }

    /// How far the mouth is to open, from the loudness of the speech.
    fn mouth_target(&self, audio_position: Option<f64>) -> f64 {
        let loudness = self
            .samples_loudness(audio_position)
            .max(self.heard_loudness);
        ((loudness - 0.01) * 7.0).clamp(0.0, 1.0)
    }

    /// The loudness of the samples given to `set_speech` just before `audio_position`.
    fn samples_loudness(&self, audio_position: Option<f64>) -> f64 {
        let (Some(speech), Some(position)) = (&self.speech, audio_position) else {
            return 0.0;
        };
        let rate = f64::from(speech.sample_rate);
        if position < 0.0 || rate <= 0.0 {
            return 0.0;
        }
        let end = ((position * rate) as usize).min(speech.samples.len());
        if end == 0 || position * rate >= speech.samples.len() as f64 {
            return 0.0;
        }
        let window = ((MOUTH_WINDOW_SECONDS * rate) as usize).max(1);
        let start = end.saturating_sub(window);
        let slice = &speech.samples[start..end];
        let mean_square = slice
            .iter()
            .map(|s| f64::from(*s) * f64::from(*s))
            .sum::<f64>()
            / slice.len() as f64;
        mean_square.sqrt()
    }

    /// Advances `dt` seconds and returns the pose. `audio_position` is how far the speech has
    /// played, in seconds, if it is playing.
    pub fn step(&mut self, dt: f32, audio_position: Option<f64>) -> Pose {
        let dt = f64::from(dt).max(0.0);
        self.time += dt;
        self.state_time += dt;
        let base = self.base_pose(dt);
        self.last_base = base.clone();

        let blink = self.blink_weight();
        let target = self.mouth_target(audio_position);
        self.mouth += (target - self.mouth) * (dt * 18.0).min(1.0);

        // The authored expressions come first; the automatic blink and the mouth go on
        // top: a blink never opens an eye the clip closes, and the mouth adds to the clip's.
        let mut expressions = self.held_expressions.clone();
        expressions.extend(base.expressions.clone());
        let authored_blink = expressions.get("blink").copied().unwrap_or(0.0);
        expressions.insert("blink".to_string(), authored_blink.max(blink));
        let authored_mouth = expressions.get("aa").copied().unwrap_or(0.0);
        expressions.insert("aa".to_string(), authored_mouth + self.mouth);

        // Layer 6, the parts: the drivers' bones, added to the clip's humanoid bones.
        self.drivers.step(dt);
        let mut bones: Vec<BonePose> = base
            .rotations
            .iter()
            .map(|(bone, rotation)| BonePose {
                bone: bone.clone(),
                rotation: rotation.map(|value| value as f32),
            })
            .collect();
        bones.extend(self.drivers.poses(self.time));

        Pose {
            bones,
            hips_position: base.hips_position.map(|value| value as f32),
            expressions: expressions
                .into_iter()
                .map(|(name, weight)| ExpressionWeight {
                    name,
                    weight: weight.clamp(0.0, 1.0) as f32,
                })
                .collect(),
            look_at: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::fixtures::axolotl_zip;

    const DT: f32 = 1.0 / 30.0;

    fn runtime() -> FigureRuntime {
        FigureRuntime::new(FigurePackage::from_zip(&axolotl_zip()).unwrap(), 7).unwrap()
    }

    fn expression(pose: &Pose, name: &str) -> f32 {
        pose.expressions
            .iter()
            .find(|e| e.name == name)
            .unwrap()
            .weight
    }

    #[test]
    fn the_figure_blinks_after_the_first_second() {
        let mut figure = runtime();
        let mut peak = 0.0_f32;
        for step in 1..=300 {
            let pose = figure.step(DT, None);
            if step == 30 {
                assert_eq!(expression(&pose, "blink"), 0.0, "no blink at t = 1.0 s");
            }
            peak = peak.max(expression(&pose, "blink"));
        }
        assert!(peak > 0.9, "the blink peaked at {peak}");
    }

    #[test]
    fn the_mouth_follows_the_sound() {
        let rate = 16_000.0_f32;
        let sine: Vec<f32> = (0..16_000)
            .map(|n| 0.5 * (2.0 * std::f32::consts::PI * 440.0 * n as f32 / rate).sin())
            .collect();

        let mut loud = runtime();
        loud.set_speech(sine, rate);
        let mut pose = loud.step(DT, Some(0.0));
        for step in 1..=9 {
            pose = loud.step(DT, Some(f64::from(DT) * f64::from(step)));
        }
        assert!(
            expression(&pose, "aa") > 0.5,
            "aa was {}",
            expression(&pose, "aa")
        );

        let mut quiet = runtime();
        quiet.set_speech(vec![0.0; 16_000], rate);
        for step in 0..=9 {
            pose = quiet.step(DT, Some(f64::from(DT) * f64::from(step)));
        }
        assert!(expression(&pose, "aa") < 0.01);
    }

    fn rotation_distance(a: &BonePose, b: &BonePose) -> f32 {
        a.rotation
            .iter()
            .zip(&b.rotation)
            .map(|(x, y)| (x - y).abs())
            .sum()
    }

    #[test]
    fn a_state_change_crossfades_to_the_new_clip() {
        let mut figure = runtime();
        let mut before = figure.step(DT, None);
        for _ in 0..29 {
            before = figure.step(DT, None);
        }
        figure.set_state("thinking").unwrap();
        // 0.21 s into the change (6.3 steps): a bit under half way.
        let mut mid = before.clone();
        for _ in 0..6 {
            mid = figure.step(DT, None);
        }
        // What the idle and thinking clips would show by themselves at those times.
        let idle_alone = figure.sample_clip("idle", 30.0 * f64::from(DT) + 6.0 * f64::from(DT));
        let think_alone = figure.sample_clip("thinking", 6.0 * f64::from(DT));
        let mut checked = 0;
        for bone in &mid.bones {
            let idle = idle_alone.iter().find(|b| b.bone == bone.bone);
            let think = think_alone.iter().find(|b| b.bone == bone.bone);
            let (Some(idle), Some(think)) = (idle, think) else {
                continue;
            };
            if rotation_distance(idle, think) > 0.05 {
                assert!(
                    rotation_distance(bone, idle) > 1e-4,
                    "{} is still idle",
                    bone.bone
                );
                assert!(
                    rotation_distance(bone, think) > 1e-4,
                    "{} is already thinking",
                    bone.bone
                );
                checked += 1;
            }
        }
        assert!(checked > 0, "idle and thinking differ in no bone");

        // 0.5 s after the change the fade is over: the pose is the thinking clip's.
        let mut after = mid;
        for _ in 0..9 {
            after = figure.step(DT, None);
        }
        let think_alone = figure.sample_clip("thinking", 15.0 * f64::from(DT));
        for bone in &after.bones {
            if let Some(think) = think_alone.iter().find(|b| b.bone == bone.bone) {
                assert!(
                    rotation_distance(bone, think) < 1e-3,
                    "{} differs",
                    bone.bone
                );
            }
        }
        assert!(figure.set_state("nowhere").is_err());
    }

    fn committed_runtime(figure: &str) -> (FigureRuntime, Vec<u8>) {
        let path = format!(
            "{}/../../figures/{figure}/package/{figure}.zip",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(path).unwrap();
        let package = FigurePackage::from_zip(&bytes).unwrap();
        let model = package.model.clone();
        (FigureRuntime::new(package, 1).unwrap(), model)
    }

    fn bone<'a>(pose: &'a Pose, name: &str) -> &'a BonePose {
        pose.bones.iter().find(|b| b.bone == name).unwrap()
    }

    /// The bone's turn from its rest rotation: `inverse(rest) * rotation`.
    fn turn_from_rest(rest: Quat, bone: &BonePose) -> Quat {
        let rotation = bone.rotation.map(f64::from);
        crate::math::quat_multiply(crate::math::quat_invert(rest), rotation)
    }

    #[test]
    fn the_butterfly_beats_its_wings_in_flight_and_the_twin_mirrors() {
        let (mut figure, model) = committed_runtime("butterfly");
        let rests = ModelRest::from_vrm("butterfly.vrm", &model)
            .unwrap()
            .node_rotations;
        figure.set_state("flying").unwrap();
        let mut earlier = figure.step(DT, None);
        for _ in 0..30 {
            earlier = figure.step(DT, None);
        }
        // Half a beat later (the wing beat is one beat a second).
        let mut later = earlier.clone();
        for _ in 0..15 {
            later = figure.step(DT, None);
        }
        let left_turn =
            |pose: &Pose| turn_from_rest(rests["wing-fore.L.1"], bone(pose, "wing-fore.L.1"));
        let right_turn =
            |pose: &Pose| turn_from_rest(rests["wing-fore.R.1"], bone(pose, "wing-fore.R.1"));
        let swing = crate::math::quat_multiply(
            crate::math::quat_invert(left_turn(&earlier)),
            left_turn(&later),
        );
        let degrees = 2.0 * swing[3].abs().min(1.0).acos().to_degrees();
        assert!(degrees > 20.0, "the wing swung only {degrees} degrees");
        for pose in [&earlier, &later] {
            let (left, right) = (left_turn(pose), right_turn(pose));
            assert!((left[3] - right[3]).abs() < 1e-3);
            for axis in 0..3 {
                // The right twin turns about the axis with y and z negated.
                let sign = if axis == 0 { 1.0 } else { -1.0 };
                assert!((left[axis] - sign * right[axis]).abs() < 1e-3);
            }
        }
    }

    /// How far the bones turn in ten seconds of a state, once its crossfade is over.
    fn movement_in(figure: &mut FigureRuntime, state: &str) -> f32 {
        figure.set_state(state).unwrap();
        for _ in 0..30 {
            figure.step(DT, None);
        }
        let mut before = figure.step(DT, None);
        let mut moved = 0.0;
        for _ in 0..300 {
            let after = figure.step(DT, None);
            for bone_after in &after.bones {
                moved += rotation_distance(bone(&before, &bone_after.bone), bone_after);
            }
            before = after;
        }
        moved
    }

    #[test]
    fn a_figure_that_listens_moves_on_and_a_muted_one_stands_still() {
        for name in ["butterfly", "bee", "axolotl"] {
            let (mut figure, _) = committed_runtime(name);
            let first_idle = movement_in(&mut figure, "idle");
            let listening = movement_in(&mut figure, "listening");
            let idle_again = movement_in(&mut figure, "idle");
            assert!(first_idle > 0.5, "{name} idles: {first_idle}");
            assert!(listening > first_idle * 0.5, "{name}: {listening}");
            assert!(idle_again > first_idle * 0.5, "{name}: {idle_again}");
            assert!(movement_in(&mut figure, "muted") < 0.01, "{name}");
        }
    }

    #[test]
    fn the_bee_hides_the_parts_its_choices_do_not_show() {
        let (figure, _) = committed_runtime("bee");
        let hidden = figure.hidden_parts();
        assert!(hidden.iter().any(|part| part == "wings-long"));
        // the packaged bee holds no accessory meshes at all
        assert!(!hidden.iter().any(|part| part.starts_with("acc-")));
        assert!(!hidden.iter().any(|part| part == "wings-clear"));
    }

    impl FigureRuntime {
        /// One state's clip by itself, as bone poses (test helper).
        fn sample_clip(&self, state: &str, time: f64) -> Vec<BonePose> {
            let state_clip = &self.state_clips[state];
            self.clips[&state_clip.clip_path]
                .sample(time, state_clip.loops)
                .rotations
                .into_iter()
                .map(|(bone, rotation)| BonePose {
                    bone,
                    rotation: rotation.map(|value| value as f32),
                })
                .collect()
        }
    }
}
