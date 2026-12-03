//! A `.vrma` animation, turned into humanoid tracks for the model's normalised bones.
//!
//! The normalisation is ported from `@pixiv/three-vrm-animation` 3.6.1
//! (`VRMAnimationLoaderPlugin._parseAnimation` and `createVRMAnimationClip`):
//! a bone's rotation `q` becomes `parentWorldRest * q * inverse(boneWorldRest)`,
//! and the hips' translation is moved by the hips parent's world matrix and scaled
//! by `modelHipsRestY / clipHipsRestY`.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::error::FigureError;
use crate::glb::Glb;
use crate::math::{
    MAT4_IDENTITY, Quat, mat4_rotation, mat4_transform_point, mat4_translation, quat_invert,
    quat_multiply, quat_slerp, vec3_lerp,
};

/// How a track moves between two keyframes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpolation {
    /// A straight (or spherical) blend.
    Linear,
    /// Hold the earlier keyframe until the next one.
    Step,
}

/// The rotation keyframes of one bone.
#[derive(Clone, Debug)]
pub struct RotationTrack {
    /// Keyframe times in seconds, rising.
    pub times: Vec<f64>,
    /// One quaternion per keyframe.
    pub rotations: Vec<Quat>,
    /// How to move between keyframes.
    pub interpolation: Interpolation,
}

/// The position keyframes of the hips.
#[derive(Clone, Debug)]
pub struct TranslationTrack {
    /// Keyframe times in seconds, rising.
    pub times: Vec<f64>,
    /// One position per keyframe, in the model's metres.
    pub positions: Vec<[f64; 3]>,
    /// How to move between keyframes.
    pub interpolation: Interpolation,
}

/// A clip of the humanoid: bone rotations and hips translation, in the model's normalised space.
#[derive(Clone, Debug)]
pub struct HumanoidClip {
    /// The length in seconds.
    pub duration: f64,
    /// Humanoid bone name to its rotation track.
    pub rotations: BTreeMap<String, RotationTrack>,
    /// The hips' position track, if the clip moves the hips.
    pub hips_translation: Option<TranslationTrack>,
    /// Expression name to its weight track.
    pub expressions: BTreeMap<String, ScalarTrack>,
}

/// The weight keyframes of one expression.
#[derive(Clone, Debug)]
pub struct ScalarTrack {
    /// Keyframe times in seconds, rising.
    pub times: Vec<f64>,
    /// One weight per keyframe.
    pub values: Vec<f64>,
    /// How to move between keyframes.
    pub interpolation: Interpolation,
}

/// A clip sampled at one time.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipSample {
    /// Humanoid bone name to rotation.
    pub rotations: BTreeMap<String, Quat>,
    /// The hips' position, if the clip moves the hips.
    pub hips_position: Option<[f64; 3]>,
    /// Expression name to weight.
    pub expressions: BTreeMap<String, f64>,
}

/// The humanoid bone parents, from `VRMHumanBoneParentMap`.
const BONE_PARENTS: &[(&str, &str)] = &[
    ("spine", "hips"),
    ("chest", "spine"),
    ("upperChest", "chest"),
    ("neck", "upperChest"),
    ("head", "neck"),
    ("leftEye", "head"),
    ("rightEye", "head"),
    ("jaw", "head"),
    ("leftUpperLeg", "hips"),
    ("leftLowerLeg", "leftUpperLeg"),
    ("leftFoot", "leftLowerLeg"),
    ("leftToes", "leftFoot"),
    ("rightUpperLeg", "hips"),
    ("rightLowerLeg", "rightUpperLeg"),
    ("rightFoot", "rightLowerLeg"),
    ("rightToes", "rightFoot"),
    ("leftShoulder", "upperChest"),
    ("leftUpperArm", "leftShoulder"),
    ("leftLowerArm", "leftUpperArm"),
    ("leftHand", "leftLowerArm"),
    ("rightShoulder", "upperChest"),
    ("rightUpperArm", "rightShoulder"),
    ("rightLowerArm", "rightUpperArm"),
    ("rightHand", "rightLowerArm"),
    ("leftThumbMetacarpal", "leftHand"),
    ("leftThumbProximal", "leftThumbMetacarpal"),
    ("leftThumbDistal", "leftThumbProximal"),
    ("leftIndexProximal", "leftHand"),
    ("leftIndexIntermediate", "leftIndexProximal"),
    ("leftIndexDistal", "leftIndexIntermediate"),
    ("leftMiddleProximal", "leftHand"),
    ("leftMiddleIntermediate", "leftMiddleProximal"),
    ("leftMiddleDistal", "leftMiddleIntermediate"),
    ("leftRingProximal", "leftHand"),
    ("leftRingIntermediate", "leftRingProximal"),
    ("leftRingDistal", "leftRingIntermediate"),
    ("leftLittleProximal", "leftHand"),
    ("leftLittleIntermediate", "leftLittleProximal"),
    ("leftLittleDistal", "leftLittleIntermediate"),
    ("rightThumbMetacarpal", "rightHand"),
    ("rightThumbProximal", "rightThumbMetacarpal"),
    ("rightThumbDistal", "rightThumbProximal"),
    ("rightIndexProximal", "rightHand"),
    ("rightIndexIntermediate", "rightIndexProximal"),
    ("rightIndexDistal", "rightIndexIntermediate"),
    ("rightMiddleProximal", "rightHand"),
    ("rightMiddleIntermediate", "rightMiddleProximal"),
    ("rightMiddleDistal", "rightMiddleIntermediate"),
    ("rightRingProximal", "rightHand"),
    ("rightRingIntermediate", "rightRingProximal"),
    ("rightRingDistal", "rightRingIntermediate"),
    ("rightLittleProximal", "rightHand"),
    ("rightLittleIntermediate", "rightLittleProximal"),
    ("rightLittleDistal", "rightLittleIntermediate"),
];

