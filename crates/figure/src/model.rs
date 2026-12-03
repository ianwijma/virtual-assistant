//! What the core needs from the `.vrm`: where the hips rest, and how every node rests.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::error::FigureError;
use crate::glb::Glb;
use crate::math::{QUAT_IDENTITY, Quat, mat4_rotation, mat4_translation};

/// The rest pose facts of a model.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelRest {
    /// The hips' world position at rest, in metres.
    pub hips_position: [f64; 3],
    /// Every named node's local rotation at rest, by the glTF node name. Extra bones are
    /// driven from these.
    pub node_rotations: BTreeMap<String, Quat>,
}

impl ModelRest {
    /// Reads the rest facts from a VRM 1.0 file. `file` is the name used in error messages.
    pub fn from_vrm(file: &str, bytes: &[u8]) -> Result<Self, FigureError> {
        let glb = Glb::parse(file, bytes)?;
        let hips_node =
            glb.json
                .pointer("/extensions/VRMC_vrm/humanoid/humanBones/hips/node")
                .and_then(Value::as_u64)
                .ok_or_else(|| glb.problem("it has no VRMC_vrm hips bone"))? as usize;
        let worlds = glb.node_worlds()?;
        let world = worlds
            .world
            .get(hips_node)
            .ok_or_else(|| glb.problem("its hips bone names a node that does not exist"))?;
        let mut node_rotations = BTreeMap::new();
        for node in glb
            .json
            .get("nodes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(name) = node.get("name").and_then(Value::as_str) else {
                continue;
            };
            // A node may give its rotation directly or as part of a matrix.
            let from_matrix = glb
                .local_matrix(node)
                .ok()
                .filter(|_| node.get("matrix").is_some())
                .map(|matrix| mat4_rotation(&matrix));
            let rotation = node
                .get("rotation")
                .and_then(Value::as_array)
                .filter(|values| values.len() == 4)
                .map(|values| {
                    let mut quat = QUAT_IDENTITY;
                    for (slot, value) in quat.iter_mut().zip(values) {
                        *slot = value.as_f64().unwrap_or(0.0);
                    }
                    quat
                })
                .unwrap_or(QUAT_IDENTITY);
            let rotation = from_matrix.unwrap_or(rotation);
            node_rotations.insert(name.to_string(), rotation);
        }
        Ok(Self {
            hips_position: mat4_translation(world),
            node_rotations,
        })
    }
}
