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
    time: f64,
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
        let drivers =
            (!kept.is_empty()).then(|| Drivers::new(kept, node_rotations, SET_FADE_SECONDS, None));
        Self {
            drivers,
            current: None,
            time: 0.0,
        }
    }

    /// Moves on `dt` seconds. `wanted` is the values a playing tag sets, if any.
    pub fn advance(&mut self, dt: f64, wanted: Option<&BTreeMap<String, f64>>) {
        let Some(drivers) = &mut self.drivers else {
            return;
        };
        if self.current.as_ref() != wanted {
            drivers.set_target(wanted);
            self.current = wanted.cloned();
        }
        self.time += dt;
        drivers.step(dt);
    }

    /// Turns the runtime's bones towards the set drivers' by `weight`.
    pub fn overlay(&self, pose: &mut Pose, weight: f64) {
        let Some(drivers) = &self.drivers else {
            return;
        };
        if weight <= 0.0 {
            return;
        }
        for driven in drivers.poses(self.time) {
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
