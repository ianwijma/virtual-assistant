//! Drivers: the computed motion of extra bones (a wing's beat, a gill's flare), declared in
//! the manifest and set by numbers that the state's clip names.
//!
//! A `between` driver turns its bones between two angles by a value from 0 to 1. A `beat`
//! driver swings them back and forth, scaled by its value. Angles are degrees from the
//! bone's rest pose, about an axis in the node's own local axes. The `.R` twin of a bone
//! turns about the same axis with its y and z negated.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use heem_protocol::figure::BonePose;

use crate::manifest::{Driver, DriverAxis, DriverKind, PerBone};
use crate::math::{Quat, quat_multiply, quat_normalize};

/// One turn of a bone: an axis in the node's own axes, and degrees.
type Turn = ([f64; 3], f64);

/// An ease in and out (smoothstep) of `amount` from 0 to 1.
pub fn ease(amount: f64) -> f64 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

/// The driver values of the figure, and the bones they move.
pub struct Drivers {
    drivers: Vec<Driver>,
    node_rotations: BTreeMap<String, Quat>,
    values: Vec<f64>,
    fade_from: Vec<f64>,
    targets: Vec<f64>,
    fade_elapsed: f64,
    fade_seconds: f64,
}

fn is_right(bone: &str) -> bool {
    bone.ends_with(".R") || bone.contains(".R.")
}

/// The bone's name without its side: `wing-fore.R.1` and `wing-fore.L.1` share one.
fn without_side(bone: &str) -> String {
    bone.replace(".L", "").replace(".R", "")
}

/// Where each bone sits among the bones of its list, counting a left and right twin once.
fn bone_indices(bones: &[String]) -> Vec<usize> {
    let mut seen: Vec<String> = Vec::new();
    bones
        .iter()
        .map(|bone| {
            let key = without_side(bone);
            match seen.iter().position(|known| *known == key) {
                Some(index) => index,
                None => {
                    seen.push(key);
                    seen.len() - 1
                }
            }
        })
        .collect()
}

/// The axis for one bone, with the `.R` mirror applied.
fn axis_for(axis: &DriverAxis, bone: &str) -> Option<[f64; 3]> {
    let left_side = match axis {
        DriverAxis::Letter(letter) => match letter.trim_start_matches('l') {
            "x" => [1.0, 0.0, 0.0],
            "y" => [0.0, 1.0, 0.0],
            "z" => [0.0, 0.0, 1.0],
            _ => return None,
        },
        DriverAxis::Vector(vector) => *vector,
        DriverAxis::ByBone(vectors) => *vectors.get(&bone.replace(".R", ".L"))?,
    };
    let length = left_side.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length < 1e-12 {
        return None;
    }
    let unit = left_side.map(|v| v / length);
    Some(if is_right(bone) {
        [unit[0], -unit[1], -unit[2]]
    } else {
        unit
    })
}

fn turn_rotation(axis: [f64; 3], degrees: f64) -> Quat {
    let half = degrees.to_radians() / 2.0;
    let sine = half.sin();
    [axis[0] * sine, axis[1] * sine, axis[2] * sine, half.cos()]
}

/// The angle of a between driver at `value`: from at 0, `middle` at 0.5 when given, to at 1.
fn between_angle(from: f64, middle: Option<f64>, to: f64, value: f64) -> f64 {
    let value = value.clamp(0.0, 1.0);
    match middle {
        Some(middle) if value <= 0.5 => from + (middle - from) * (value / 0.5),
        Some(middle) => middle + (to - middle) * ((value - 0.5) / 0.5),
        None => from + (to - from) * value,
    }
}

impl Drivers {
    /// Drivers resting at the values of `parts`, the part values of the start state's clip.
    pub fn new(
        drivers: Vec<Driver>,
        node_rotations: BTreeMap<String, Quat>,
        fade_seconds: f64,
        parts: Option<&BTreeMap<String, f64>>,
    ) -> Self {
        let targets = Self::targets_for(&drivers, parts);
        Self {
            values: targets.clone(),
            fade_from: targets.clone(),
            targets,
            drivers,
            node_rotations,
            fade_elapsed: fade_seconds,
            fade_seconds,
        }
    }