fn bone_parent(bone: &str) -> Option<&'static str> {
    BONE_PARENTS
        .iter()
        .find(|(name, _)| *name == bone)
        .map(|(_, parent)| *parent)
}

impl HumanoidClip {
    /// Reads the first animation of a `.vrma`. `model_hips_rest_y` is the model's hips height,
    /// used to scale the hips' movement to the model.
    pub fn from_vrma(
        file: &str,
        bytes: &[u8],
        model_hips_rest_y: f64,
    ) -> Result<Self, FigureError> {
        let glb = Glb::parse(file, bytes)?;
        let extension = glb
            .json
            .pointer("/extensions/VRMC_vrm_animation")
            .ok_or_else(|| glb.problem("it has no VRMC_vrm_animation extension"))?;
        // Humanoid bone name to node index, and the reverse.
        let mut bone_nodes: BTreeMap<String, usize> = BTreeMap::new();
        let mut node_bones: BTreeMap<usize, String> = BTreeMap::new();
        if let Some(bones) = extension
            .pointer("/humanoid/humanBones")
            .and_then(Value::as_object)
        {
            for (name, bone) in bones {
                if let Some(node) = bone.get("node").and_then(Value::as_u64) {
                    bone_nodes.insert(name.clone(), node as usize);
                    node_bones.insert(node as usize, name.clone());
                }
            }
        }
        // Expression node index to the expression's name (presets and custom ones).
        let mut node_expressions: BTreeMap<usize, String> = BTreeMap::new();
        for group in ["preset", "custom"] {
            if let Some(found) = extension
                .pointer(&format!("/expressions/{group}"))
                .and_then(Value::as_object)
            {
                for (name, expression) in found {
                    if let Some(node) = expression.get("node").and_then(Value::as_u64) {
                        node_expressions.insert(node as usize, name.clone());
                    }
                }
            }
        }
        let worlds = glb.node_worlds()?;
        let world_of_bone = |bone: &str| {
            bone_nodes
                .get(bone)
                .and_then(|node| worlds.world.get(*node))
        };
        let hips_node = *bone_nodes
            .get("hips")
            .ok_or_else(|| glb.problem("it has no hips bone"))?;
        let hips_world = worlds
            .world
            .get(hips_node)
            .ok_or_else(|| glb.problem("the hips bone names a node that does not exist"))?;
        let hips_parent_world = worlds
            .parent
            .get(hips_node)
            .copied()
            .flatten()
            .map_or(MAT4_IDENTITY, |parent| worlds.world[parent]);
        let hips_rest_y = mat4_translation(hips_world)[1];
        let hips_scale = if hips_rest_y.abs() < 1e-9 {
            1.0
        } else {
            model_hips_rest_y / hips_rest_y
        };

        let animation = glb
            .json
            .pointer("/animations/0")
            .ok_or_else(|| glb.problem("it has no animation"))?;
        let samplers = animation
            .get("samplers")
            .and_then(Value::as_array)
            .ok_or_else(|| glb.problem("its animation has no samplers"))?;
        let channels = animation
            .get("channels")
            .and_then(Value::as_array)
            .ok_or_else(|| glb.problem("its animation has no channels"))?;

        let mut duration: f64 = 0.0;
        let mut rotations = BTreeMap::new();
        let mut hips_translation = None;
        let mut expressions = BTreeMap::new();
        for channel in channels {
            let sampler_index = channel
                .get("sampler")
                .and_then(Value::as_u64)
                .ok_or_else(|| glb.problem("a channel has no sampler"))?
                as usize;
            let sampler = samplers
                .get(sampler_index)
                .ok_or_else(|| glb.problem("a channel names a sampler that does not exist"))?;
            let input = sampler
                .get("input")
                .and_then(Value::as_u64)
                .ok_or_else(|| glb.problem("a sampler has no input"))?
                as usize;
            let output = sampler
                .get("output")
                .and_then(Value::as_u64)
                .ok_or_else(|| glb.problem("a sampler has no output"))?
                as usize;
            let (times, _) = glb.read_float_accessor(input)?;
            if times.iter().any(|time| !time.is_finite()) || times.windows(2).any(|w| w[1] < w[0]) {
                return Err(glb.problem("a track has keyframe times that are not finite or rising"));
            }
            if let Some(last) = times.last() {
                // The clip is as long as its longest track, expressions and gaze included.
                duration = duration.max(*last);
            }
            let node = channel
                .pointer("/target/node")
                .and_then(Value::as_u64)
                .map(|node| node as usize);
            let path = channel.pointer("/target/path").and_then(Value::as_str);
            let (Some(node), Some(path)) = (node, path) else {
                continue;
            };
            let interpolation = match sampler.get("interpolation").and_then(Value::as_str) {
                None | Some("LINEAR") => Interpolation::Linear,
                Some("STEP") => Interpolation::Step,
                Some(other) => {
                    return Err(glb.problem(format!("interpolation {other} is not supported")));
                }
            };
            let Some(bone) = node_bones.get(&node) else {
                // An expression track moves its node's x by the weight. Gaze is ignored.
                if let (Some(name), "translation") = (node_expressions.get(&node), path) {
                    let (values, components) = glb.read_float_accessor(output)?;
                    if components != 3 || values.len() != times.len() * 3 {
                        return Err(glb.problem(format!(
                            "the {name} expression track does not fit its times"
                        )));
                    }
                    expressions.insert(
                        name.clone(),
                        ScalarTrack {
                            times,
                            values: values.as_chunks::<3>().0.iter().map(|v| v[0]).collect(),
                            interpolation,
                        },
                    );
                }
                continue;
            };
            match path {
                "translation" => {
                    if bone != "hips" {
                        // The spec allows a translation for the hips only.
                        continue;
                    }
                    let (values, components) = glb.read_float_accessor(output)?;
                    if components != 3 || values.len() != times.len() * 3 {
                        return Err(
                            glb.problem("the hips translation track does not fit its times")
                        );
                    }
                    let positions = values
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|v| {
                            let moved = mat4_transform_point(&hips_parent_world, *v);
                            [
                                moved[0] * hips_scale,
                                moved[1] * hips_scale,
                                moved[2] * hips_scale,
                            ]
                        })
                        .collect();
                    hips_translation = Some(TranslationTrack {
                        times,
                        positions,
                        interpolation,
                    });
                }
                "rotation" => {
                    let (values, components) = glb.read_float_accessor(output)?;
                    if components != 4 || values.len() != times.len() * 4 {
                        return Err(glb
                            .problem(format!("the {bone} rotation track does not fit its times")));
                    }
                    // The nearest ancestor bone that the clip has; the hips' parent otherwise.
                    let mut parent_name = bone_parent(bone);
                    while let Some(name) = parent_name {
                        if world_of_bone(name).is_some() {
                            break;
                        }
                        parent_name = bone_parent(name);
                    }
                    let parent_rotation = match parent_name {
                        Some(name) => mat4_rotation(world_of_bone(name).unwrap_or(&MAT4_IDENTITY)),
                        None => mat4_rotation(&hips_parent_world),
                    };
                    let bone_world = world_of_bone(bone).unwrap_or(&MAT4_IDENTITY);
                    let inverse_bone = quat_invert(mat4_rotation(bone_world));
                    let normalised = values
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|q| quat_multiply(quat_multiply(parent_rotation, *q), inverse_bone))
                        .collect();
                    rotations.insert(
                        bone.clone(),
                        RotationTrack {
                            times,
                            rotations: normalised,
                            interpolation,
                        },
                    );
                }
                _ => {}
            }
        }
        Ok(Self {
            duration,
            rotations,
            hips_translation,
            expressions,
        })
    }

    /// The clip at `time` seconds. A looping clip wraps; any other holds its last frame.
    pub fn sample(&self, time: f64, loops: bool) -> ClipSample {
        let time = if self.duration <= 0.0 {
            0.0
        } else if loops {
            time.rem_euclid(self.duration)
        } else {
            time.clamp(0.0, self.duration)
        };
        ClipSample {
            rotations: self
                .rotations
                .iter()
                .map(|(bone, track)| (bone.clone(), track.sample(time)))
                .collect(),
            hips_position: self
                .hips_translation
                .as_ref()
                .map(|track| track.sample(time)),
            expressions: self
                .expressions
                .iter()
                .map(|(name, track)| (name.clone(), track.sample(time)))
                .collect(),
        }
    }
}

