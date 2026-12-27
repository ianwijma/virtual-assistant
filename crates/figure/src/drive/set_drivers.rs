//! The drivers that tags set: a second set of drivers beside the runtime's, laid over its pose
//! by the weight of the tag that sets them.

use std::collections::{BTreeMap, BTreeSet};

use heem_protocol::figure::{BonePose, Pose};

use super::tags::TagDef;
use crate::drivers::Drivers;
use crate::manifest::Driver;
use crate::math::{Quat, quat_slerp};

/// A driver changes to a tag's value over this long, in seconds.
const SET_FADE_SECONDS: f64 = 0.14;

/// The drivers some tag sets.
pub struct SetDrivers {
    drivers: Option<Drivers>,
    /// The values the drivers are heading for now.
    current: Option<BTreeMap<String, f64>>,
    /// The bones each kept driver moves, by driver name.
    bones_by_driver: BTreeMap<String, BTreeSet<String>>,
    /// The bones of the drivers the latest playing tag set. Only these are laid over the pose.
    active_bones: BTreeSet<String>,
    /// How far each laid-over bone is in, 0 to 1: the latest tag's bones rise, an earlier tag's
    /// bones fall and are forgotten at 0.
    bone_levels: BTreeMap<String, f64>,
    time: f64,
}

/// Every bone a driver moves, also the further and following ones.
fn bones_of(driver: &Driver) -> BTreeSet<String> {
    let mut bones: BTreeSet<String> = driver.bones.iter().cloned().collect();
    for also in &driver.also {
        bones.extend(also.bones.iter().cloned());
    }
    if let Some(follow) = &driver.follow {
        bones.extend(follow.bones.iter().cloned());
    }
    bones
}

impl SetDrivers {
    /// Keeps the manifest drivers that any tag sets. A name the manifest lacks is ignored.
    pub fn new(
        manifest_drivers: &[Driver],
        tags: &[TagDef],
        node_rotations: BTreeMap<String, Quat>,
    ) -> Self {
        let named: BTreeSet<&String> = tags.iter().flat_map(|tag| tag.set.keys()).collect();
        let kept: Vec<Driver> = manifest_drivers
            .iter()
            .filter(|driver| named.contains(&driver.name))
            .cloned()
            .collect();
        let bones_by_driver = kept
            .iter()
            .map(|driver| (driver.name.clone(), bones_of(driver)))
            .collect();
        let drivers =
            (!kept.is_empty()).then(|| Drivers::new(kept, node_rotations, SET_FADE_SECONDS, None));
        Self {
            drivers,
            current: None,
            bones_by_driver,
            active_bones: BTreeSet::new(),
            bone_levels: BTreeMap::new(),
            time: 0.0,
        }
    }

    /// The time the drivers beat by, in seconds.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Moves on `dt` seconds. `wanted` is the values a playing tag sets, if any.
    pub fn advance(&mut self, dt: f64, wanted: Option<&BTreeMap<String, f64>>) {
        let Some(drivers) = &mut self.drivers else {
            return;
        };
        if self.current.as_ref() != wanted {
            drivers.set_target(wanted);
            self.current = wanted.cloned();
            // While a tag fades out, its bones stay the active ones until the next tag sets.
            if let Some(wanted) = wanted {
                self.active_bones = wanted
                    .keys()
                    .filter_map(|name| self.bones_by_driver.get(name))
                    .flatten()
                    .cloned()
                    .collect();
            }
        }
        self.time += dt;
        drivers.step(dt);
        // The bones of the latest tag fade in, those of an earlier tag fade out, so a switch of
        // tag does not snap the bones the new tag leaves alone.
        let step = dt / SET_FADE_SECONDS;
        for bone in &self.active_bones {
            self.bone_levels.entry(bone.clone()).or_insert(0.0);
        }
        let active = &self.active_bones;
        self.bone_levels.retain(|bone, level| {
            if active.contains(bone) {
                *level = (*level + step).min(1.0);
                true
            } else {
                *level -= step;
                *level > 0.0
            }
        });
    }

    /// Turns the runtime's bones towards the set drivers' by `weight`.
    pub fn overlay(&self, pose: &mut Pose, weight: f64) {
        let Some(drivers) = &self.drivers else {
            return;
        };
        if weight <= 0.0 {
            return;
        }
        // Only the bones of the drivers the tag sets; the others keep the runtime's pose.
        for driven in drivers
            .poses(self.time)
            .into_iter()
            .filter(|driven| self.bone_levels.contains_key(&driven.bone))
        {
            let weight = weight * self.bone_levels[&driven.bone];
            match pose.bones.iter_mut().find(|bone| bone.bone == driven.bone) {
                Some(existing) => {
                    let from: Quat = existing.rotation.map(f64::from);
                    let to: Quat = driven.rotation.map(f64::from);
                    existing.rotation = quat_slerp(from, to, weight).map(|v| v as f32);
                }
                None => pose.bones.push(BonePose {
                    bone: driven.bone,
                    rotation: driven.rotation,
                }),
            }
        }
    }
}