    /// A driver the clip does not name goes to its default: a between driver to its rest
    /// value, a beat driver to 0.
    fn targets_for(drivers: &[Driver], parts: Option<&BTreeMap<String, f64>>) -> Vec<f64> {
        drivers
            .iter()
            .map(|driver| {
                parts
                    .and_then(|parts| parts.get(&driver.name))
                    .copied()
                    .unwrap_or(match driver.kind {
                        DriverKind::Between => driver.rest,
                        DriverKind::Beat => 0.0,
                    })
            })
            .collect()
    }

    /// A new state: the values move to the new clip's part values over the fade.
    pub fn set_target(&mut self, parts: Option<&BTreeMap<String, f64>>) {
        self.fade_from = self.values.clone();
        self.targets = Self::targets_for(&self.drivers, parts);
        self.fade_elapsed = 0.0;
    }

    /// Moves the values `dt` seconds along their fade.
    pub fn step(&mut self, dt: f64) {
        if self.fade_elapsed >= self.fade_seconds {
            return;
        }
        self.fade_elapsed += dt;
        let amount = ease(self.fade_elapsed / self.fade_seconds);
        for (index, value) in self.values.iter_mut().enumerate() {
            let from = self.fade_from[index];
            *value = from + (self.targets[index] - from) * amount;
        }
    }

    /// Every driven bone's full local rotation (its rest rotation turned by the drivers)
    /// at `time` seconds on the runtime's clock.
    pub fn poses(&self, time: f64) -> Vec<BonePose> {
        let mut turns: BTreeMap<String, Vec<Turn>> = BTreeMap::new();
        for (driver, value) in self.drivers.iter().zip(&self.values) {
            match driver.kind {
                DriverKind::Between => Self::add_between(driver, *value, &mut turns),
                DriverKind::Beat => Self::add_beat(driver, *value, time, &mut turns),
            }
        }
        turns
            .into_iter()
            .filter_map(|(bone, bone_turns)| {
                let mut rotation = *self.node_rotations.get(&bone)?;
                for (axis, degrees) in bone_turns {
                    rotation = quat_multiply(rotation, turn_rotation(axis, degrees));
                }
                Some(BonePose {
                    bone,
                    rotation: quat_normalize(rotation).map(|component| component as f32),
                })
            })
            .collect()
    }

    fn add_between(driver: &Driver, value: f64, turns: &mut BTreeMap<String, Vec<Turn>>) {
        let angle = between_angle(driver.from, driver.middle, driver.to, value);
        for bone in &driver.bones {
            if let Some(axis) = axis_for(&driver.axis, bone) {
                turns.entry(bone.clone()).or_default().push((axis, angle));
            }
        }
        for also in &driver.also {
            let angle = between_angle(also.from, also.middle, also.to, value);
            for bone in &also.bones {
                if let Some(axis) = axis_for(&also.axis, bone) {
                    turns.entry(bone.clone()).or_default().push((axis, angle));
                }
            }
        }
    }

    fn add_beat(driver: &Driver, value: f64, time: f64, turns: &mut BTreeMap<String, Vec<Turn>>) {
        let cycle = 2.0 * PI * driver.rate * time;
        let indices = bone_indices(&driver.bones);
        for (bone, index) in driver.bones.iter().zip(indices) {
            let amplitude = match &driver.amplitude {
                PerBone::All(degrees) => *degrees,
                PerBone::Each(degrees) => degrees.get(index).copied().unwrap_or(0.0),
            };
            let angle =
                value * (driver.centre + amplitude * (cycle - driver.lag * index as f64).cos());
            if let Some(axis) = axis_for(&driver.axis, bone) {
                turns.entry(bone.clone()).or_default().push((axis, angle));
            }
        }
        if let Some(follow) = &driver.follow {
            // The follower trails the beat by `lag` of a beat.
            let angle = value * follow.amplitude * (cycle - 2.0 * PI * follow.lag).cos();
            for bone in &follow.bones {
                if let Some(axis) = axis_for(&follow.axis, bone) {
                    turns.entry(bone.clone()).or_default().push((axis, angle));
                }
            }
        }
    }
}
