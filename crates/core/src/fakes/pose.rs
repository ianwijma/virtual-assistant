use heem_protocol::figure::{BonePose, ExpressionWeight, Pose};

/// A resting pose at a given time: a breathing chest and a blink about every 4 seconds.
pub fn idle_pose(time_ms: u64) -> Pose {
    let breath = (time_ms as f32 / 4000.0 * std::f32::consts::TAU).sin() * 0.02;
    let phase = (time_ms % 4000) as f32;
    // The blink lasts 200 ms, closing and opening again.
    let blink = if phase < 200.0 {
        1.0 - (phase - 100.0).abs() / 100.0
    } else {
        0.0
    };
    Pose {
        bones: vec![BonePose {
            bone: "chest".to_string(),
            rotation: [(breath / 2.0).sin(), 0.0, 0.0, (breath / 2.0).cos()],
        }],
        hips_position: [0.0, 0.0, 0.0],
        expressions: vec![ExpressionWeight {
            name: "blink".to_string(),
            weight: blink,
        }],
        look_at: None,
    }
}