/// The keyframe pair around `time` and how far between them: `(before, after, amount)`.
fn bracket(times: &[f64], time: f64) -> (usize, usize, f64) {
    let last = times.len().saturating_sub(1);
    if times.is_empty() || time.is_nan() || time <= times[0] {
        return (0, 0, 0.0);
    }
    if time >= times[last] {
        return (last, last, 0.0);
    }
    let after = times.partition_point(|keyframe| *keyframe <= time).max(1);
    let before = after - 1;
    let span = times[after] - times[before];
    let amount = if span > 0.0 {
        (time - times[before]) / span
    } else {
        0.0
    };
    (before, after, amount)
}

impl RotationTrack {
    /// The rotation at `time`.
    pub fn sample(&self, time: f64) -> Quat {
        if self.rotations.is_empty() {
            return crate::math::QUAT_IDENTITY;
        }
        let (before, after, amount) = bracket(&self.times, time);
        match self.interpolation {
            Interpolation::Step => self.rotations[before],
            Interpolation::Linear => {
                quat_slerp(self.rotations[before], self.rotations[after], amount)
            }
        }
    }
}

impl ScalarTrack {
    /// The weight at `time`.
    pub fn sample(&self, time: f64) -> f64 {
        if self.values.is_empty() {
            return 0.0;
        }
        let (before, after, amount) = bracket(&self.times, time);
        match self.interpolation {
            Interpolation::Step => self.values[before],
            Interpolation::Linear => {
                self.values[before] + (self.values[after] - self.values[before]) * amount
            }
        }
    }
}

