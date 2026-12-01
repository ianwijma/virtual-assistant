//! One frame of the figure: the bones and the face.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The rotation of one bone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct BonePose {
    /// The humanoid bone name, for example `hips` or `head`.
    pub bone: String,
    /// The local rotation as a quaternion: x, y, z, w.
    pub rotation: [f32; 4],
}

/// The weight of one facial expression.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ExpressionWeight {
    /// The expression name.
    pub name: String,
    /// How strong it is, from 0 to 1.
    pub weight: f32,
}

/// One frame of the figure: bone rotations and expression weights.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Pose {
    /// The rotation of each bone.
    pub bones: Vec<BonePose>,
    /// The position of the hips in metres.
    pub hips_position: [f32; 3],
    /// The weight of each expression.
    pub expressions: Vec<ExpressionWeight>,
    /// The point the eyes look at. Absent means straight ahead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub look_at: Option<[f32; 3]>,
}
