//! What the core needs from the `.vrm`: where the hips rest.

use serde_json::Value;

use crate::error::FigureError;
use crate::glb::Glb;
use crate::math::mat4_translation;

/// The rest pose facts of a model.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelRest {
    /// The hips' world position at rest, in metres.
    pub hips_position: [f64; 3],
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
        Ok(Self {
            hips_position: mat4_translation(world),
        })
    }
}
