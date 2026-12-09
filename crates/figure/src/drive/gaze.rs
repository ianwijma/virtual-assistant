//! Where the figure looks: at the person, or up and aside while it thinks.

use crate::drivers::ease;
use crate::math::vec3_lerp;

/// How long a move to a new gaze target takes, in seconds.
pub const GAZE_SECONDS: f64 = 0.24;
/// The person's height, as a multiple of the figure's hips height.
const PERSON_HEIGHT_FACTOR: f64 = 2.0;
/// How far in front of the figure the person is, in metres (VRM faces +z).
const PERSON_DISTANCE: f64 = 3.0;
/// Where the eyes go while thinking, relative to the person: up and to one side.
const THINKING_OFFSET: [f64; 3] = [0.6, 0.5, 0.0];

/// The gaze point, eased between targets.
pub struct Gaze {
    /// The person's face. A starting point, the core owns the camera later.
    person: [f64; 3],
    from: [f64; 3],
    to: [f64; 3],
    elapsed: f64,
}

impl Gaze {
    /// Starts looking at the person, who is straight ahead at about head height.
    pub fn new(hips_rest_y: f64) -> Self {
        let person = [0.0, hips_rest_y * PERSON_HEIGHT_FACTOR, PERSON_DISTANCE];
        Self {
            person,
            from: person,
            to: person,
            elapsed: GAZE_SECONDS,
        }
    }

    /// Looks at the person, or up and aside, easing from where the eyes are now.
    pub fn look_at_person(&mut self, thinking: bool) {
        let target = if thinking {
            [
                self.person[0] + THINKING_OFFSET[0],
                self.person[1] + THINKING_OFFSET[1],
                self.person[2] + THINKING_OFFSET[2],
            ]
        } else {
            self.person
        };
        if target != self.to {
            self.from = self.value();
            self.to = target;
            self.elapsed = 0.0;
        }
    }

    /// Moves time on.
    pub fn advance(&mut self, dt: f64) {
        self.elapsed = (self.elapsed + dt).min(GAZE_SECONDS);
    }

    /// The point the eyes look at now.
    pub fn value(&self) -> [f64; 3] {
        vec3_lerp(self.from, self.to, ease(self.elapsed / GAZE_SECONDS))
    }
}
