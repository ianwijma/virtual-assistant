//! Where the figure looks: at the person, up and aside while it thinks, or for a moment at
//! a card that appeared.

use crate::drivers::ease;
use crate::math::vec3_lerp;

/// How long a move to a new gaze target takes, in seconds.
pub const GAZE_SECONDS: f64 = 0.24;
/// How long it looks at a card that appeared, in seconds.
pub const CARD_SECONDS: f64 = 1.5;
/// The person's height, as a multiple of the figure's hips height.
const PERSON_HEIGHT_FACTOR: f64 = 2.0;
/// How far in front of the figure the person is, in metres (VRM faces +z).
const PERSON_DISTANCE: f64 = 3.0;
/// Where the eyes go while thinking, relative to the person: up and to one side.
const THINKING_OFFSET: [f64; 3] = [0.6, 0.5, 0.0];
/// Where the eyes go for a card at the very edge of the screen, relative to the person:
/// this far to its side, and this far up or down.
const CARD_OFFSET: [f64; 2] = [1.5, 1.0];

/// The gaze point, eased between targets.
pub struct Gaze {
    /// The person's face. A starting point, the core owns the camera later.
    person: [f64; 3],
    from: [f64; 3],
    to: [f64; 3],
    elapsed: f64,
    /// Where it looks when it does not look at a card.
    usual: [f64; 3],
    /// How much longer it looks at a card, in seconds.
    card_seconds_left: f64,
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
            usual: person,
            card_seconds_left: 0.0,
        }
    }

    /// Looks at the person, or up and aside, easing from where the eyes are now. A look at a
    /// card is finished first.
    pub fn look_at_person(&mut self, thinking: bool) {
        self.usual = if thinking {
            self.beside_person(THINKING_OFFSET)
        } else {
            self.person
        };
        if self.card_seconds_left <= 0.0 {
            self.move_to(self.usual);
        }
    }

    /// Looks at a card for a moment and back again. `right` and `up` say where it is as the
    /// person sees the screen, from the figure: 1 is a whole screen away.
    pub fn look_at_card(&mut self, right: f64, up: f64) {
        let within = |share: f64| {
            if share.is_finite() {
                share.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        self.card_seconds_left = CARD_SECONDS;
        self.move_to(self.beside_person([
            within(right) * CARD_OFFSET[0],
            within(up) * CARD_OFFSET[1],
            0.0,
        ]));
    }

    /// Ends a look at a card: someone speaks, or something rings.
    pub fn leave_card(&mut self) {
        self.card_seconds_left = 0.0;
    }

    fn beside_person(&self, offset: [f64; 3]) -> [f64; 3] {
        [
            self.person[0] + offset[0],
            self.person[1] + offset[1],
            self.person[2] + offset[2],
        ]
    }

    fn move_to(&mut self, target: [f64; 3]) {
        if target != self.to {
            self.from = self.value();
            self.to = target;
            self.elapsed = 0.0;
        }
    }

    /// Moves time on.
    pub fn advance(&mut self, dt: f64) {
        self.elapsed = (self.elapsed + dt).min(GAZE_SECONDS);
        if self.card_seconds_left > 0.0 {
            self.card_seconds_left -= dt;
            if self.card_seconds_left <= 0.0 {
                self.move_to(self.usual);
            }
        }
    }

    /// The point the eyes look at now.
    pub fn value(&self) -> [f64; 3] {
        vec3_lerp(self.from, self.to, ease(self.elapsed / GAZE_SECONDS))
    }
}