impl TranslationTrack {
    /// The position at `time`.
    pub fn sample(&self, time: f64) -> [f64; 3] {
        if self.positions.is_empty() {
            return [0.0; 3];
        }
        let (before, after, amount) = bracket(&self.times, time);
        match self.interpolation {
            Interpolation::Step => self.positions[before],
            Interpolation::Linear => {
                vec3_lerp(self.positions[before], self.positions[after], amount)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDLE: &[u8] = include_bytes!("../../../apps/glass-trial/public/figure/idle.vrma");

    #[test]
    fn sampling_a_track_never_panics_on_odd_times() {
        let track = ScalarTrack {
            times: vec![0.0, 1.0],
            values: vec![0.0, 1.0],
            interpolation: Interpolation::Linear,
        };
        assert_eq!(track.sample(f64::NAN), 0.0);
        assert_eq!(track.sample(f64::INFINITY), 1.0);
        assert!((track.sample(0.5) - 0.5).abs() < 1e-9);
        let (before, after, _) = bracket(&[f64::NAN, 1.0], 0.5);
        assert!(before <= after);
    }

    #[test]
    fn the_idle_clip_reads_and_samples() {
        let clip = HumanoidClip::from_vrma("idle.vrma", IDLE, 0.3).unwrap();
        assert!(clip.duration > 0.5);
        assert!(clip.rotations.contains_key("head"));
        let looped = clip.sample(clip.duration + 0.1, true);
        let wrapped = clip.sample(0.1, true);
        for (a, b) in looped.rotations["head"]
            .iter()
            .zip(wrapped.rotations["head"])
        {
            assert!((a - b).abs() < 1e-9);
        }
        let length = |q: Quat| q.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!((length(wrapped.rotations["head"]) - 1.0).abs() < 1e-6);
    }
}
